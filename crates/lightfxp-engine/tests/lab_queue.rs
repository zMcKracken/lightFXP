// SPDX-License-Identifier: GPL-3.0-or-later

//! The queue between the real servers of the Docker lab, driven through the
//! engine the way the interface drives it.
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

use lightfxp_config::rules::RuleAction;
use lightfxp_config::{Settings, Site};
use lightfxp_engine::ConnectionSpec;
use lightfxp_engine::queue::{Item, Location, Name, Place, Position, Work};
use lightfxp_engine::service::{self, Engine, Event, ItemState, LogKind, PaneId, Request};
use lightfxp_net::certificates_from_pem;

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
const PROFTPD: Server = Server {
    name: "proftpd",
    host: "10.213.77.21",
    port: 21,
};
const PUREFTPD: Server = Server {
    name: "pureftpd",
    host: "10.213.77.22",
    port: 21,
};
const VSFTPD: Server = Server {
    name: "vsftpd",
    host: "10.213.77.23",
    port: 21,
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

fn spec(server: Server, settings: &Settings) -> ConnectionSpec {
    let address = format!("ftpes://tester:tester@{}:{}/", server.host, server.port);
    let mut spec = ConnectionSpec::from_address(&Site::parse(&address).unwrap(), settings, &[]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    spec.trust.system_roots = false;
    spec.trust.extra_roots = certificates_from_pem(&pem).unwrap();
    spec.name = server.name.to_owned();
    spec
}

fn place(server: Server) -> Place {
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
        let found = tokio::time::timeout(Duration::from_secs(180), async {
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

    /// Shows a site in a pane and waits for its listing.
    async fn connect(&mut self, pane: PaneId, server: Server) {
        let spec = spec(server, &self.settings);
        self.send(Request::Connect {
            pane,
            spec: Box::new(spec),
        });
        self.listing(pane).await;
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

    /// Deletes a folder on a site that one of the panes shows.
    async fn remove(&mut self, server: Server, path: &str) {
        self.send(Request::AddItems {
            items: vec![Item::new(Work::Delete {
                at: Location {
                    place: place(server),
                    path: Name::from(path),
                },
                folder: true,
                include_subfolders: true,
                mask: String::new(),
            })],
            position: Position::Bottom,
        });
        self.send(Request::Start);
        let tally = self.finished().await;
        assert_eq!(
            tally.1,
            0,
            "{path} on {} could not be removed: {:?}",
            server.name,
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

/// Every file under a folder, with its length and a checksum: enough to
/// tell two trees apart without printing megabytes when they differ.
fn tree(root: &Path) -> Vec<(String, Option<(usize, u64)>)> {
    fn checksum(bytes: &[u8]) -> u64 {
        // FNV-1a.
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

/// A release as a scene site holds one: checksum and description first,
/// parts, and a sample in a folder of its own.
fn make_release(root: &Path, name: &str) -> PathBuf {
    let release = root.join(name);
    std::fs::create_dir_all(release.join("Sample")).unwrap();
    std::fs::write(release.join(format!("{name}.sfv")), b"; made for the lab\n").unwrap();
    std::fs::write(release.join(format!("{name}.nfo")), b"about this release\n").unwrap();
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

/// Local to one server, from there to another site to site, and back to
/// this computer: what comes back must be what went out.
async fn round_trip(first: Server, second: Server) {
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = unique("Release");
    make_release(source.path(), &name);
    let mut lab = Lab::new(settings());

    // Up to the first server.
    lab.local(PaneId::Left, source.path()).await;
    lab.connect(PaneId::Right, first).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );

    // From the first to the second, without passing through here.
    lab.connect(PaneId::Left, second).await;
    lab.log.clear();
    assert_eq!(
        lab.transfer(PaneId::Right, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    let commands = lab.commands();
    assert!(
        commands
            .iter()
            .any(|command| command.starts_with("SSCN ON") || command.starts_with("CPSV")),
        "the data between the servers was encrypted: {commands:?}"
    );
    assert!(
        !commands.iter().any(|command| command.starts_with("PROT C")),
        "{commands:?}"
    );

    // Back from the second.
    lab.local(PaneId::Right, back.path()).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert_eq!(
        tree(back.path()),
        tree(source.path()),
        "what came back is what went out"
    );

    // Leave the servers as they were found.
    lab.remove(second, &format!("/{name}")).await;
    lab.connect(PaneId::Left, first).await;
    lab.remove(first, &format!("/{name}")).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_from_here_to_glftpd_to_glftpd_and_back() {
    round_trip(GL1, GL2).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_from_here_to_proftpd_to_glftpd_and_back() {
    round_trip(PROFTPD, GL1).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_from_here_to_pureftpd_to_proftpd_and_back() {
    round_trip(PUREFTPD, PROFTPD).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_from_here_to_vsftpd_to_glftpd_and_back() {
    round_trip(VSFTPD, GL2).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn glftpd_says_what_it_already_has_and_the_queue_drops_it() {
    let source = tempfile::tempdir().unwrap();
    let name = unique("Dupes");
    make_release(source.path(), &name);
    let mut lab = Lab::new(settings());
    lab.local(PaneId::Left, source.path()).await;
    lab.connect(PaneId::Right, GL1).await;
    assert!(
        lab.commands().contains(&"SITE XDUPE 3"),
        "asked for at login"
    );
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (6, 0, 0),
        "{:?}",
        lab.errors()
    );

    // glftpd does not take text uploads. The first text file is refused,
    // sent again as it is, and the lesson is kept for the rest of the
    // connection: FlashFXP's "smart mode".
    let lessons = lab
        .log
        .iter()
        .filter(|(_, text)| text.contains("does not take text transfers"))
        .count();
    assert_eq!(lessons, 1, "{:#?}", lab.log);

    // The same again, with rules that say to overwrite: glftpd refuses the
    // first file as a duplicate and names the others it has.
    lab.log.clear();
    lab.send(Request::Refresh { pane: PaneId::Left });
    lab.listing(PaneId::Left).await;
    lab.send(Request::Transfer {
        from: PaneId::Left,
        names: vec![name.as_bytes().to_vec()],
    });
    let mut removed = 0;
    let mut failed_states = 0;
    let (done, failed, _) = lab
        .wait("the end of the second run", |event| match event {
            Event::QueueRemoved { ids } => {
                removed += ids.len();
                None
            }
            Event::ItemState {
                state: ItemState::Failed(_),
                ..
            } => {
                failed_states += 1;
                None
            }
            Event::QueueFinished {
                done,
                failed,
                skipped,
                ..
            } => Some((*done, *failed, *skipped)),
            _ => None,
        })
        .await;
    assert_eq!(done, 0, "nothing was uploaded twice");
    assert!(
        removed > 0,
        "files named in the refusal left the queue untried: {:#?}",
        lab.log
    );
    assert_eq!(failed, failed_states);
    assert!(
        removed + failed >= 6,
        "all six files were accounted for: {removed} removed, {failed} failed"
    );
    let stores = lab
        .commands()
        .iter()
        .filter(|command| command.starts_with("STOR "))
        .count();
    assert!(
        stores < 6,
        "{stores} uploads were attempted, fewer than the six files"
    );
    assert!(
        lab.log
            .iter()
            .any(|(_, text)| text.contains("already there"))
    );

    lab.remove(GL1, &format!("/{name}")).await;
}

/// A download is aborted half way, the connection is used again, and the
/// next run continues the file.
async fn abort_and_resume(server: Server) {
    let source = tempfile::tempdir().unwrap();
    let back = tempfile::tempdir().unwrap();
    let name = format!("{}.bin", unique("big"));
    let content = payload(12_000_000, 77);
    std::fs::write(source.path().join(&name), &content).unwrap();

    let mut settings = settings();
    settings.rules.no_match = RuleAction::Resume;
    settings.transfer.no_speed_limit_on_local_network = false;
    let mut lab = Lab::new(settings);
    lab.local(PaneId::Left, source.path()).await;
    lab.connect(PaneId::Right, server).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );

    // Down again, slowly enough to be stopped half way.
    lab.local(PaneId::Left, back.path()).await;
    lab.send(Request::SetSpeedLimits {
        download: Some(3000),
        upload: None,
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
        matches!(event, Event::Progress { bytes, .. } if *bytes > 3_000_000).then_some(())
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
    let partial = std::fs::metadata(back.path().join(&name)).unwrap().len();
    assert!(partial > 0 && partial < 12_000_000, "{partial}");

    // The connection survived the abort, or was made again: either way it works.
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    assert!(lab.listing(PaneId::Right).await.contains(&name));

    lab.send(Request::SetSpeedLimits {
        download: None,
        upload: None,
    });
    lab.log.clear();
    lab.send(Request::Start);
    assert_eq!(lab.finished().await, (1, 0, 0), "{:?}", lab.errors());
    assert!(
        std::fs::read(back.path().join(&name)).unwrap() == content,
        "the two halves fit"
    );
    assert!(
        lab.commands()
            .iter()
            .any(|command| command.starts_with("REST ") && *command != "REST 0"),
        "{:?}",
        lab.commands()
    );

    lab.send(Request::AddItems {
        items: vec![Item::new(Work::Delete {
            at: Location {
                place: place(server),
                path: Name::from(format!("/{name}").as_str()),
            },
            folder: false,
            include_subfolders: true,
            mask: String::new(),
        })],
        position: Position::Bottom,
    });
    lab.send(Request::Start);
    assert_eq!(lab.finished().await.1, 0, "{:?}", lab.errors());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_aborted_download_from_glftpd_is_resumed() {
    abort_and_resume(GL1).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_aborted_download_from_proftpd_is_resumed() {
    abort_and_resume(PROFTPD).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_aborted_download_from_pureftpd_is_resumed() {
    abort_and_resume(PUREFTPD).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_aborted_download_from_vsftpd_is_resumed() {
    abort_and_resume(VSFTPD).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_upload_keeps_the_date_of_the_file_where_the_server_can_set_it() {
    let source = tempfile::tempdir().unwrap();
    let name = format!("{}.bin", unique("dated"));
    std::fs::write(source.path().join(&name), b"an old file").unwrap();
    // 2020-09-13 12:26:40 UTC.
    let old = std::time::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    std::fs::File::options()
        .write(true)
        .open(source.path().join(&name))
        .unwrap()
        .set_modified(old)
        .unwrap();

    let mut settings = settings();
    settings.rules.preserve_date_upload = true;
    let mut lab = Lab::new(settings);
    lab.local(PaneId::Left, source.path()).await;
    lab.connect(PaneId::Right, PROFTPD).await;
    assert_eq!(
        lab.transfer(PaneId::Left, &name).await,
        (1, 0, 0),
        "{:?}",
        lab.errors()
    );
    assert!(
        lab.commands()
            .iter()
            .any(|command| *command == format!("MFMT 20200913122640 /{name}")),
        "{:?}",
        lab.commands()
    );
    lab.log.clear();
    lab.send(Request::Raw {
        pane: PaneId::Right,
        line: format!("MDTM /{name}"),
    });
    lab.wait("the date as the server has it", |event| match event {
        Event::Log {
            kind: LogKind::Reply,
            text,
            ..
        } => text.starts_with("213 20200913122640").then_some(()),
        Event::Failed { message, .. } => panic!("{message}"),
        _ => None,
    })
    .await;
    lab.send(Request::Raw {
        pane: PaneId::Right,
        line: format!("DELE /{name}"),
    });
}

/// The preferences with one proxy profile for every real proxy of the lab.
fn settings_with_proxies() -> Settings {
    use lightfxp_config::settings::Proxy;
    let mut settings = settings();
    let profile = |name: &str, kind: u8, port: u16, user: &str| Proxy {
        name: name.to_owned(),
        kind,
        host: "10.213.77.71".to_owned(),
        port,
        user: user.to_owned(),
        prompt_for_password: false,
    };
    settings.proxies.profiles = vec![
        profile("socks4", 1, 1080, ""),
        profile("socks4a", 2, 1080, ""),
        profile("socks5", 3, 1080, ""),
        profile("socks5-password", 3, 1081, "tester"),
        profile("http", 4, 8888, ""),
        profile("http-password", 4, 8889, "tester"),
        profile("ftp-proxy", 12, 2121, ""),
    ];
    settings
}

/// A release goes up to ProFTPD and comes back, every connection of it
/// through a proxy: the Site Manager's "Proxy Server" at work.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_goes_up_and_comes_back_through_every_proxy() {
    use lightfxp_config::choices::ProxyChoice;

    let settings = settings_with_proxies();
    for (name, password, encrypted) in [
        ("socks4", None, true),
        ("socks4a", None, true),
        ("socks5", None, true),
        ("socks5-password", Some("tester"), true),
        ("http", None, true),
        ("http-password", Some("tester"), true),
        // The FTP proxy reads the dialogue, so it cannot be encrypted.
        ("ftp-proxy", None, false),
    ] {
        let source = tempfile::tempdir().unwrap();
        let back = tempfile::tempdir().unwrap();
        let release = unique("Proxied");
        make_release(source.path(), &release);

        let mut lab = Lab::new(settings.clone());
        lab.local(PaneId::Left, source.path()).await;
        let scheme = if encrypted { "ftpes" } else { "ftp" };
        let address = format!(
            "{scheme}://tester:tester@{}:{}/",
            PROFTPD.host, PROFTPD.port
        );
        let mut spec =
            ConnectionSpec::from_address(&Site::parse(&address).unwrap(), &settings, &[])
                .through(&settings, &ProxyChoice::Named(name.to_owned()), password)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        let ca = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
        spec.trust.system_roots = false;
        spec.trust.extra_roots = certificates_from_pem(&std::fs::read(ca).unwrap()).unwrap();
        spec.name = PROFTPD.name.to_owned();
        lab.send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(spec),
        });
        lab.listing(PaneId::Right).await;

        assert_eq!(
            lab.transfer(PaneId::Left, &release).await,
            (6, 0, 0),
            "{name}: {:?}",
            lab.errors()
        );
        lab.local(PaneId::Left, back.path()).await;
        assert_eq!(
            lab.transfer(PaneId::Right, &release).await,
            (6, 0, 0),
            "{name}: {:?}",
            lab.errors()
        );
        assert_eq!(
            tree(back.path()),
            tree(source.path()),
            "{name}: what came back is what went out"
        );

        lab.remove(PROFTPD, &format!("/{release}")).await;
    }
}

/// ProFTPD aborts a compressed upload that expands enormously. The engine
/// sends the file again without compression, and keeps compressing off for
/// the rest of the connection.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_compressed_transfer_that_fails_is_sent_again_without_compression() {
    let source = tempfile::tempdir().unwrap();
    let name = format!("{}.bin", unique("zeros"));
    let other = format!("{}.bin", unique("text"));
    std::fs::write(source.path().join(&name), vec![0u8; 3_000_000]).unwrap();
    std::fs::write(source.path().join(&other), b"an ordinary file\n").unwrap();

    let mut settings = settings();
    settings.transfer.no_mode_z_on_local_network = false;
    settings.site.mode_z_upload = true;
    settings.transfer.retry_uploads = 0;
    let mut lab = Lab::new(settings);
    lab.local(PaneId::Left, source.path()).await;
    lab.connect(PaneId::Right, PROFTPD).await;
    lab.send(Request::Transfer {
        from: PaneId::Left,
        names: vec![name.as_bytes().to_vec(), other.as_bytes().to_vec()],
    });
    assert_eq!(lab.finished().await, (2, 0, 0), "{:?}", lab.errors());
    let commands = lab.commands();
    assert_eq!(
        commands
            .iter()
            .filter(|command| **command == "MODE Z")
            .count(),
        1
    );
    assert_eq!(
        commands
            .iter()
            .filter(|command| **command == "MODE S")
            .count(),
        1,
        "back to plain, once"
    );
    assert!(
        lab.log
            .iter()
            .any(|(_, text)| text.contains("again without compression"))
    );

    // What is on the server is the whole file.
    lab.send(Request::Refresh {
        pane: PaneId::Right,
    });
    let size = lab
        .wait("the server's listing", |event| match event {
            Event::Listing {
                pane: PaneId::Right,
                entries,
                ..
            } => entries
                .iter()
                .find(|entry| entry.name == name.as_bytes())
                .map(|entry| entry.size),
            _ => None,
        })
        .await;
    assert_eq!(size, Some(3_000_000));
    for file in [&name, &other] {
        lab.send(Request::Raw {
            pane: PaneId::Right,
            line: format!("DELE /{file}"),
        });
    }
}

/// The lab's deliberately old server, reached through the engine: only a
/// site marked as legacy gets to it, and a site that is not is told why.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_legacy_site_is_reached_only_when_marked_as_one() {
    use lightfxp_config::choices::{ConnectionType, TlsFloor};
    use lightfxp_config::{SiteEntry, SiteOptions};
    use lightfxp_engine::{Credentials, LEGACY_TLS_AVAILABLE, SpecError};

    let settings = settings();
    let entry = |port: u16, connection| SiteEntry {
        connection,
        addresses: vec![format!("10.213.77.51:{port}")],
        user: "tester".to_owned(),
        ..SiteEntry::named("Old site")
    };
    let build = |entry: &SiteEntry, options: SiteOptions| {
        let credentials = Credentials {
            password: Some("tester".to_owned()),
            ..Credentials::default()
        };
        ConnectionSpec::from_site(entry, options, &settings, credentials, &[]).map(|mut spec| {
            let ca = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
            spec.trust.system_roots = false;
            spec.trust.extra_roots = certificates_from_pem(&std::fs::read(ca).unwrap()).unwrap();
            spec
        })
    };
    let old = SiteOptions {
        tls_minimum_version: TlsFloor::Tls10,
        ..SiteOptions::default()
    };

    if !LEGACY_TLS_AVAILABLE {
        // Built without the backend: the site is refused before anything is sent.
        assert_eq!(
            build(&entry(21, ConnectionType::FtpExplicitTls), old).unwrap_err(),
            SpecError::LegacyTls
        );
        eprintln!("built without legacy-tls: the rest of this test needs it");
        return;
    }

    // Not marked: the default backend, which the server turns away. That
    // is told apart from other failures and handed back with the
    // connection, so that whoever asked can agree to the legacy backend
    // and connect again. The listener on 2121 is the kind met in the wild:
    // TLS 1.2, but with ciphers the default backend does not have.
    for (port, protocol) in [(21, "TLS 1.1"), (2121, "TLS 1.2")] {
        let mut lab = Lab::new(settings.clone());
        let mut spec = build(
            &entry(port, ConnectionType::FtpExplicitTls),
            SiteOptions::default(),
        )
        .unwrap();
        assert!(spec.legacy.is_none());
        // A refusal of this kind is not tried again: there would be a
        // "Trying again" in the log, and a long wait.
        spec.retries = 3;
        lab.send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(spec),
        });
        let (mut spec, reason) = lab
            .wait("the refusal", |event| match event {
                Event::EncryptionRefused {
                    pane: PaneId::Right,
                    spec,
                    host,
                    reason,
                } => {
                    assert_eq!(host, "10.213.77.51");
                    Some((spec.clone(), reason.clone()))
                }
                Event::Failed { message, .. } => panic!("port {port}: {message}"),
                Event::Listing { .. } => panic!("the default backend must not get through"),
                _ => None,
            })
            .await;
        println!("LEGACY port {port}: refused by the default backend, {reason}");
        assert!(
            !lab.log
                .iter()
                .any(|(_, text)| text.contains("Trying again")),
            "port {port}: {:?}",
            lab.log
        );
        assert!(
            lab.log
                .iter()
                .any(|(_, text)| text.contains("no longer considered secure")),
            "port {port}: the log says why"
        );

        // Agreed to: the same connection, marked, gets through.
        assert!(spec.allow_legacy_tls());
        assert_eq!(spec.legacy, Some(lightfxp_engine::LegacyTls::widest()));
        lab.send(Request::Connect {
            pane: PaneId::Right,
            spec,
        });
        let security = lab
            .wait("the old site", |event| match event {
                Event::PaneOpened { security, .. } => Some(security.clone()),
                Event::Failed { message, .. } => panic!("port {port}: {message}"),
                Event::EncryptionRefused { .. } => panic!("port {port}: asked twice"),
                _ => None,
            })
            .await;
        assert_eq!(
            security,
            lightfxp_engine::PaneSecurity::Encrypted(protocol.to_owned()),
            "port {port}"
        );
    }

    // Marked: each of the three old listeners, with a release up and back.
    for (port, connection, protocol) in [
        (21, ConnectionType::FtpExplicitTls, "TLS 1."),
        (990, ConnectionType::FtpImplicit, "TLS 1.0"),
        (2121, ConnectionType::FtpExplicitTls, "TLS 1.2"),
    ] {
        let source = tempfile::tempdir().unwrap();
        let back = tempfile::tempdir().unwrap();
        let release = unique("Legacy");
        make_release(source.path(), &release);
        let mut lab = Lab::new(settings.clone());
        lab.local(PaneId::Left, source.path()).await;
        // A stored site is known in the queue by its identifier.
        let site = entry(port, connection);
        let key = site.id.clone();
        let spec = build(&site, old.clone()).unwrap();
        assert!(spec.legacy.is_some());
        lab.send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(spec),
        });
        let security = lab
            .wait("the old site", |event| match event {
                Event::PaneOpened { security, .. } => Some(security.clone()),
                Event::Failed { message, .. } => panic!("port {port}: {message}"),
                _ => None,
            })
            .await;
        assert!(
            matches!(&security, lightfxp_engine::PaneSecurity::Encrypted(name) if name.starts_with(protocol)),
            "port {port}: {security:?}"
        );
        assert!(
            lab.log
                .iter()
                .any(|(_, text)| text.contains("marked as legacy")),
            "the log says what is being used"
        );
        lab.listing(PaneId::Right).await;
        assert_eq!(
            lab.transfer(PaneId::Left, &release).await,
            (6, 0, 0),
            "port {port}: {:?}",
            lab.errors()
        );
        lab.local(PaneId::Left, back.path()).await;
        assert_eq!(
            lab.transfer(PaneId::Right, &release).await,
            (6, 0, 0),
            "port {port}: {:?}",
            lab.errors()
        );
        assert_eq!(tree(back.path()), tree(source.path()), "port {port}");

        lab.send(Request::AddItems {
            items: vec![Item::new(Work::Delete {
                at: Location {
                    place: Place::Site {
                        key,
                        name: "Old site".to_owned(),
                    },
                    path: Name::from(format!("/{release}").as_str()),
                },
                folder: true,
                include_subfolders: true,
                mask: String::new(),
            })],
            position: Position::Bottom,
        });
        lab.send(Request::Start);
        assert_eq!(lab.finished().await.1, 0, "port {port}: {:?}", lab.errors());
    }
}

/// The last line of a reply: three digits and a space.
async fn reply(
    lines: &mut tokio::io::Lines<tokio::io::BufReader<tokio::net::tcp::OwnedReadHalf>>,
) -> Option<String> {
    loop {
        let line = lines.next_line().await.ok()??;
        let bytes = line.as_bytes();
        if bytes.len() >= 4 && bytes[..3].iter().all(u8::is_ascii_digit) && bytes[3] == b' ' {
            return Some(line);
        }
    }
}

/// A plain connection to a lab server, logged in and kept busy with `NOOP`
/// until told to go quiet: what another client of the same account looks
/// like to the server.
struct Holder {
    quiet: tokio::sync::watch::Sender<bool>,
    task: tokio::task::JoinHandle<bool>,
}

impl Holder {
    async fn log_in(server: Server, user: &str, password: &str) -> Self {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let stream = tokio::net::TcpStream::connect((server.host, server.port))
            .await
            .unwrap();
        let (reading, mut writing) = stream.into_split();
        let mut lines = BufReader::new(reading).lines();
        reply(&mut lines).await.unwrap();
        for command in [format!("USER {user}"), format!("PASS {password}")] {
            writing
                .write_all(format!("{command}\r\n").as_bytes())
                .await
                .unwrap();
        }
        reply(&mut lines).await.unwrap();
        let logged_in = reply(&mut lines).await.unwrap();
        assert!(logged_in.starts_with("230"), "{logged_in}");
        let (quiet, mut told) = tokio::sync::watch::channel(false);
        // Returns whether the server was still answering at the end.
        let task = tokio::spawn(async move {
            loop {
                if *told.borrow() {
                    // Quiet from now on: only watch for the server hanging up.
                    return lines.next_line().await.ok().flatten().is_some();
                }
                if writing.write_all(b"NOOP\r\n").await.is_err()
                    || reply(&mut lines).await.is_none()
                {
                    return false;
                }
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_millis(150)) => {}
                    _ = told.changed() => {}
                }
            }
        });
        Self { quiet, task }
    }

    fn go_quiet(&self) {
        let _ = self.quiet.send(true);
    }
}

/// glftpd lets an account in only so many times at once, and offers
/// `!user` to drop the connections of that account that it takes for dead.
/// Recorded in the lab: dead means idle for more than a second or so
/// ("Killed 1 (idle 2 sec) out of 1 connection"); with none idle it answers
/// "230- No dead connections found" followed by "530 ...", two codes in
/// one reply, and hangs up. The refusal reported is then the first one.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_account_at_its_login_limit_is_asked_to_drop_dead_connections_if_the_site_says_so() {
    let mut settings = settings();
    settings.site.retry_count = 0;
    let user = format!("g{}", std::process::id() % 1_000_000);
    let as_user = |name: &str, password: &str, kill_ghosts: bool| {
        let mut made = spec(GL2, &settings);
        made.user = name.to_owned();
        made.password = password.to_owned();
        made.options.kill_ghost_logins = kill_ghosts;
        made
    };

    // The site operator makes an account that may log in once.
    let mut admin = Lab::new(settings.clone());
    admin.send(Request::Connect {
        pane: PaneId::Left,
        spec: Box::new(as_user("glftpd", "glftpd", false)),
    });
    admin.listing(PaneId::Left).await;
    for line in [
        format!("SITE ADDUSER {user} secret1 *@10.213.77.*"),
        format!("SITE CHANGE {user} num_logins 1"),
    ] {
        admin.send(Request::Raw {
            pane: PaneId::Left,
            line,
        });
    }
    // The limit is in place before anyone logs in: the answer awaited is
    // the one to the second command.
    let mut changing = false;
    admin
        .wait("the account to be set up", |event| match event {
            Event::Log {
                kind: LogKind::Command,
                text,
                ..
            } => {
                changing |= text.starts_with("SITE CHANGE");
                None
            }
            Event::Log {
                kind: LogKind::Reply,
                text,
                ..
            } => (changing && text.starts_with("200 ")).then_some(()),
            Event::Failed { message, .. } => panic!("{message}"),
            _ => None,
        })
        .await;
    // glftpd hangs up on an account made a moment ago.
    tokio::time::sleep(Duration::from_millis(700)).await;

    // Its one login is taken by a client that is busy.
    let holder = Holder::log_in(GL2, &user, "secret1").await;
    let users_asked = |lab: &Lab| -> Vec<String> {
        lab.commands()
            .into_iter()
            .filter(|command| command.starts_with("USER "))
            .map(str::to_owned)
            .collect()
    };
    for kill_ghosts in [false, true] {
        let mut second = Lab::new(settings.clone());
        second.send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(as_user(&user, "secret1", kill_ghosts)),
        });
        let refusal = second
            .wait("the refusal", |event| match event {
                Event::Failed { message, .. } => Some(message.clone()),
                Event::Listing { .. } => panic!("let in beside a connection that is in use"),
                _ => None,
            })
            .await;
        assert!(refusal.contains("simultaneous logins"), "{refusal}");
        if kill_ghosts {
            assert_eq!(
                users_asked(&second),
                [format!("USER {user}"), format!("USER !{user}")],
                "once as itself, then once asking for dead connections to go"
            );
        } else {
            assert_eq!(
                users_asked(&second),
                [format!("USER {user}")],
                "not unless the site says so"
            );
        }
    }

    // The other client goes idle. Without the option it still holds the
    // account; with it, glftpd takes the idle connection for dead.
    holder.go_quiet();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let mut without = Lab::new(settings.clone());
    without.send(Request::Connect {
        pane: PaneId::Right,
        spec: Box::new(as_user(&user, "secret1", false)),
    });
    without
        .wait("the refusal", |event| match event {
            Event::Failed { message, .. } => message.contains("simultaneous logins").then_some(()),
            Event::Listing { .. } => panic!("the limit was not enforced"),
            _ => None,
        })
        .await;
    let mut with = Lab::new(settings.clone());
    with.send(Request::Connect {
        pane: PaneId::Right,
        spec: Box::new(as_user(&user, "secret1", true)),
    });
    with.listing(PaneId::Right).await;
    assert_eq!(
        users_asked(&with),
        [format!("USER {user}"), format!("USER !{user}")]
    );
    assert!(
        with.log.iter().any(|(_, text)| text.contains("Killed 1")),
        "what glftpd did is in the log: {:?}",
        with.log
    );
    let still_answering = tokio::time::timeout(Duration::from_secs(10), holder.task)
        .await
        .expect("the idle connection ends")
        .unwrap();
    assert!(!still_answering, "the idle connection was the one dropped");

    // An account that is online is not purged: the one connection left goes first.
    with.send(Request::Disconnect {
        pane: PaneId::Right,
    });
    drop(with);
    tokio::time::sleep(Duration::from_secs(1)).await;
    admin.log.clear();
    for line in [format!("SITE DELUSER {user}"), format!("SITE PURGE {user}")] {
        admin.send(Request::Raw {
            pane: PaneId::Left,
            line,
        });
    }
    // Tidying up is not what is being tested: it is given a moment, and
    // what the server said is shown if it did not happen.
    let removed = tokio::time::timeout(
        Duration::from_secs(15),
        admin.wait("the account to be removed", |event| match event {
            Event::Log { text, .. } => {
                (text.contains("purge") && !text.contains("Failed purge")).then_some(())
            }
            Event::Failed { .. } => Some(()),
            _ => None,
        }),
    )
    .await;
    if removed.is_err() {
        eprintln!("the account {user} was not removed: {:?}", admin.log);
    }
}

/// FlashFXP "Tools > Server File Search" against the real servers: each
/// has its own idea of a listing asked for by path, and the search lists
/// nothing but by path.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_release_is_found_by_searching_each_kind_of_server() {
    use lightfxp_engine::search::{Criteria, Wanted};

    for server in [GL1, PROFTPD, PUREFTPD, VSFTPD] {
        let source = tempfile::tempdir().unwrap();
        let name = unique("Sought");
        make_release(source.path(), &name);
        let mut lab = Lab::new(settings());
        lab.local(PaneId::Left, source.path()).await;
        lab.connect(PaneId::Right, server).await;
        assert_eq!(
            lab.transfer(PaneId::Left, &name).await,
            (6, 0, 0),
            "{}: {:?}",
            server.name,
            lab.errors()
        );

        let mut search = async |criteria: Criteria| {
            lab.send(Request::Search {
                pane: PaneId::Right,
                criteria: Box::new(criteria),
            });
            let mut found = Vec::new();
            let stopped = lab
                .wait("the end of the search", |event| match event {
                    Event::SearchFound { hits, .. } => {
                        found.extend(hits.iter().map(|hit| {
                            (
                                String::from_utf8_lossy(&hit.folder).into_owned(),
                                String::from_utf8_lossy(&hit.entry.name).into_owned(),
                                hit.entry.size,
                            )
                        }));
                        None
                    }
                    Event::SearchEnded { stopped, .. } => Some(*stopped),
                    _ => None,
                })
                .await;
            assert!(!stopped, "{}", server.name);
            found.sort();
            found
        };

        // The sample, two folders below where the pane is, with its size.
        let sample = search(Criteria {
            name: format!("{name}*.mkv"),
            ..Criteria::default()
        })
        .await;
        assert_eq!(
            sample,
            [(
                format!("/{name}/Sample"),
                format!("{name}.sample.mkv"),
                Some(700_000)
            )],
            "{}",
            server.name
        );
        // The parts by size, starting in the release itself.
        let parts = search(Criteria {
            look_in: format!("/{name}").into_bytes(),
            at_least: Some(1_000_000),
            ..Criteria::default()
        })
        .await;
        assert_eq!(
            parts
                .iter()
                .map(|(_, file, _)| file.clone())
                .collect::<Vec<_>>(),
            [
                format!("{name}.r00"),
                format!("{name}.r01"),
                format!("{name}.r02")
            ],
            "{}",
            server.name
        );
        // Only so deep: the release, not the folder in it.
        let folders = search(Criteria {
            name: "Sample".to_owned(),
            look_in: b"/".to_vec(),
            wanted: Wanted::Folders,
            depth: 1,
            ..Criteria::default()
        })
        .await;
        assert!(
            !folders.iter().any(|(folder, _, _)| folder.contains(&name)),
            "{}: {folders:?}",
            server.name
        );

        lab.remove(server, &format!("/{name}")).await;
    }
}
