// SPDX-License-Identifier: GPL-3.0-or-later

//! SFTP sites in the engine, against the OpenSSH servers of the Docker lab:
//! the queue over SFTP, transfers between an SFTP site and an FTP one
//! through this computer, FTP sites told to do the same, and host keys.
//!
//! Ignored by default because they need the containers. Run them with
//! `cargo xtask lab test`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::indexing_slicing,
    clippy::assigning_clones,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lightfxp_config::choices::{ConnectionType, LoginType, ProxyChoice, SiteToSiteMethod};
use lightfxp_config::rules::RuleAction;
use lightfxp_config::settings::Proxy;
use lightfxp_config::{Settings, Site, SiteEntry};
use lightfxp_engine::queue::{Item, Location, Name, Place, Position, Work};
use lightfxp_engine::service::{
    self, Engine, Event, ItemState, LogKind, PaneId, PaneSecurity, Request,
};
use lightfxp_engine::{ConnectionSpec, Credentials};
use lightfxp_net::certificates_from_pem;

const SFTP: &str = "10.213.77.61";
const PROXY: &str = "10.213.77.71";
const HOST_KEY: &str = "ssh-ed25519 SHA256:SFRTL3Jq2+19s2qDUmMaInj8aGeERQYsraLCD/VTFbQ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Server {
    name: &'static str,
    host: &'static str,
    port: u16,
}

const GL1: Server = Server {
    name: "gl1",
    host: "10.213.77.11",
    port: 1337,
};
const GL2: Server = Server {
    name: "gl2",
    host: "10.213.77.12",
    port: 1337,
};

fn unique(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("{prefix}-{seconds}-{}-{serial}", std::process::id())
}

fn payload(length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

fn settings() -> Settings {
    let mut settings = Settings::new();
    // The lab may still be starting: keep trying for a while.
    settings.site.retry_count = 20;
    settings.site.retry_delay_seconds = 2;
    settings.rules.no_match = RuleAction::Overwrite;
    settings
}

/// The first SSH server of the lab, as typed in the quick-connect box, with
/// its host key accepted.
fn sftp_spec(settings: &Settings) -> ConnectionSpec {
    let address = format!("sftp://tester:tester@{SFTP}/upload/");
    let mut spec = ConnectionSpec::from_address(&Site::parse(&address).unwrap(), settings, &[]);
    spec.sftp.as_mut().unwrap().host_keys = vec![HOST_KEY.to_owned()];
    spec.name = "sftp".to_owned();
    spec
}

fn sftp_place() -> Place {
    Place::Site {
        key: format!("tester@{SFTP}:22"),
        name: "sftp".to_owned(),
    }
}

fn ftp_spec(server: Server, settings: &Settings) -> ConnectionSpec {
    let address = format!("ftpes://tester:tester@{}:{}/", server.host, server.port);
    let mut spec = ConnectionSpec::from_address(&Site::parse(&address).unwrap(), settings, &[]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    spec.trust.system_roots = false;
    spec.trust.extra_roots = certificates_from_pem(&pem).unwrap();
    spec.name = server.name.to_owned();
    spec
}

fn ftp_place(server: Server) -> Place {
    Place::Site {
        key: format!("tester@{}:{}", server.host, server.port),
        name: server.name.to_owned(),
    }
}

struct Lab {
    engine: Engine,
    settings: Settings,
    log: Vec<(LogKind, String)>,
}

impl Lab {
    fn new(settings: Settings) -> Self {
        let engine = service::start(Arc::new(|| {}));
        engine
            .requests
            .send(Request::Configure {
                settings: Box::new(settings.clone()),
                autosave: None,
            })
            .unwrap();
        Self {
            engine,
            settings,
            log: Vec::new(),
        }
    }

    fn send(&self, request: Request) {
        self.engine.requests.send(request).unwrap();
    }

    async fn wait<T>(&mut self, what: &str, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
        let log = &mut self.log;
        let events = &mut self.engine.events;
        let found = tokio::time::timeout(Duration::from_secs(120), async {
            loop {
                let event = events.recv().await.expect("the engine is still running");
                if let Event::Log { kind, text, .. } = &event {
                    log.push((*kind, text.clone()));
                }
                if let Some(found) = pick(&event) {
                    return found;
                }
            }
        })
        .await;
        found.unwrap_or_else(|_| {
            let tail: Vec<_> = self.log.iter().rev().take(40).rev().collect();
            panic!("timed out waiting for {what}; the end of the log: {tail:#?}")
        })
    }

    async fn open(&mut self, pane: PaneId, spec: ConnectionSpec) {
        self.send(Request::Connect {
            pane,
            spec: Box::new(spec),
        });
        self.listing(pane).await;
    }

    async fn sftp(&mut self, pane: PaneId) {
        let spec = sftp_spec(&self.settings);
        self.open(pane, spec).await;
    }

    async fn ftp(&mut self, pane: PaneId, server: Server) {
        let spec = ftp_spec(server, &self.settings);
        self.open(pane, spec).await;
    }

    async fn local(&mut self, pane: PaneId, path: &Path) {
        self.send(Request::OpenLocal {
            pane,
            path: path.to_owned(),
        });
        self.listing(pane).await;
    }

    async fn listing(&mut self, wanted: PaneId) -> Vec<String> {
        self.wait("a listing", |event| match event {
            Event::Listing { pane, entries, .. } if *pane == wanted => Some(
                entries
                    .iter()
                    .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
                    .collect(),
            ),
            Event::Failed { pane, message } if *pane == Some(wanted) => panic!("{message}"),
            _ => None,
        })
        .await
    }

    /// The listing of one folder in particular: listings of where the pane
    /// was before may still be on their way.
    async fn listing_of(&mut self, wanted: PaneId, folder: &str) -> Vec<String> {
        self.wait("the listing of a folder", |event| match event {
            Event::Listing {
                pane,
                path,
                entries,
            } if *pane == wanted && path == folder.as_bytes() => Some(
                entries
                    .iter()
                    .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
                    .collect(),
            ),
            Event::Failed { pane, message } if *pane == Some(wanted) => panic!("{message}"),
            _ => None,
        })
        .await
    }

    async fn finished(&mut self) -> (usize, usize, usize) {
        self.wait("the end of the queue", |event| match event {
            Event::QueueFinished {
                done,
                failed,
                skipped,
                ..
            } => Some((*done, *failed, *skipped)),
            _ => None,
        })
        .await
    }

    /// Transfers an entry of a pane to the other pane and waits for the end.
    async fn transfer(&mut self, from: PaneId, name: &str) -> (usize, usize, usize) {
        self.send(Request::Refresh { pane: from });
        let names = self.listing(from).await;
        assert!(
            names.iter().any(|listed| listed == name),
            "{name} is not in {names:?}"
        );
        self.send(Request::Transfer {
            from,
            names: vec![name.as_bytes().to_vec()],
        });
        self.finished().await
    }

    /// Runs items added by hand and returns the tally.
    async fn run(&mut self, items: Vec<Item>) -> (usize, usize, usize) {
        self.send(Request::AddItems {
            items,
            position: Position::Bottom,
        });
        self.send(Request::Start);
        self.finished().await
    }

    async fn remove(&mut self, place: Place, path: &str, folder: bool) {
        let tally = self
            .run(vec![Item::new(Work::Delete {
                at: Location {
                    place,
                    path: Name::from(path),
                },
                folder,
                include_subfolders: true,
                mask: String::new(),
            })])
            .await;
        assert_eq!(
            tally.1,
            0,
            "{path} could not be removed: {:?}",
            self.errors()
        );
    }

    fn commands(&self) -> Vec<&str> {
        self.log
            .iter()
            .filter(|(kind, _)| *kind == LogKind::Command)
            .map(|(_, text)| text.as_str())
            .collect()
    }

    fn errors(&self) -> Vec<&str> {
        self.log
            .iter()
            .filter(|(kind, _)| *kind == LogKind::Error)
            .map(|(_, text)| text.as_str())
            .collect()
    }
}

/// Every file under a folder, with its length and a checksum.
fn tree(root: &Path) -> Vec<(String, Option<(usize, u64)>)> {
    fn checksum(bytes: &[u8]) -> u64 {
        bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        })
    }
    fn walk(base: &Path, folder: &Path, found: &mut Vec<(String, Option<(usize, u64)>)>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                found.push((relative, None));
                walk(base, &path, found);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                found.push((relative, Some((bytes.len(), checksum(&bytes)))));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

/// A release as a scene site holds one: six files, one of them in a folder
/// of its own, one of them text.
fn make_release(root: &Path, name: &str) -> PathBuf {
    let release = root.join(name);
    std::fs::create_dir_all(release.join("Sample")).unwrap();
    std::fs::write(release.join(format!("{name}.sfv")), b"; made for the lab\n").unwrap();
    std::fs::write(
        release.join(format!("{name}.nfo")),
        b"about this release\nin two lines\n",
    )
    .unwrap();
    for (part, seed) in [("r00", 1), ("r01", 2), ("r02", 3)] {
        std::fs::write(
            release.join(format!("{name}.{part}")),
            payload(1_500_000, seed),
        )
        .unwrap();
    }
    std::fs::write(
        release.join("Sample").join(format!("{name}.sample.mkv")),
        payload(700_000, 9),
    )
    .unwrap();
    release
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_from_here_to_an_sftp_site_and_back() {
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = unique("Release");
    make_release(source.path(), &name);
    let mut lab = Lab::new(settings());

    lab.local(PaneId::Left, source.path()).await;
    let spec = sftp_spec(&lab.settings);
    lab.send(Request::Connect {
        pane: PaneId::Right,
        spec: Box::new(spec),
    });
    let security = lab
        .wait("the pane to open", |event| match event {
            Event::PaneOpened { pane, security, .. } if *pane == PaneId::Right => {
                Some(security.clone())
            }
            Event::Failed { message, .. } => panic!("{message}"),
            _ => None,
        })
        .await;
    assert_eq!(security, PaneSecurity::Encrypted("SSH".to_owned()));
    lab.listing(PaneId::Right).await;
    assert!(
        lab.log
            .iter()
            .any(|(_, text)| text == &format!("Host key: {HOST_KEY}")),
        "the key that was checked is in the log: {:?}",
        lab.log
    );

    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    let commands = lab.commands();
    assert!(
        commands.contains(&format!("mkdir /upload/{name}").as_str())
            && commands.contains(&format!("open /upload/{name}/{name}.r00 (write)").as_str()),
        "what is done over SFTP is said in the log: {commands:?}"
    );

    lab.local(PaneId::Left, back.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(
        tree(back.path()),
        tree(source.path()),
        "what came back is what went out, the text file too"
    );

    // Browsing: into the folder, and up again.
    lab.send(Request::ChangeDirectory {
        pane: PaneId::Right,
        path: name.as_bytes().to_vec(),
    });
    let inside = lab
        .listing_of(PaneId::Right, &format!("/upload/{name}"))
        .await;
    assert_eq!(inside.len(), 6, "{inside:?}");
    lab.send(Request::ChangeDirectory {
        pane: PaneId::Right,
        path: b"..".to_vec(),
    });
    assert!(
        lab.listing_of(PaneId::Right, "/upload")
            .await
            .contains(&name)
    );
    lab.send(Request::ChangeDirectory {
        pane: PaneId::Right,
        path: b"no-such-folder".to_vec(),
    });
    lab.wait("the refusal", |event| match event {
        Event::Failed { message, .. } => message.contains("no-such-folder").then_some(()),
        _ => None,
    })
    .await;

    // Renaming and deleting are queue items like any other.
    let renamed = format!("{name}-renamed");
    let tally = lab
        .run(vec![Item::new(Work::Rename {
            place: sftp_place(),
            from: Name::from(format!("/upload/{name}").as_str()),
            to: Name::from(format!("/upload/{renamed}").as_str()),
        })])
        .await;
    assert_eq!(tally.1, 0, "{:?}", lab.errors());
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    let listed = lab.listing(PaneId::Right).await;
    assert!(listed.contains(&renamed) && !listed.contains(&name));
    lab.remove(sftp_place(), &format!("/upload/{renamed}"), true)
        .await;
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    assert!(!lab.listing(PaneId::Right).await.contains(&renamed));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_between_an_sftp_site_and_glftpd_through_this_computer() {
    let source = tempfile::tempdir().unwrap();
    let from_glftpd = tempfile::tempdir().unwrap();
    let from_sftp = tempfile::tempdir().unwrap();
    let name = unique("Relay");
    make_release(source.path(), &name);
    let mut lab = Lab::new(settings());

    // Up to the SFTP site.
    lab.local(PaneId::Left, source.path()).await;
    lab.sftp(PaneId::Right).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );

    // SFTP to glftpd: neither can talk to the other, so the bytes pass here.
    lab.ftp(PaneId::Left, GL1).await;
    lab.log.clear();
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    let commands = lab.commands();
    assert!(
        commands.contains(&format!("open /upload/{name}/{name}.r01 (read)").as_str())
            && commands.contains(&format!("STOR /{name}/{name}.r01").as_str()),
        "read from one, stored on the other: {commands:?}"
    );

    // What glftpd now has is what was sent.
    lab.local(PaneId::Right, from_glftpd.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(tree(from_glftpd.path()), tree(source.path()));

    // glftpd to SFTP, under another name so that it is a fresh copy.
    lab.sftp(PaneId::Right).await;
    lab.remove(sftp_place(), &format!("/upload/{name}"), true)
        .await;
    lab.log.clear();
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    let commands = lab.commands();
    assert!(
        commands.contains(&format!("RETR /{name}/{name}.r02").as_str())
            && commands.contains(&format!("open /upload/{name}/{name}.r02 (write)").as_str()),
        "{commands:?}"
    );
    lab.local(PaneId::Left, from_sftp.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(tree(from_sftp.path()), tree(source.path()));

    // Leave the servers as they were found.
    lab.remove(sftp_place(), &format!("/upload/{name}"), true)
        .await;
    lab.ftp(PaneId::Left, GL1).await;
    lab.remove(ftp_place(GL1), &format!("/{name}"), true).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_relay_that_is_stopped_half_way_is_resumed() {
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = format!("{}.bin", unique("relayed"));
    let content = payload(9_000_000, 41);
    std::fs::write(source.path().join(&name), &content).unwrap();

    let mut settings = settings();
    settings.rules.no_match = RuleAction::Resume;
    settings.transfer.no_speed_limit_on_local_network = false;
    let mut lab = Lab::new(settings);
    lab.local(PaneId::Left, source.path()).await;
    lab.sftp(PaneId::Right).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );

    // To glftpd, slowly enough to be stopped half way.
    lab.ftp(PaneId::Left, GL1).await;
    lab.send(Request::SetSpeedLimits {
        download: Some(2500),
        upload: Some(2500),
    });
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    lab.listing(PaneId::Right).await;
    lab.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![name.as_bytes().to_vec()],
    });
    lab.wait("a good part of the file", |event| {
        matches!(event, Event::Progress { bytes, .. } if *bytes > 2_000_000).then_some(())
    })
    .await;
    lab.send(Request::Abort);
    lab.wait("the item to be waiting again", |event| {
        matches!(
            event,
            Event::ItemState {
                state: ItemState::Waiting,
                ..
            }
        )
        .then_some(())
    })
    .await;

    // Both connections work after the stop, or are made again.
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    assert!(lab.listing(PaneId::Right).await.contains(&name));
    lab.send(Request::Refresh { pane: PaneId::Left });
    assert!(lab.listing(PaneId::Left).await.contains(&name));

    lab.send(Request::SetSpeedLimits {
        download: None,
        upload: None,
    });
    lab.log.clear();
    lab.send(Request::Start);
    assert_eq!(lab.finished().await, (1, 0, 0), "{:?}", lab.errors());
    let commands = lab.commands();
    assert!(
        commands
            .iter()
            .any(|command| command.starts_with(&format!("open /upload/{name} (read from "))),
        "the source was read from where the target had got to: {commands:?}"
    );
    assert!(
        commands
            .iter()
            .any(|command| command.starts_with("REST ") && *command != "REST 0"),
        "{commands:?}"
    );

    lab.local(PaneId::Right, back.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert!(
        std::fs::read(back.path().join(&name)).unwrap() == content,
        "the two halves fit"
    );

    lab.remove(ftp_place(GL1), &format!("/{name}"), false).await;
    lab.sftp(PaneId::Right).await;
    lab.remove(sftp_place(), &format!("/upload/{name}"), false)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_source_that_refuses_leaves_nothing_at_the_other_end() {
    let mut lab = Lab::new(settings());
    lab.sftp(PaneId::Left).await;
    lab.ftp(PaneId::Right, GL1).await;
    let name = format!("{}.bin", unique("missing"));
    let tally = lab
        .run(vec![Item::new(Work::Transfer {
            folder: false,
            source: Location {
                place: sftp_place(),
                path: Name::from(format!("/upload/{name}").as_str()),
            },
            target: Location {
                place: ftp_place(GL1),
                path: Name::from(format!("/{name}").as_str()),
            },
            size: None,
            synchronization: lightfxp_engine::queue::Synchronization::OneWay,
        })])
        .await;
    assert_eq!(tally, (0, 1, 0), "{:?}", lab.errors());
    assert!(
        !lab.commands()
            .iter()
            .any(|command| command.starts_with("STOR ")),
        "nothing was asked of the target: {:?}",
        lab.commands()
    );
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    assert!(!lab.listing(PaneId::Right).await.contains(&name));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn ftp_sites_told_to_go_indirect_pass_the_bytes_through_here() {
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = unique("Indirect");
    make_release(source.path(), &name);
    let mut lab = Lab::new(settings());

    lab.local(PaneId::Left, source.path()).await;
    lab.ftp(PaneId::Right, GL1).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );

    // FlashFXP "Site to site method: Indirect" on one of the two is enough.
    let mut indirect = ftp_spec(GL2, &lab.settings);
    indirect.options.site_to_site_method = SiteToSiteMethod::Indirect;
    lab.open(PaneId::Left, indirect).await;
    lab.log.clear();
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    let commands = lab.commands();
    assert!(
        commands.contains(&format!("RETR /{name}/{name}.r00").as_str())
            && commands.contains(&format!("STOR /{name}/{name}.r00").as_str()),
        "{commands:?}"
    );
    assert!(
        !commands
            .iter()
            .any(|command| command.starts_with("SSCN ON") || command.starts_with("CPSV")),
        "the servers were not put in touch with each other: {commands:?}"
    );

    lab.local(PaneId::Right, back.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(tree(back.path()), tree(source.path()));

    lab.remove(ftp_place(GL2), &format!("/{name}"), true).await;
    lab.ftp(PaneId::Left, GL1).await;
    lab.remove(ftp_place(GL1), &format!("/{name}"), true).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_unknown_host_key_is_asked_about_and_a_changed_one_blocks() {
    let mut settings = settings();
    settings.site.retry_count = 3;
    settings.site.retry_delay_seconds = 1;
    let mut lab = Lab::new(settings);

    // Never seen: the connection stops and the key is shown.
    let mut spec = sftp_spec(&lab.settings);
    spec.sftp.as_mut().unwrap().host_keys.clear();
    lab.send(Request::Connect {
        pane: PaneId::Left,
        spec: Box::new(spec),
    });
    let (mut refused, algorithm, fingerprint, changed) = lab
        .wait("the question about the key", |event| match event {
            Event::HostKeyRefused {
                spec,
                algorithm,
                fingerprint,
                changed,
                host,
                ..
            } => {
                assert_eq!(host, SFTP);
                Some((
                    spec.clone(),
                    algorithm.clone(),
                    fingerprint.clone(),
                    *changed,
                ))
            }
            Event::Listing { .. } => panic!("connected without the key being accepted"),
            _ => None,
        })
        .await;
    assert_eq!(format!("{algorithm} {fingerprint}"), HOST_KEY);
    assert!(!changed);
    assert_eq!(
        lab.log
            .iter()
            .filter(|(_, text)| text.starts_with("Connecting to "))
            .count(),
        1,
        "not tried again by itself: {:?}",
        lab.log
    );

    // Accepted: the same connection with the key among the accepted ones.
    refused
        .sftp
        .as_mut()
        .unwrap()
        .host_keys
        .push(format!("{algorithm} {fingerprint}"));
    lab.send(Request::Connect {
        pane: PaneId::Left,
        spec: refused,
    });
    lab.listing(PaneId::Left).await;

    // Another key was accepted in the past: this is not asked about.
    let mut stale = sftp_spec(&lab.settings);
    stale.sftp.as_mut().unwrap().host_keys =
        vec!["ssh-ed25519 SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".to_owned()];
    lab.log.clear();
    lab.send(Request::Connect {
        pane: PaneId::Right,
        spec: Box::new(stale),
    });
    let changed = lab
        .wait("the refusal", |event| match event {
            Event::HostKeyRefused { changed, .. } => Some(*changed),
            Event::Listing { pane, .. } if *pane == PaneId::Right => {
                panic!("connected to a site whose key changed")
            }
            _ => None,
        })
        .await;
    assert!(changed);
    assert!(
        lab.errors()
            .iter()
            .any(|text| text.contains("HAS CHANGED") && text.contains(&fingerprint)),
        "{:?}",
        lab.errors()
    );
    assert!(
        !lab.log
            .iter()
            .any(|(_, text)| text.starts_with("Logged in")),
        "nothing was sent to a site that may be someone else"
    );
}

/// A stored site, as the Site Manager would hold it.
fn stored(port: u16, user: &str) -> SiteEntry {
    let mut entry = SiteEntry::named("lab sftp");
    entry.connection = ConnectionType::Sftp;
    entry.addresses = vec![SFTP.to_owned()];
    entry.port = port;
    entry.user = user.to_owned();
    entry.trusted_host_keys = vec![HOST_KEY.to_owned()];
    entry
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_stored_site_logs_in_with_its_key_its_ciphers_and_through_its_proxy() {
    let mut settings = settings();
    settings.proxies.profiles = vec![Proxy {
        name: "socks".to_owned(),
        kind: 3,
        host: PROXY.to_owned(),
        port: 1081,
        user: "tester".to_owned(),
        prompt_for_password: false,
    }];
    let key = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../lab/certs/ssh/client_ed25519"
    ))
    .expect("lab/certs/ssh exists: run `cargo xtask lab certs`");

    // A private key, no password at all, compression, a proxy.
    let mut entry = stored(22, "tester");
    entry.login = LoginType::Key;
    entry.private_key = "lab".to_owned();
    entry.remote_path = "/upload".to_owned();
    entry.proxy = ProxyChoice::Named("socks".to_owned());
    let mut options = settings.site.clone();
    options.sftp_compression = true;
    options.sftp_ciphers = vec!["aes256-ctr".to_owned()];
    options.sftp_macs = vec!["hmac-sha2-512".to_owned()];
    let credentials = Credentials {
        private_key: Some(key),
        proxy_password: Some("tester".to_owned()),
        ..Credentials::default()
    };
    let spec = ConnectionSpec::from_site(&entry, options, &settings, credentials, &[]).unwrap();
    let mut lab = Lab::new(settings.clone());
    lab.open(PaneId::Left, spec).await;
    assert!(
        lab.log
            .iter()
            .any(|(_, text)| text.contains("through the proxy")),
        "{:?}",
        lab.log
    );

    // A file up and down over that connection.
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = format!("{}.bin", unique("stored"));
    std::fs::write(source.path().join(&name), payload(600_000, 5)).unwrap();
    lab.local(PaneId::Right, source.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );
    lab.local(PaneId::Right, back.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(tree(back.path()), tree(source.path()));
    let place = Place::Site {
        key: entry.id.clone(),
        name: entry.name.clone(),
    };
    lab.remove(place, &format!("/upload/{name}"), false).await;

    // The site's own cipher list is what is offered: one this server has
    // off, and no connection is made.
    let mut entry = stored(22, "tester");
    entry.login = LoginType::Normal;
    let mut options = settings.site.clone();
    options.sftp_ciphers = vec!["aes256-cbc".to_owned()];
    options.retry_count = 0;
    let credentials = Credentials {
        password: Some("tester".to_owned()),
        ..Credentials::default()
    };
    let spec = ConnectionSpec::from_site(&entry, options, &settings, credentials, &[]).unwrap();
    lab.send(Request::Connect {
        pane: PaneId::Right,
        spec: Box::new(spec),
    });
    lab.wait("the failure", |event| match event {
        Event::Failed { pane, message } if *pane == Some(PaneId::Right) => {
            assert!(message.to_ascii_lowercase().contains("cipher"), "{message}");
            Some(())
        }
        Event::PaneOpened {
            pane,
            security: PaneSecurity::Encrypted(_),
            ..
        } if *pane == PaneId::Right => panic!("connected with a cipher the server has off"),
        _ => None,
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn commands_typed_on_an_sftp_site_go_to_its_shell() {
    let settings = settings();
    // The second server: the password is asked interactively, and this
    // user has a shell.
    let mut entry = stored(2222, "shell");
    entry.login_commands = vec!["echo logged-in-at-$HOME".to_owned()];
    let credentials = Credentials {
        password: Some("shell".to_owned()),
        ..Credentials::default()
    };
    let spec =
        ConnectionSpec::from_site(&entry, settings.site.clone(), &settings, credentials, &[])
            .unwrap();
    let mut lab = Lab::new(settings);
    lab.open(PaneId::Left, spec).await;
    assert!(
        lab.log
            .iter()
            .any(|(kind, text)| *kind == LogKind::Note && text == "logged-in-at-/home/shell"),
        "the commands sent after login ran: {:?}",
        lab.log
    );

    let marker = unique("made-by-a-command");
    lab.send(Request::Raw {
        pane: PaneId::Left,
        line: format!("touch /home/shell/{marker}; echo done-{marker}"),
    });
    lab.wait("what the command printed", |event| match event {
        Event::Log { text, .. } => (*text == format!("done-{marker}")).then_some(()),
        Event::Failed { message, .. } => panic!("{message}"),
        _ => None,
    })
    .await;
    lab.send(Request::Refresh { pane: PaneId::Left });
    assert!(lab.listing(PaneId::Left).await.contains(&marker));

    // A command that fails says so.
    lab.send(Request::Raw {
        pane: PaneId::Left,
        line: format!("rm /home/shell/{marker} && exit 7"),
    });
    lab.wait("the failure", |event| match event {
        Event::Failed { message, .. } => message.contains("exit status 7").then_some(()),
        _ => None,
    })
    .await;
    lab.send(Request::Refresh { pane: PaneId::Left });
    assert!(!lab.listing(PaneId::Left).await.contains(&marker));
}
