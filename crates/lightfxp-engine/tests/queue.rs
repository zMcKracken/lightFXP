// SPDX-License-Identifier: GPL-3.0-or-later

//! The queue at work, driven through the engine the way the interface
//! drives it, against an FTP server running inside the test process.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    clippy::assigning_clones,
    clippy::case_sensitive_file_extension_comparisons,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lightfxp_config::choices::{CaseConversion, TransferMode};
use lightfxp_config::rules::{ErrorAction, RuleAction, SelectiveAction, SkipCompare, SkipEntry};
use lightfxp_config::{Settings, Site};
use lightfxp_engine::queue::{
    Item, Location, Move, Name, Place, Position, Queue, Synchronization, Work,
};
use lightfxp_engine::service::{
    self, Engine, Event, ItemState, LogKind, PaneId, Request, TransferKind,
};
use lightfxp_engine::{Answer, ConnectionSpec};
use tokio::net::TcpListener;

async fn start_server(root: PathBuf) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let root = root.clone();
            let server = libunftp::ServerBuilder::new(Box::new(move || {
                unftp_sbe_fs::Filesystem::new(root.clone()).unwrap()
            }))
            .build()
            .unwrap();
            tokio::spawn(async move {
                let _ = server.service(stream).await;
            });
        }
    });
    address
}

/// Everything a test needs: a local folder on the left, a site on the right.
struct Bench {
    engine: Engine,
    local: tempfile::TempDir,
    remote: tempfile::TempDir,
    address: SocketAddr,
    /// Every log line seen so far.
    log: Vec<(LogKind, String)>,
}

fn settings() -> Settings {
    let mut settings = Settings::new();
    settings.site.retry_count = 0;
    // Tests that are not about asking do not want to be asked.
    settings.rules.no_match = RuleAction::Overwrite;
    settings
}

fn spec_for(address: SocketAddr, settings: &Settings) -> ConnectionSpec {
    let site = Site::parse(&format!(
        "ftp://tester:secret@127.0.0.1:{}/",
        address.port()
    ))
    .unwrap();
    ConnectionSpec::from_address(&site, settings, &[])
}

impl Bench {
    /// Prepares the two folders with `prepare`, then opens them in the panes.
    async fn with(
        settings: Settings,
        prepare: impl FnOnce(&Path, &Path),
        adjust: impl FnOnce(&mut ConnectionSpec),
    ) -> Self {
        let local = tempfile::tempdir().unwrap();
        let remote = tempfile::tempdir().unwrap();
        prepare(local.path(), remote.path());
        let address = start_server(remote.path().to_owned()).await;
        let engine = service::start(Arc::new(|| {}));
        let mut bench = Self {
            engine,
            local,
            remote,
            address,
            log: Vec::new(),
        };
        bench.open(settings, adjust).await;
        bench
    }

    async fn new(prepare: impl FnOnce(&Path, &Path)) -> Self {
        Self::with(settings(), prepare, |_| {}).await
    }

    /// Configures the engine and opens both panes.
    async fn open(&mut self, settings: Settings, adjust: impl FnOnce(&mut ConnectionSpec)) {
        let mut spec = spec_for(self.address, &settings);
        adjust(&mut spec);
        self.send(Request::Configure {
            settings: Box::new(settings),
            autosave: None,
        });
        self.send(Request::OpenLocal {
            pane: PaneId::Left,
            path: self.local.path().to_owned(),
        });
        self.send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(spec),
        });
        self.wait("the site's listing", |event| {
            matches!(
                event,
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                }
            )
            .then_some(())
        })
        .await;
    }

    fn send(&self, request: Request) {
        self.engine.requests.send(request).unwrap();
    }

    /// Waits for the first event the closure accepts. Log lines are kept.
    async fn wait<T>(&mut self, what: &str, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
        let log = &mut self.log;
        let events = &mut self.engine.events;
        let found = tokio::time::timeout(Duration::from_secs(30), async {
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
            panic!(
                "timed out waiting for {what}; the log so far: {:#?}",
                self.log
            )
        })
    }

    /// Waits for the queue to be worked through; returns (done, failed, skipped).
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

    /// Transfers entries of a pane to the other and waits for the end.
    async fn transfer(&mut self, from: PaneId, names: &[&str]) -> (usize, usize, usize) {
        self.send(Request::Refresh { pane: from });
        self.wait("a fresh listing", |event| {
            matches!(event, Event::Listing { pane, .. } if *pane == from).then_some(())
        })
        .await;
        self.send(Request::Transfer {
            from,
            names: names.iter().map(|name| name.as_bytes().to_vec()).collect(),
        });
        self.finished().await
    }

    fn commands(&self) -> Vec<&str> {
        self.log
            .iter()
            .filter(|(kind, _)| *kind == LogKind::Command)
            .map(|(_, text)| text.as_str())
            .collect()
    }

    fn site(&self) -> Place {
        Place::Site {
            key: format!("tester@127.0.0.1:{}", self.address.port()),
            name: "127.0.0.1".to_owned(),
        }
    }

    fn local_file(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.local.path().join(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }

    fn remote_file(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.remote.path().join(name))
            .unwrap_or_else(|error| panic!("{name}: {error}"))
    }
}

/// Bytes that differ along the file, so that a misplaced resume shows.
fn pattern(length: usize) -> Vec<u8> {
    (0..length)
        .map(|index| u8::try_from((index * 7 + index / 251) % 251).unwrap())
        .collect()
}

fn tree(root: &Path) -> Vec<String> {
    fn walk(base: &Path, folder: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let relative = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if path.is_dir() {
                found.push(format!("{relative}/"));
                walk(base, &path, found);
            } else {
                found.push(relative);
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

// ---- Folders -----------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_goes_up_and_comes_back_whole_with_priority_files_first() {
    let mut bench = Bench::new(|local, _| {
        let release = local.join("Release");
        std::fs::create_dir_all(release.join("Sample")).unwrap();
        std::fs::create_dir_all(release.join("Empty")).unwrap();
        std::fs::write(release.join("b.r01"), pattern(40_000)).unwrap();
        std::fs::write(release.join("a.r00"), pattern(50_000)).unwrap();
        std::fs::write(release.join("check.sfv"), b"a.r00 12345678\n").unwrap();
        std::fs::write(release.join("info.nfo"), b"about this\n").unwrap();
        std::fs::write(release.join("Sample/sample.mkv"), pattern(30_000)).unwrap();
    })
    .await;

    // Up.
    bench.send(Request::Refresh { pane: PaneId::Left });
    bench.send(Request::Transfer {
        from: PaneId::Left,
        names: vec![b"Release".to_vec()],
    });
    let mut started = Vec::new();
    let mut names = std::collections::HashMap::new();
    let (done, failed, skipped) = bench
        .wait("the upload of the folder", |event| match event {
            Event::QueueAdded { items, .. } => {
                for item in items {
                    names.insert(item.id, item.name.clone());
                    assert_eq!(item.kind, TransferKind::Upload);
                }
                None
            }
            Event::ItemState {
                id,
                state: ItemState::Active,
            } => {
                started.push(names[id].clone());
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
    assert_eq!((failed, skipped), (0, 0));
    assert_eq!(done, 5, "the five files: folders are opened, not counted");
    assert_eq!(
        started,
        [
            "Release",
            "check.sfv",
            "info.nfo",
            "a.r00",
            "b.r01",
            "Empty",
            "Sample",
            "sample.mkv"
        ],
        "the priority list first, then files by name, then folders"
    );
    assert_eq!(tree(bench.remote.path()), tree(bench.local.path()));
    assert_eq!(bench.remote_file("Release/a.r00"), pattern(50_000));

    // And back, into an empty folder.
    let back = tempfile::tempdir().unwrap();
    bench.send(Request::OpenLocal {
        pane: PaneId::Left,
        path: back.path().to_owned(),
    });
    assert_eq!(bench.transfer(PaneId::Right, &["Release"]).await, (5, 0, 0));
    assert_eq!(tree(back.path()), tree(bench.local.path()));
    assert_eq!(
        std::fs::read(back.path().join("Release/Sample/sample.mkv")).unwrap(),
        pattern(30_000)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn empty_folders_can_be_left_out() {
    let mut settings = settings();
    settings.filters.skip_empty_folders = true;
    let mut bench = Bench::with(
        settings,
        |local, _| {
            std::fs::create_dir_all(local.join("Top/Empty")).unwrap();
            std::fs::write(local.join("Top/file.bin"), b"data").unwrap();
        },
        |_| {},
    )
    .await;
    assert_eq!(bench.transfer(PaneId::Left, &["Top"]).await, (1, 0, 1));
    assert_eq!(tree(bench.remote.path()), ["Top/", "Top/file.bin"]);
}

// ---- Files that already exist --------------------------------------------------

/// A download whose destination already holds the first 40 000 bytes.
async fn download_onto_a_partial_file(action: RuleAction) -> Bench {
    let mut settings = settings();
    settings.rules.no_match = action;
    let bench = Bench::with(
        settings,
        |local, remote| {
            std::fs::write(remote.join("file.bin"), pattern(100_000)).unwrap();
            std::fs::write(local.join("file.bin"), &pattern(100_000)[..40_000]).unwrap();
        },
        |_| {},
    )
    .await;
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![b"file.bin".to_vec()],
    });
    bench
}

#[tokio::test(flavor = "multi_thread")]
async fn every_action_on_a_file_that_already_exists() {
    // Overwrite: the whole file again.
    let mut bench = download_onto_a_partial_file(RuleAction::Overwrite).await;
    assert_eq!(bench.finished().await, (1, 0, 0));
    assert_eq!(bench.local_file("file.bin"), pattern(100_000));
    assert!(
        !bench
            .commands()
            .iter()
            .any(|command| command.starts_with("REST"))
    );

    // Skip: left as it was.
    let mut bench = download_onto_a_partial_file(RuleAction::Skip).await;
    assert_eq!(bench.finished().await, (0, 0, 1));
    assert_eq!(bench.local_file("file.bin").len(), 40_000);
    assert!(
        !bench
            .commands()
            .iter()
            .any(|command| command.starts_with("RETR")),
        "nothing was asked of the server"
    );

    // Resume: only what is missing.
    let mut bench = download_onto_a_partial_file(RuleAction::Resume).await;
    assert_eq!(bench.finished().await, (1, 0, 0));
    assert_eq!(bench.local_file("file.bin"), pattern(100_000));
    assert!(
        bench.commands().contains(&"REST 40000"),
        "{:?}",
        bench.commands()
    );

    // Rename: the old file is set aside, the new one arrives whole.
    let mut bench = download_onto_a_partial_file(RuleAction::Rename).await;
    assert_eq!(bench.finished().await, (1, 0, 0));
    assert_eq!(bench.local_file("file.bin"), pattern(100_000));
    let kept: Vec<String> = tree(bench.local.path())
        .into_iter()
        .filter(|name| name != "file.bin")
        .collect();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(
        kept[0].starts_with("file_20") && kept[0].ends_with(".bin"),
        "{kept:?}"
    );
    assert_eq!(
        bench.local_file(&kept[0]).len(),
        40_000,
        "the old content is kept under the new name"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn asking_and_each_answer() {
    for (answer, expected_length, expected_tally) in [
        (Answer::Overwrite, 100_000, (1, 0, 0)),
        (Answer::Resume, 100_000, (1, 0, 0)),
        (Answer::Skip, 40_000, (0, 0, 1)),
        (Answer::Rename, 100_000, (1, 0, 0)),
    ] {
        let mut bench = download_onto_a_partial_file(RuleAction::Ask).await;
        let (name, source, target, timeout) = bench
            .wait("the question", |event| match event {
                Event::Ask {
                    name,
                    source,
                    target,
                    timeout_seconds,
                    ..
                } => Some((name.clone(), *source, *target, *timeout_seconds)),
                _ => None,
            })
            .await;
        assert_eq!(name, "file.bin");
        assert_eq!((source.size, target.size), (Some(100_000), Some(40_000)));
        assert_eq!(timeout, 0, "it waits for ever unless told otherwise");
        bench.send(Request::Answer(answer));
        assert_eq!(bench.finished().await, expected_tally, "{answer:?}");
        assert_eq!(
            bench.local_file("file.bin").len(),
            expected_length,
            "{answer:?}"
        );
        let resumed = bench.commands().contains(&"REST 40000");
        assert_eq!(resumed, answer == Answer::Resume, "{answer:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_nobody_answers_ends_in_overwriting_when_a_wait_is_set() {
    let mut settings = settings();
    settings.rules.no_match = RuleAction::Ask;
    settings.rules.ask_timeout_seconds = 1;
    let mut bench = Bench::with(
        settings,
        |local, remote| {
            std::fs::write(remote.join("file.bin"), pattern(20_000)).unwrap();
            std::fs::write(local.join("file.bin"), b"old").unwrap();
        },
        |_| {},
    )
    .await;
    let started = Instant::now();
    assert_eq!(
        bench.transfer(PaneId::Right, &["file.bin"]).await,
        (1, 0, 0)
    );
    assert!(started.elapsed() >= Duration::from_secs(1), "it did wait");
    assert_eq!(bench.local_file("file.bin"), pattern(20_000));
}

#[tokio::test(flavor = "multi_thread")]
async fn uploads_resume_with_rest_or_with_appe() {
    for appe in [false, true] {
        let mut settings = settings();
        settings.rules.no_match = RuleAction::Resume;
        settings.site.resume_uploads_with_appe = appe;
        let mut bench = Bench::with(
            settings,
            |local, remote| {
                std::fs::write(local.join("file.bin"), pattern(90_000)).unwrap();
                std::fs::write(remote.join("file.bin"), &pattern(90_000)[..30_000]).unwrap();
            },
            |_| {},
        )
        .await;
        assert_eq!(
            bench.transfer(PaneId::Left, &["file.bin"]).await,
            (1, 0, 0),
            "appe={appe}"
        );
        assert_eq!(
            bench.remote_file("file.bin"),
            pattern(90_000),
            "appe={appe}"
        );
        let commands = bench.commands();
        if appe {
            assert!(
                commands.iter().any(|command| command.starts_with("APPE ")),
                "{commands:?}"
            );
            assert!(!commands.contains(&"REST 30000"));
        } else {
            assert!(commands.contains(&"REST 30000"), "{commands:?}");
            assert!(commands.iter().any(|command| command.starts_with("STOR ")));
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn resuming_a_complete_or_larger_file_skips_it_and_rollback_resends_the_tail() {
    let mut settings = settings();
    settings.rules.no_match = RuleAction::Resume;
    settings.rules.rollback_kb = 4;
    let mut bench = Bench::with(
        settings,
        |local, remote| {
            for name in ["complete.bin", "larger.bin", "partial.bin"] {
                std::fs::write(remote.join(name), pattern(50_000)).unwrap();
            }
            std::fs::write(local.join("complete.bin"), pattern(50_000)).unwrap();
            std::fs::write(local.join("larger.bin"), pattern(60_000)).unwrap();
            // The last 4 KB of what is there are wrong, as after a crash.
            let mut partial = pattern(50_000)[..20_000].to_vec();
            partial[17_000..].fill(0xEE);
            std::fs::write(local.join("partial.bin"), partial).unwrap();
        },
        |_| {},
    )
    .await;
    assert_eq!(
        bench
            .transfer(
                PaneId::Right,
                &["complete.bin", "larger.bin", "partial.bin"]
            )
            .await,
        (1, 0, 2)
    );
    assert_eq!(bench.local_file("larger.bin").len(), 60_000, "left alone");
    assert_eq!(
        bench.local_file("partial.bin"),
        pattern(50_000),
        "the damaged tail was sent again"
    );
    assert!(
        bench.commands().contains(&"REST 15904"),
        "20000 less 4 KB: {:?}",
        bench.commands()
    );
}

// ---- What is left out ----------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn skip_list_empty_files_and_selective_transfer() {
    let mut settings = settings();
    settings.filters.skiplist = vec![
        SkipEntry {
            pattern: "*.nfo".to_owned(),
            compare: SkipCompare::FileName,
        },
        SkipEntry {
            pattern: "Sample".to_owned(),
            compare: SkipCompare::FolderName,
        },
    ];
    settings.filters.skip_empty_files = true;
    let mut bench = Bench::with(
        settings,
        |local, _| {
            let release = local.join("Release");
            std::fs::create_dir_all(release.join("Sample")).unwrap();
            std::fs::write(release.join("a.r00"), b"data").unwrap();
            std::fs::write(release.join("info.nfo"), b"text").unwrap();
            std::fs::write(release.join("empty.bin"), b"").unwrap();
            std::fs::write(release.join("Sample/s.mkv"), b"video").unwrap();
        },
        |_| {},
    )
    .await;
    assert_eq!(bench.transfer(PaneId::Left, &["Release"]).await, (1, 0, 3));
    assert_eq!(tree(bench.remote.path()), ["Release/", "Release/a.r00"]);
    let skipped: Vec<&String> = bench
        .log
        .iter()
        .map(|(_, text)| text)
        .filter(|text| text.contains(": skipped, "))
        .collect();
    assert_eq!(skipped.len(), 3, "each skip says why: {skipped:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_selective_transfer_rule_set_applies_to_what_is_found_in_folders() {
    let mut settings = settings();
    settings.filters.selective = vec![lightfxp_config::rules::SelectiveSet {
        name: "archives".to_owned(),
        files: lightfxp_config::rules::MaskList {
            masks: vec!["*.r??".to_owned()],
            action: SelectiveAction::Transfer,
        },
        folders: lightfxp_config::rules::MaskList::default(),
    }];
    let mut bench = Bench::with(
        settings,
        |local, _| {
            std::fs::create_dir(local.join("Release")).unwrap();
            for name in ["a.r00", "a.r01", "a.nfo", "a.sfv"] {
                std::fs::write(local.join("Release").join(name), b"x").unwrap();
            }
        },
        |_| {},
    )
    .await;
    let site = bench.site();
    let mut item = Item::new(Work::Transfer {
        folder: true,
        source: Location {
            place: Place::Local,
            path: Name(
                bench
                    .local
                    .path()
                    .join("Release")
                    .to_string_lossy()
                    .into_owned()
                    .into_bytes(),
            ),
        },
        target: Location {
            place: site,
            path: Name::from("/Release"),
        },
        size: None,
        synchronization: Synchronization::OneWay,
    });
    item.selective = "archives".to_owned();
    bench.send(Request::AddItems {
        items: vec![item],
        position: Position::Bottom,
    });
    bench.send(Request::Start);
    assert_eq!(bench.finished().await, (2, 0, 2));
    assert_eq!(
        tree(bench.remote.path()),
        ["Release/", "Release/a.r00", "Release/a.r01"]
    );
}

// ---- Names and modes -------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn case_conversion_and_transfer_mode() {
    let mut settings = settings();
    settings.site.case_conversion_upload = CaseConversion::Lower;
    let mut bench = Bench::with(
        settings,
        |local, _| {
            std::fs::create_dir(local.join("MiXed Folder")).unwrap();
            std::fs::write(local.join("MiXed Folder/ReadMe.TXT"), b"text\n").unwrap();
            std::fs::write(local.join("MiXed Folder/DATA.BIN"), pattern(1000)).unwrap();
        },
        |_| {},
    )
    .await;
    assert_eq!(
        bench.transfer(PaneId::Left, &["MiXed Folder"]).await,
        (2, 0, 0)
    );
    assert_eq!(
        tree(bench.remote.path()),
        [
            "mixed folder/",
            "mixed folder/data.bin",
            "mixed folder/readme.txt"
        ]
    );

    // Auto mode: text files by the ASCII list, the rest binary.
    let commands = bench.commands();
    let position = |wanted: &str| {
        commands
            .iter()
            .position(|command| *command == wanted)
            .unwrap_or_else(|| panic!("{wanted}: {commands:?}"))
    };
    let (binary, text) = (
        position("STOR /mixed folder/data.bin"),
        position("STOR /mixed folder/readme.txt"),
    );
    let type_before = |index: usize| {
        commands[..index]
            .iter()
            .rev()
            .find(|command| command.starts_with("TYPE"))
            .copied()
    };
    assert_eq!(type_before(binary), Some("TYPE I"));
    assert_eq!(type_before(text), Some("TYPE A"));

    // The session can force a mode.
    bench.send(Request::SetTransferMode(TransferMode::Binary));
    std::fs::write(bench.local.path().join("more.txt"), b"text\n").unwrap();
    bench.log.clear();
    assert_eq!(bench.transfer(PaneId::Left, &["more.txt"]).await, (1, 0, 0));
    let commands = bench.commands();
    let stored = commands
        .iter()
        .position(|command| *command == "STOR /more.txt")
        .unwrap();
    assert_eq!(
        commands[..stored]
            .iter()
            .rev()
            .find(|command| command.starts_with("TYPE"))
            .copied(),
        Some("TYPE I")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_keeps_the_date_of_the_file() {
    let old = std::time::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
    let mut bench = Bench::new(|_, remote| {
        std::fs::write(remote.join("old.bin"), b"data").unwrap();
        std::fs::File::options()
            .write(true)
            .open(remote.join("old.bin"))
            .unwrap()
            .set_modified(old)
            .unwrap();
    })
    .await;
    assert_eq!(bench.transfer(PaneId::Right, &["old.bin"]).await, (1, 0, 0));
    let kept = std::fs::metadata(bench.local.path().join("old.bin"))
        .unwrap()
        .modified()
        .unwrap();
    let difference = kept
        .duration_since(old)
        .unwrap_or_else(|error| error.duration());
    assert!(
        difference < Duration::from_secs(60),
        "the date differs by {difference:?}"
    );
}

/// Only Windows ends its own lines the way the wire does.
#[cfg(not(windows))]
#[tokio::test(flavor = "multi_thread")]
async fn text_crosses_the_wire_with_cr_lf_and_comes_home_unchanged() {
    let text = b"first line\nsecond line\n\nlast line, without an end".to_vec();
    let binary = pattern(3_000);
    let (text_copy, binary_copy) = (text.clone(), binary.clone());
    let mut bench = Bench::new(move |local, _| {
        std::fs::write(local.join("notes.txt"), &text_copy).unwrap();
        std::fs::write(local.join("data.bin"), &binary_copy).unwrap();
    })
    .await;
    assert_eq!(
        bench
            .transfer(PaneId::Left, &["notes.txt", "data.bin"])
            .await,
        (2, 0, 0)
    );
    // The test server stores what it is sent: the wire form of the text.
    assert_eq!(
        bench.remote_file("notes.txt"),
        b"first line\r\nsecond line\r\n\r\nlast line, without an end"
    );
    assert_eq!(
        bench.remote_file("data.bin"),
        binary,
        "binary files are never touched"
    );

    let back = tempfile::tempdir().unwrap();
    bench.send(Request::OpenLocal {
        pane: PaneId::Left,
        path: back.path().to_owned(),
    });
    assert_eq!(
        bench
            .transfer(PaneId::Right, &["notes.txt", "data.bin"])
            .await,
        (2, 0, 0)
    );
    assert_eq!(std::fs::read(back.path().join("notes.txt")).unwrap(), text);
    assert_eq!(std::fs::read(back.path().join("data.bin")).unwrap(), binary);

    // In binary mode the same text file goes as it is.
    bench.send(Request::SetTransferMode(TransferMode::Binary));
    std::fs::remove_file(bench.remote.path().join("notes.txt")).unwrap();
    bench.send(Request::OpenLocal {
        pane: PaneId::Left,
        path: bench.local.path().to_owned(),
    });
    assert_eq!(
        bench.transfer(PaneId::Left, &["notes.txt"]).await,
        (1, 0, 0)
    );
    assert_eq!(bench.remote_file("notes.txt"), text);
}

// ---- Failures ----------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_is_final_and_the_queue_goes_on() {
    let mut bench = Bench::new(|_, remote| {
        std::fs::write(remote.join("gone.bin"), b"here for now").unwrap();
        std::fs::write(remote.join("stays.bin"), b"data").unwrap();
    })
    .await;
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench
        .wait("the listing", |event| {
            matches!(
                event,
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                }
            )
            .then_some(())
        })
        .await;
    std::fs::remove_file(bench.remote.path().join("gone.bin")).unwrap();
    bench.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![b"gone.bin".to_vec(), b"stays.bin".to_vec()],
    });
    let mut failures = Vec::new();
    let tally = bench
        .wait("the end", |event| match event {
            Event::ItemState {
                state: ItemState::Failed(reason),
                ..
            } => {
                failures.push(reason.clone());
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
    assert_eq!(tally, (1, 1, 0));
    assert_eq!(failures.len(), 1, "a 550 is not tried again: {failures:?}");
    assert!(failures[0].contains("gone.bin"));
    assert_eq!(bench.local_file("stays.bin"), b"data");
    let retrievals = bench
        .commands()
        .iter()
        .filter(|command| **command == "RETR /gone.bin")
        .count();
    assert_eq!(retrievals, 1);
}

/// A download that arrives short every time: the listing promised more
/// than the file now holds.
async fn a_download_that_keeps_arriving_short(adjust: impl FnOnce(&mut Settings)) -> Bench {
    let mut settings = settings();
    settings.transfer.retry_downloads = 2;
    adjust(&mut settings);
    let mut bench = Bench::with(
        settings,
        |_, remote| {
            std::fs::write(remote.join("short.bin"), pattern(10_000)).unwrap();
            std::fs::write(remote.join("fine.bin"), b"fine").unwrap();
        },
        |_| {},
    )
    .await;
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench
        .wait("the listing", |event| {
            matches!(
                event,
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                }
            )
            .then_some(())
        })
        .await;
    std::fs::write(bench.remote.path().join("short.bin"), pattern(4_000)).unwrap();
    bench.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![b"short.bin".to_vec(), b"fine.bin".to_vec()],
    });
    bench
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transfer_that_may_succeed_is_tried_as_often_as_the_preferences_say() {
    let mut bench = a_download_that_keeps_arriving_short(|_| {}).await;
    let mut waiting_again = 0;
    let mut removed = false;
    let tally = bench
        .wait("the end", |event| match event {
            Event::ItemState {
                state: ItemState::Waiting,
                ..
            } => {
                waiting_again += 1;
                None
            }
            Event::QueueRemoved { .. } => {
                removed = true;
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
    assert_eq!(tally, (1, 1, 0));
    assert_eq!(waiting_again, 2, "two more tries after the first");
    let attempts = bench
        .commands()
        .iter()
        .filter(|command| **command == "RETR /short.bin")
        .count();
    assert_eq!(attempts, 3);
    assert!(
        !removed,
        "a failed item stays in the queue unless told otherwise"
    );
    // After an error the "on transfer error" action applies: by default, resume.
    assert!(
        bench.commands().contains(&"REST 4000"),
        "{:?}",
        bench.commands()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn retries_can_go_to_the_bottom_and_failures_can_leave_the_queue() {
    let mut bench = a_download_that_keeps_arriving_short(|settings| {
        settings.transfer.retry_at_bottom = true;
        settings.transfer.remove_failed_from_queue = true;
        settings.rules.on_error = ErrorAction::Overwrite;
    })
    .await;
    let mut reordered = 0;
    let mut removed = Vec::new();
    let mut order_of_work = Vec::new();
    let mut names = std::collections::HashMap::new();
    let tally = bench
        .wait("the end", |event| match event {
            Event::QueueAdded { items, .. } => {
                for item in items {
                    names.insert(item.id, item.name.clone());
                }
                None
            }
            Event::ItemState {
                id,
                state: ItemState::Active,
            } => {
                order_of_work.push(names[id].clone());
                None
            }
            Event::QueueOrder { .. } => {
                reordered += 1;
                None
            }
            Event::QueueRemoved { ids } => {
                removed.extend(ids.iter().map(|id| names[id].clone()));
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
    assert_eq!(tally, (1, 1, 0));
    assert_eq!(
        order_of_work,
        ["short.bin", "fine.bin", "short.bin", "short.bin"],
        "after failing, it waits behind everything else"
    );
    assert_eq!(reordered, 2);
    assert_eq!(
        removed,
        ["short.bin"],
        "FlashFXP \"Remove failed transfers from queue\""
    );
    assert!(
        !bench
            .commands()
            .iter()
            .any(|command| command.starts_with("REST")),
        "the error action said overwrite"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_transfers_get_one_more_run_before_the_queue_completes_if_asked() {
    let mut bench = a_download_that_keeps_arriving_short(|settings| {
        settings.transfer.retry_downloads = 0;
        settings.transfer.retry_failed_before_completing = true;
    })
    .await;
    assert_eq!(bench.finished().await, (1, 1, 0));
    let attempts = bench
        .commands()
        .iter()
        .filter(|command| **command == "RETR /short.bin")
        .count();
    assert_eq!(attempts, 2, "once, and once more at the end");
}

// ---- Stopping, aborting, limits -----------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_speed_limit_slows_a_download_and_can_be_lifted() {
    let mut settings = settings();
    // The server is on this machine: without this the limit would not apply.
    settings.transfer.no_speed_limit_on_local_network = false;
    let mut bench = Bench::with(
        settings,
        |_, remote| {
            std::fs::write(remote.join("one.bin"), pattern(150_000)).unwrap();
            std::fs::write(remote.join("two.bin"), pattern(150_000)).unwrap();
        },
        |_| {},
    )
    .await;
    bench.send(Request::SetSpeedLimits {
        download: Some(100),
        upload: None,
    });
    let started = Instant::now();
    assert_eq!(bench.transfer(PaneId::Right, &["one.bin"]).await, (1, 0, 0));
    let limited = started.elapsed();
    assert!(
        limited >= Duration::from_millis(1200),
        "150 KB at 100 KB/s took only {limited:?}"
    );
    assert_eq!(bench.local_file("one.bin"), pattern(150_000));

    bench.send(Request::SetSpeedLimits {
        download: None,
        upload: None,
    });
    let started = Instant::now();
    assert_eq!(bench.transfer(PaneId::Right, &["two.bin"]).await, (1, 0, 0));
    assert!(
        started.elapsed() < limited,
        "without the limit it is quicker"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn limits_do_not_apply_to_the_local_network_when_the_preferences_say_so() {
    let mut settings = settings();
    settings.transfer.no_speed_limit_on_local_network = true;
    settings.site.download_limit_kbps = 10;
    let mut bench = Bench::with(
        settings,
        |_, remote| std::fs::write(remote.join("file.bin"), pattern(200_000)).unwrap(),
        |_| {},
    )
    .await;
    let started = Instant::now();
    assert_eq!(
        bench.transfer(PaneId::Right, &["file.bin"]).await,
        (1, 0, 0)
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "200 KB at 10 KB/s would take 20 s"
    );
}

/// Three files of 120 KB at 60 KB/s: two seconds each.
async fn three_slow_downloads() -> Bench {
    let mut settings = settings();
    settings.transfer.no_speed_limit_on_local_network = false;
    settings.site.download_limit_kbps = 60;
    settings.rules.no_match = RuleAction::Resume;
    let mut bench = Bench::with(
        settings,
        |_, remote| {
            for name in ["1.bin", "2.bin", "3.bin"] {
                std::fs::write(remote.join(name), pattern(120_000)).unwrap();
            }
        },
        |_| {},
    )
    .await;
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![b"1.bin".to_vec(), b"2.bin".to_vec(), b"3.bin".to_vec()],
    });
    bench
        .wait("the first bytes", |event| {
            matches!(event, Event::Progress { bytes, .. } if *bytes > 0).then_some(())
        })
        .await;
    bench
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_after_the_current_transfer_then_going_on() {
    let mut bench = three_slow_downloads().await;
    bench.send(Request::StopAfterCurrent);
    let mut done = 0;
    bench
        .wait("the queue to stop", |event| match event {
            Event::ItemState {
                state: ItemState::Done,
                ..
            } => {
                done += 1;
                None
            }
            Event::QueueFinished { .. } => panic!("it was told to stop, not to finish"),
            Event::QueueRunning(false) => Some(()),
            _ => None,
        })
        .await;
    assert_eq!(
        done, 1,
        "the transfer in progress was seen through, and no other started"
    );
    assert_eq!(bench.local_file("1.bin"), pattern(120_000));
    assert!(!bench.local.path().join("2.bin").exists());

    bench.send(Request::Start);
    assert_eq!(bench.finished().await, (2, 0, 0));
    assert_eq!(bench.local_file("3.bin"), pattern(120_000));
}

#[tokio::test(flavor = "multi_thread")]
async fn aborting_keeps_what_arrived_and_the_next_run_resumes_it() {
    let mut bench = three_slow_downloads().await;
    bench.send(Request::Abort);
    bench
        .wait("the item to be waiting again", |event| {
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
    let partial = bench.local_file("1.bin").len();
    assert!(
        partial > 0 && partial < 120_000,
        "{partial} bytes arrived before the abort"
    );
    assert!(bench.log.iter().any(|(_, text)| text.contains("aborted")));

    // The panes can be used again, on the same connection.
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench
        .wait("a listing after the abort", |event| {
            matches!(
                event,
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                }
            )
            .then_some(())
        })
        .await;

    bench.log.clear();
    bench.send(Request::Start);
    // The progress of the file taken up again says where it started from,
    // which is what was there: the others start from nothing.
    let mut started_from = Vec::new();
    let ended = bench
        .wait("the end of the queue", |event| match event {
            Event::Progress { resumed_from, .. } => {
                if !started_from.contains(resumed_from) {
                    started_from.push(*resumed_from);
                }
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
    assert_eq!(ended, (3, 0, 0));
    assert!(
        started_from.contains(&(partial as u64)) && started_from.contains(&0),
        "{started_from:?}, with {partial} bytes there"
    );
    for name in ["1.bin", "2.bin", "3.bin"] {
        assert_eq!(bench.local_file(name), pattern(120_000), "{name}");
    }
    let resumed = bench
        .commands()
        .iter()
        .any(|command| command.starts_with("REST ") && *command != "REST 0");
    assert!(
        resumed,
        "the part that arrived was not fetched again: {:?}",
        bench.commands()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_can_be_edited_while_it_runs() {
    let mut bench = three_slow_downloads().await;
    // While a transfer runs the pane cannot browse: the connection is lent to it.
    std::fs::write(bench.remote.path().join("urgent.bin"), b"now").unwrap();
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    let refused = bench
        .wait("the refusal to browse while busy", |event| match event {
            Event::Failed { message, .. } => Some(message.clone()),
            _ => None,
        })
        .await;
    assert!(refused.contains("busy"), "{refused}");
    // But the queue can be added to: here a file the pane has not seen yet,
    // queued by its path.
    let site = bench.site();
    let target = Name(
        bench
            .local
            .path()
            .join("urgent.bin")
            .to_string_lossy()
            .into_owned()
            .into_bytes(),
    );
    bench.send(Request::AddItems {
        items: vec![Item::new(Work::Transfer {
            folder: false,
            source: Location {
                place: site,
                path: Name::from("/urgent.bin"),
            },
            target: Location {
                place: Place::Local,
                path: target,
            },
            size: Some(3),
            synchronization: Synchronization::OneWay,
        })],
        position: Position::Bottom,
    });
    let urgent = bench
        .wait("the new item", |event| match event {
            Event::QueueAdded { items, .. } => items
                .iter()
                .find(|item| item.name == "urgent.bin")
                .map(|item| item.id),
            _ => None,
        })
        .await;
    bench.send(Request::MoveItems {
        ids: vec![urgent],
        how: Move::Top,
    });
    let order = bench
        .wait("the new order", |event| match event {
            Event::QueueOrder { ids } => Some(ids.clone()),
            _ => None,
        })
        .await;
    assert_eq!(order.first(), Some(&urgent));
    let last = *order.last().unwrap();
    bench.send(Request::RemoveItems(vec![last]));
    bench
        .wait("the removal", |event| {
            matches!(event, Event::QueueRemoved { ids } if ids == &[last]).then_some(())
        })
        .await;

    assert_eq!(bench.finished().await, (3, 0, 0));
    assert_eq!(bench.local_file("urgent.bin"), b"now");
    assert!(
        !bench.local.path().join("3.bin").exists(),
        "the removed item was not transferred"
    );
}

// ---- Deletions, renames, commands --------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn deletions_renames_and_commands_are_queue_items_too() {
    let mut settings = settings();
    // FlashFXP "Interpret ; as raw command delimiter".
    settings.behaviour.semicolon_separates_raw_commands = true;
    let mut bench = Bench::with(
        settings,
        |local, remote| {
            std::fs::create_dir_all(remote.join("old/deeper")).unwrap();
            std::fs::write(remote.join("old/a.bin"), b"a").unwrap();
            std::fs::write(remote.join("old/deeper/b.bin"), b"b").unwrap();
            std::fs::write(remote.join("before.txt"), b"name me").unwrap();
            std::fs::write(remote.join("single.bin"), b"x").unwrap();
            std::fs::create_dir(local.join("trash")).unwrap();
            std::fs::write(local.join("trash/t.bin"), b"t").unwrap();
        },
        |_| {},
    )
    .await;
    let site = bench.site();
    let at = |place: &Place, path: &str| Location {
        place: place.clone(),
        path: Name::from(path),
    };
    let local_trash = Name(
        bench
            .local
            .path()
            .join("trash")
            .to_string_lossy()
            .into_owned()
            .into_bytes(),
    );
    bench.send(Request::AddItems {
        items: vec![
            Item::new(Work::Delete {
                at: at(&site, "/old"),
                folder: true,
                include_subfolders: true,
                mask: String::new(),
            }),
            Item::new(Work::Delete {
                at: at(&site, "/single.bin"),
                folder: false,
                include_subfolders: true,
                mask: String::new(),
            }),
            Item::new(Work::Delete {
                at: Location {
                    place: Place::Local,
                    path: local_trash,
                },
                folder: true,
                include_subfolders: true,
                mask: String::new(),
            }),
            Item::new(Work::Rename {
                place: site.clone(),
                from: Name::from("/before.txt"),
                to: Name::from("/after.txt"),
            }),
            Item::new(Work::Command {
                place: site.clone(),
                line: "NOOP; PWD".to_owned(),
            }),
            Item::new(Work::Command {
                place: site,
                line: "NOSUCHCOMMAND".to_owned(),
            }),
        ],
        position: Position::Bottom,
    });
    bench.send(Request::Start);
    let tally = bench.finished().await;
    let errors: Vec<&String> = bench
        .log
        .iter()
        .filter(|(kind, _)| *kind == LogKind::Error)
        .map(|(_, text)| text)
        .collect();
    assert_eq!(
        tally,
        (5, 1, 0),
        "the unknown command is refused; the rest is done: {errors:#?}"
    );
    assert_eq!(tree(bench.remote.path()), ["after.txt"]);
    assert_eq!(bench.remote_file("after.txt"), b"name me");
    assert!(!bench.local.path().join("trash").exists());
    let commands = bench.commands();
    // The line was split at the semicolon into two commands.
    let noop = commands
        .iter()
        .position(|command| *command == "NOOP")
        .unwrap();
    assert_eq!(commands.get(noop + 1), Some(&"PWD"), "{commands:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_is_a_transfer_followed_by_a_deletion_that_waits_for_it() {
    let mut bench = Bench::new(|_, remote| {
        std::fs::create_dir(remote.join("Release")).unwrap();
        std::fs::write(remote.join("Release/a.r00"), pattern(5_000)).unwrap();
        std::fs::write(remote.join("Release/a.r01"), pattern(6_000)).unwrap();
    })
    .await;
    let site = bench.site();
    let target = Name(
        bench
            .local
            .path()
            .join("Release")
            .to_string_lossy()
            .into_owned()
            .into_bytes(),
    );
    // The deletion is queued first, on purpose.
    bench.send(Request::AddItems {
        items: vec![
            Item::new(Work::Delete {
                at: Location {
                    place: site.clone(),
                    path: Name::from("/Release"),
                },
                folder: true,
                include_subfolders: true,
                mask: String::new(),
            }),
            Item::new(Work::Transfer {
                folder: true,
                source: Location {
                    place: site,
                    path: Name::from("/Release"),
                },
                target: Location {
                    place: Place::Local,
                    path: target,
                },
                size: None,
                synchronization: Synchronization::OneWay,
            }),
        ],
        position: Position::Bottom,
    });
    bench.send(Request::Start);
    assert_eq!(bench.finished().await, (3, 0, 0));
    assert_eq!(bench.local_file("Release/a.r00"), pattern(5_000));
    assert_eq!(bench.local_file("Release/a.r01"), pattern(6_000));
    assert!(
        tree(bench.remote.path()).is_empty(),
        "deleted only after everything had arrived"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn one_way_with_delete_removes_what_the_source_lacks() {
    let mut bench = Bench::new(|local, remote| {
        std::fs::create_dir_all(local.join("Site/keep")).unwrap();
        std::fs::write(local.join("Site/index.html"), b"new").unwrap();
        std::fs::write(local.join("Site/keep/a.css"), b"css").unwrap();
        std::fs::create_dir_all(remote.join("Site/stale-folder")).unwrap();
        std::fs::write(remote.join("Site/index.html"), b"old").unwrap();
        std::fs::write(remote.join("Site/stale.html"), b"gone soon").unwrap();
        std::fs::write(remote.join("Site/stale-folder/x"), b"x").unwrap();
    })
    .await;
    let site = bench.site();
    bench.send(Request::AddItems {
        items: vec![Item::new(Work::Transfer {
            folder: true,
            source: Location {
                place: Place::Local,
                path: Name(
                    bench
                        .local
                        .path()
                        .join("Site")
                        .to_string_lossy()
                        .into_owned()
                        .into_bytes(),
                ),
            },
            target: Location {
                place: site,
                path: Name::from("/Site"),
            },
            size: None,
            synchronization: Synchronization::OneWayWithDelete,
        })],
        position: Position::Bottom,
    });
    bench.send(Request::Start);
    let (_, failed, _) = bench.finished().await;
    assert_eq!(failed, 0);
    assert_eq!(
        tree(bench.remote.path()),
        ["Site/", "Site/index.html", "Site/keep/", "Site/keep/a.css"]
    );
    assert_eq!(bench.remote_file("Site/index.html"), b"new");
}

// ---- Saving, loading, surviving a crash ----------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn a_queue_file_is_loaded_and_run() {
    let mut bench = Bench::new(|_, remote| {
        std::fs::write(remote.join("a.bin"), b"aaa").unwrap();
        std::fs::write(remote.join("b.bin"), b"bbb").unwrap();
    })
    .await;
    let site = bench.site();
    let mut queue = Queue::new();
    let item = |name: &str| {
        Item::new(Work::Transfer {
            folder: false,
            source: Location {
                place: site.clone(),
                path: Name::from(format!("/{name}").as_str()),
            },
            target: Location {
                place: Place::Local,
                path: Name(
                    bench
                        .local
                        .path()
                        .join(name)
                        .to_string_lossy()
                        .into_owned()
                        .into_bytes(),
                ),
            },
            size: Some(3),
            synchronization: Synchronization::OneWay,
        })
    };
    queue.add(vec![item("a.bin"), item("b.bin")], Position::Bottom);
    bench.send(Request::LoadQueue {
        text: queue.to_toml(None).unwrap(),
    });
    let loaded = bench
        .wait("the loaded items", |event| match event {
            Event::QueueAdded { items, .. } => Some(
                items
                    .iter()
                    .map(|item| item.name.clone())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        })
        .await;
    assert_eq!(loaded, ["a.bin", "b.bin"]);
    bench.send(Request::Start);
    assert_eq!(bench.finished().await, (2, 0, 0));
    assert_eq!(bench.local_file("b.bin"), b"bbb");

    // Something that is not a queue file is refused and changes nothing.
    bench.send(Request::LoadQueue {
        text: "items = 3".to_owned(),
    });
    bench
        .wait("the refusal", |event| {
            matches!(event, Event::Failed { .. }).then_some(())
        })
        .await;
}

#[test]
fn a_queue_survives_the_death_of_the_process_and_goes_on_where_it_was() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let autosave = data.path().join("queue.toml");
    let names = ["1.bin", "2.bin", "3.bin", "4.bin", "5.bin"];
    for name in names {
        std::fs::write(remote.path().join(name), pattern(180_000)).unwrap();
    }
    let server = tokio::runtime::Runtime::new().unwrap();
    let address = server.block_on(start_server(remote.path().to_owned()));

    let mut settings = settings();
    settings.transfer.no_speed_limit_on_local_network = false;
    settings.site.download_limit_kbps = 90;
    settings.rules.no_match = RuleAction::Resume;

    let connect = |engine: &Engine, settings: &Settings| {
        engine
            .requests
            .send(Request::Configure {
                settings: Box::new(settings.clone()),
                autosave: Some(autosave.clone()),
            })
            .unwrap();
        engine
            .requests
            .send(Request::OpenLocal {
                pane: PaneId::Left,
                path: local.path().to_owned(),
            })
            .unwrap();
        engine
            .requests
            .send(Request::Connect {
                pane: PaneId::Right,
                spec: Box::new(spec_for(address, settings)),
            })
            .unwrap();
    };

    // The first run is killed in the middle of the third file.
    let first = tokio::runtime::Runtime::new().unwrap();
    first.block_on(async {
        let mut engine = service::start(Arc::new(|| {}));
        connect(&engine, &settings);
        let mut listed = false;
        let mut done = 0;
        loop {
            let event = tokio::time::timeout(Duration::from_secs(30), engine.events.recv())
                .await
                .unwrap()
                .unwrap();
            match event {
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                } if !listed => {
                    listed = true;
                    engine
                        .requests
                        .send(Request::Transfer {
                            from: PaneId::Right,
                            names: names.iter().map(|name| name.as_bytes().to_vec()).collect(),
                        })
                        .unwrap();
                }
                Event::ItemState {
                    state: ItemState::Done,
                    ..
                } => done += 1,
                Event::Progress { bytes, .. } if done == 2 && bytes > 20_000 => break,
                _ => {}
            }
        }
        // The queue is saved at most once a second: wait until what is on
        // disk is the state reached, rather than for a fixed time that a
        // busy machine may not keep to. The third file is slow enough to
        // still be on its way.
        for _ in 0..100 {
            let recorded = std::fs::read_to_string(&autosave)
                .ok()
                .and_then(|text| Queue::from_toml(&text).ok())
                .is_some_and(|queue| queue.items().len() == 3);
            if recorded {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    first.shutdown_background();

    // What the dead process left behind.
    let saved = std::fs::read_to_string(&autosave).expect("the queue was saved as it changed");
    let restored = Queue::from_toml(&saved).unwrap();
    let waiting: Vec<String> = restored
        .items()
        .iter()
        .map(|item| item.work.label())
        .collect();
    assert_eq!(
        waiting,
        ["3.bin", "4.bin", "5.bin"],
        "the two finished files are not in it; the interrupted one is"
    );
    assert_eq!(
        std::fs::read(local.path().join("2.bin")).unwrap(),
        pattern(180_000)
    );
    let partial = std::fs::metadata(local.path().join("3.bin")).unwrap().len();
    assert!(
        partial > 0 && partial < 180_000,
        "{partial} bytes of the third file had arrived"
    );

    // A new process loads the saved queue and finishes the job.
    let second = tokio::runtime::Runtime::new().unwrap();
    second.block_on(async {
        let mut engine = service::start(Arc::new(|| {}));
        // No limit this time: the point has been made.
        settings.site.download_limit_kbps = 0;
        connect(&engine, &settings);
        let mut listed = false;
        let mut commands = Vec::new();
        let tally = loop {
            let event = tokio::time::timeout(Duration::from_secs(30), engine.events.recv())
                .await
                .unwrap()
                .unwrap();
            match event {
                Event::Listing {
                    pane: PaneId::Right,
                    ..
                } if !listed => {
                    listed = true;
                    engine
                        .requests
                        .send(Request::LoadQueue {
                            text: saved.clone(),
                        })
                        .unwrap();
                    engine.requests.send(Request::Start).unwrap();
                }
                Event::Log {
                    kind: LogKind::Command,
                    text,
                    ..
                } => commands.push(text),
                Event::QueueFinished {
                    done,
                    failed,
                    skipped,
                    ..
                } => break (done, failed, skipped),
                _ => {}
            }
        };
        assert_eq!(tally, (3, 0, 0), "three items were left, three were done");
        assert!(
            commands
                .iter()
                .any(|command| command.starts_with("REST ") && command != "REST 0"),
            "the third file was continued, not started again: {commands:?}"
        );
        assert!(
            !commands
                .iter()
                .any(|command| command == "RETR /1.bin" || command == "RETR /2.bin"),
            "finished files are not fetched twice"
        );
    });
    for name in names {
        assert_eq!(
            std::fs::read(local.path().join(name)).unwrap(),
            pattern(180_000),
            "{name}"
        );
    }
    assert_eq!(
        tree(local.path()).len(),
        5,
        "nothing was duplicated or set aside"
    );
    let left = Queue::from_toml(&std::fs::read_to_string(&autosave).unwrap()).unwrap();
    assert!(left.is_empty(), "and the saved queue is now empty");
}

// ---- Connections -------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn idle_connections_are_kept_alive_when_the_site_asks_for_it() {
    let mut bench = Bench::with(
        settings(),
        |_, _| {},
        |spec| {
            spec.options.keep_alive = true;
            spec.options.keep_alive_interval_seconds = 1;
        },
    )
    .await;
    let started = Instant::now();
    let mut noops = 0;
    bench
        .wait("two keep-alives", |event| match event {
            Event::Log {
                kind: LogKind::Command,
                text,
                ..
            } if text == "NOOP" => {
                noops += 1;
                (noops == 2).then_some(())
            }
            _ => None,
        })
        .await;
    assert!(
        started.elapsed() >= Duration::from_secs(1),
        "not before the interval"
    );
    // And each one is told, for whoever wants to hear it.
    bench
        .wait("a keep-alive told", |event| {
            matches!(event, Event::KeptAlive { .. }).then_some(())
        })
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_option_an_idle_connection_is_left_alone() {
    let mut bench = Bench::new(|_, _| {}).await;
    let quiet = tokio::time::timeout(
        Duration::from_millis(2500),
        bench.wait("a command", |event| {
            matches!(
                event,
                Event::Log {
                    kind: LogKind::Command,
                    ..
                }
            )
            .then_some(())
        }),
    )
    .await;
    assert!(
        quiet.is_err(),
        "nothing is sent on an idle connection by default"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_ends_by_disconnecting_when_the_preferences_say_so() {
    let mut settings = settings();
    settings.transfer.on_complete = lightfxp_config::choices::OnComplete::Disconnect;
    let mut bench = Bench::with(
        settings,
        |_, remote| std::fs::write(remote.join("a.bin"), b"a").unwrap(),
        |_| {},
    )
    .await;
    bench.send(Request::Refresh {
        pane: PaneId::Right,
    });
    bench.send(Request::Transfer {
        from: PaneId::Right,
        names: vec![b"a.bin".to_vec()],
    });
    let action = bench
        .wait("the end", |event| match event {
            Event::QueueFinished { action, .. } => Some(*action),
            _ => None,
        })
        .await;
    assert_eq!(action, lightfxp_config::choices::OnComplete::Disconnect);
    bench
        .wait("the site to be closed", |event| {
            matches!(
                event,
                Event::PaneClosed {
                    pane: PaneId::Right
                }
            )
            .then_some(())
        })
        .await;
    assert!(bench.commands().contains(&"QUIT"));
}

/// FlashFXP "Check for free space before download": a file that would not
/// fit is not even asked for.
#[tokio::test(flavor = "multi_thread")]
async fn a_download_that_would_not_fit_is_not_started_when_free_space_is_checked() {
    use lightfxp_engine::queue::{Location, Name, Synchronization};

    for check in [true, false] {
        let mut settings = settings();
        settings.transfer.check_free_space = check;
        settings.transfer.retry_downloads = 0;
        let mut bench = Bench::with(
            settings,
            |_, remote| std::fs::write(remote.join("huge.bin"), b"small in truth").unwrap(),
            |_| {},
        )
        .await;
        let target = bench.local.path().join("huge.bin");
        // The listing this item was made from said the file was enormous.
        bench.send(Request::AddItems {
            items: vec![Item::new(Work::Transfer {
                folder: false,
                source: Location {
                    place: bench.site(),
                    path: Name::from("/huge.bin"),
                },
                target: Location {
                    place: Place::Local,
                    path: Name::from(target.to_string_lossy().as_ref()),
                },
                size: Some(1 << 60),
                synchronization: Synchronization::OneWay,
            })],
            position: Position::Bottom,
        });
        bench.send(Request::Start);
        let mut reasons = Vec::new();
        let tally = bench
            .wait("the end", |event| match event {
                Event::ItemState {
                    state: ItemState::Failed(reason),
                    ..
                } => {
                    reasons.push(reason.clone());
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
        assert_eq!(tally, (0, 1, 0), "check {check}: {reasons:?}");
        let asked = bench
            .commands()
            .iter()
            .any(|command| command.starts_with("RETR"));
        if check {
            assert!(
                reasons
                    .iter()
                    .any(|reason| reason.contains("not enough free space")),
                "{reasons:?}"
            );
            assert!(
                !asked,
                "the site was not asked for a file there is no room for"
            );
            assert!(!target.exists(), "and no empty file was left behind");
        } else {
            // Unchecked, the download is attempted; it then fails for
            // being far shorter than announced.
            assert!(asked);
            assert!(
                !reasons.iter().any(|reason| reason.contains("free space")),
                "{reasons:?}"
            );
        }
    }
}
