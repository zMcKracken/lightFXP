// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine driven the way the interface drives it: requests in, events
//! out, against an FTP server running inside the test process.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lightfxp_config::{Settings, Site, SiteEntry, SiteOptions};
use lightfxp_engine::service::{
    self, Engine, Event, ItemState, LogKind, PaneId, PaneSecurity, Request, TransferKind,
};
use lightfxp_engine::{ConnectionSpec, Credentials};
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

/// Waits for the first event the closure accepts, returning what it extracts.
async fn wait_for<T>(engine: &mut Engine, mut pick: impl FnMut(&Event) -> Option<T>) -> T {
    let deadline = Duration::from_secs(20);
    tokio::time::timeout(deadline, async {
        loop {
            let event = engine
                .events
                .recv()
                .await
                .expect("the engine is still running");
            if let Some(found) = pick(&event) {
                return found;
            }
        }
    })
    .await
    .expect("the expected event did not arrive in time")
}

fn names(entries: &[lightfxp_proto::Entry]) -> Vec<String> {
    let mut names: Vec<String> = entries
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
        .collect();
    names.sort();
    names
}

async fn listing(engine: &mut Engine, wanted: PaneId) -> Vec<String> {
    wait_for(engine, |event| match event {
        Event::Listing { pane, entries, .. } if *pane == wanted => Some(names(entries)),
        _ => None,
    })
    .await
}

/// Settings that give up at the first failure, so a test of a failure is quick.
fn settings() -> Settings {
    let mut settings = Settings::new();
    settings.site.retry_count = 0;
    settings
}

fn spec(address: SocketAddr) -> Box<ConnectionSpec> {
    let site = Site::parse(&format!(
        "ftp://tester:secret@127.0.0.1:{}/",
        address.port()
    ))
    .unwrap();
    Box::new(ConnectionSpec::from_address(&site, &settings(), &[]))
}

#[tokio::test(flavor = "multi_thread")]
async fn browse_upload_and_download_between_a_local_and_a_remote_pane() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("upload-me.bin"), vec![7u8; 200_000]).unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    std::fs::write(
        remote.path().join("incoming/fetch-me.bin"),
        vec![9u8; 123_456],
    )
    .unwrap();
    let address = start_server(remote.path().to_owned()).await;

    let wakes = Arc::new(AtomicUsize::new(0));
    let counter = wakes.clone();
    let mut engine = service::start(Arc::new(move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();

    // The left pane shows a local directory.
    send(
        &engine,
        Request::OpenLocal {
            pane: PaneId::Left,
            path: local.path().to_owned(),
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Left).await, ["upload-me.bin"]);

    // The right pane connects to the site.
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Right,
            spec: spec(address),
        },
    );
    let security = wait_for(&mut engine, |event| match event {
        Event::PaneOpened {
            pane: PaneId::Right,
            security,
            title,
        } => {
            assert_eq!(title, "127.0.0.1");
            Some(security.clone())
        }
        _ => None,
    })
    .await;
    assert_eq!(security, PaneSecurity::Clear);
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["incoming"]);

    // Enter a directory, then upload into it.
    send(
        &engine,
        Request::ChangeDirectory {
            pane: PaneId::Right,
            path: b"incoming".to_vec(),
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["fetch-me.bin"]);

    send(
        &engine,
        Request::Transfer {
            from: PaneId::Left,
            names: vec![b"upload-me.bin".to_vec()],
        },
    );
    let (id, kind, size) = wait_for(&mut engine, |event| match event {
        Event::QueueAdded { items, .. } => {
            items.first().map(|item| (item.id, item.kind, item.size))
        }
        _ => None,
    })
    .await;
    assert_eq!((kind, size), (TransferKind::Upload, Some(200_000)));
    let mut last_progress = 0;
    wait_for(&mut engine, |event| match event {
        Event::Progress {
            id: seen, bytes, ..
        } if *seen == id => {
            last_progress = *bytes;
            None
        }
        Event::ItemState {
            id: seen,
            state: ItemState::Done,
        } if *seen == id => Some(()),
        Event::ItemState {
            state: ItemState::Failed(reason),
            ..
        } => panic!("upload failed: {reason}"),
        _ => None,
    })
    .await;
    assert_eq!(
        last_progress, 200_000,
        "the final progress report carries the whole size"
    );
    // The destination pane is listed again after the transfer.
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["fetch-me.bin", "upload-me.bin"]
    );
    assert_eq!(
        std::fs::read(remote.path().join("incoming/upload-me.bin")).unwrap(),
        vec![7u8; 200_000]
    );

    // Download in the other direction.
    send(
        &engine,
        Request::Transfer {
            from: PaneId::Right,
            names: vec![b"fetch-me.bin".to_vec()],
        },
    );
    let kind = wait_for(&mut engine, |event| match event {
        Event::QueueAdded { items, .. } => items.first().map(|item| item.kind),
        _ => None,
    })
    .await;
    assert_eq!(kind, TransferKind::Download);
    wait_for(&mut engine, |event| match event {
        Event::ItemState {
            state: ItemState::Done,
            ..
        } => Some(()),
        Event::ItemState {
            state: ItemState::Failed(reason),
            ..
        } => panic!("download failed: {reason}"),
        _ => None,
    })
    .await;
    assert_eq!(
        listing(&mut engine, PaneId::Left).await,
        ["fetch-me.bin", "upload-me.bin"]
    );
    assert_eq!(
        std::fs::read(local.path().join("fetch-me.bin")).unwrap(),
        vec![9u8; 123_456]
    );

    // Both panes are listed again when the queue has been worked through.
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["fetch-me.bin", "upload-me.bin"]
    );

    // Back up to the parent directory.
    send(
        &engine,
        Request::ChangeDirectory {
            pane: PaneId::Right,
            path: b"..".to_vec(),
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["incoming"]);

    // Disconnect.
    send(
        &engine,
        Request::Disconnect {
            pane: PaneId::Right,
        },
    );
    wait_for(&mut engine, |event| {
        matches!(
            event,
            Event::PaneClosed {
                pane: PaneId::Right
            }
        )
        .then_some(())
    })
    .await;
    assert!(
        wakes.load(Ordering::Relaxed) > 10,
        "the interface is woken for every event"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_dialogue_is_logged_without_the_password() {
    let remote = tempfile::tempdir().unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Left,
            spec: spec(address),
        })
        .unwrap();

    let mut log = Vec::new();
    wait_for(&mut engine, |event| match event {
        Event::Log { pane, kind, text } => {
            assert_eq!(*pane, Some(PaneId::Left));
            log.push((*kind, text.clone()));
            None
        }
        Event::Listing { .. } => Some(()),
        _ => None,
    })
    .await;

    let commands: Vec<&str> = log
        .iter()
        .filter(|(kind, _)| *kind == LogKind::Command)
        .map(|(_, text)| text.as_str())
        .collect();
    assert!(commands.contains(&"USER tester"), "{commands:?}");
    assert!(commands.contains(&"PASS ****"), "{commands:?}");
    assert!(
        log.iter().all(|(_, text)| !text.contains("secret")),
        "the password leaked into the log"
    );
    assert!(
        log.iter()
            .any(|(kind, text)| *kind == LogKind::Reply && text.starts_with("230")),
        "{log:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_are_reported_and_the_engine_keeps_working() {
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("a folder")).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let local = tempfile::tempdir().unwrap();
    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();

    // Nothing listens on this port.
    let nowhere = Site::parse("ftp://127.0.0.1:1/").unwrap();
    let nowhere = Box::new(ConnectionSpec::from_address(&nowhere, &settings(), &[]));
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Left,
            spec: nowhere,
        },
    );
    wait_for(&mut engine, |event| {
        matches!(
            event,
            Event::Failed {
                pane: Some(PaneId::Left),
                ..
            }
        )
        .then_some(())
    })
    .await;

    send(
        &engine,
        Request::OpenLocal {
            pane: PaneId::Left,
            path: local.path().to_owned(),
        },
    );
    listing(&mut engine, PaneId::Left).await;
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Right,
            spec: spec(address),
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["a folder"]);

    // A directory that does not exist.
    send(
        &engine,
        Request::ChangeDirectory {
            pane: PaneId::Right,
            path: b"nowhere".to_vec(),
        },
    );
    wait_for(&mut engine, |event| {
        matches!(
            event,
            Event::Failed {
                pane: Some(PaneId::Right),
                ..
            }
        )
        .then_some(())
    })
    .await;

    // A folder, even an empty one, is transferred as a folder.
    send(
        &engine,
        Request::Transfer {
            from: PaneId::Right,
            names: vec![b"a folder".to_vec()],
        },
    );
    wait_for(&mut engine, |event| {
        matches!(event, Event::QueueFinished { failed: 0, .. }).then_some(())
    })
    .await;
    assert!(local.path().join("a folder").is_dir());

    // Raw commands need a site.
    send(
        &engine,
        Request::Raw {
            pane: PaneId::Left,
            line: "NOOP".to_owned(),
        },
    );
    wait_for(&mut engine, |event| {
        matches!(
            event,
            Event::Failed {
                pane: Some(PaneId::Left),
                ..
            }
        )
        .then_some(())
    })
    .await;

    // And the engine still answers.
    send(
        &engine,
        Request::Refresh {
            pane: PaneId::Right,
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["a folder"]);
}

/// Collects log lines until the pane lists a directory or fails.
async fn log_until_settled(engine: &mut Engine) -> (Vec<(LogKind, String)>, Option<Vec<String>>) {
    let mut log = Vec::new();
    let listed = wait_for(engine, |event| match event {
        Event::Log { kind, text, .. } => {
            log.push((*kind, text.clone()));
            None
        }
        Event::Listing { entries, .. } => Some(Some(names(entries))),
        Event::Failed { .. } => Some(None),
        _ => None,
    })
    .await;
    (log, listed)
}

/// A stored site whose first address is dead, as a bouncer may be.
fn stored_site(address: SocketAddr) -> ConnectionSpec {
    let entry = SiteEntry {
        connection: lightfxp_config::choices::ConnectionType::Ftp,
        addresses: vec![
            "127.0.0.1:1".to_owned(),
            format!("127.0.0.1:{}", address.port()),
        ],
        user: "tester".to_owned(),
        remote_path: "/incoming".to_owned(),
        login_commands: vec!["NOOP".to_owned(), "  ".to_owned(), "STAT".to_owned()],
        ..SiteEntry::named("My site")
    };
    let credentials = Credentials {
        user: None,
        password: Some("secret".to_owned()),
        ..Credentials::default()
    };
    ConnectionSpec::from_site(
        &entry,
        SiteOptions::default(),
        &settings(),
        credentials,
        &[],
    )
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stored_site_tries_its_addresses_in_turn_and_enters_its_directory() {
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    std::fs::write(remote.path().join("incoming/inside.txt"), b"x").unwrap();
    let address = start_server(remote.path().to_owned()).await;

    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Right,
            spec: Box::new(stored_site(address)),
        })
        .unwrap();
    let title = wait_for(&mut engine, |event| match event {
        Event::PaneOpened { title, .. } => Some(title.clone()),
        _ => None,
    })
    .await;
    assert_eq!(
        title, "My site",
        "the pane is named after the site, not the address"
    );
    let (log, listed) = log_until_settled(&mut engine).await;
    assert_eq!(listed, Some(vec!["inside.txt".to_owned()]), "{log:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_order_of_the_dialogue_of_a_stored_site() {
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Left,
            spec: Box::new(stored_site(address)),
        })
        .unwrap();
    let (log, listed) = log_until_settled(&mut engine).await;
    assert!(listed.is_some(), "{log:?}");

    let position = |wanted: &str| {
        log.iter()
            .position(|(_, text)| text.starts_with(wanted))
            .unwrap_or_else(|| panic!("`{wanted}` is not in the log: {log:#?}"))
    };
    let dead = position("Connecting to 127.0.0.1:1");
    let alive = position(&format!("Connecting to 127.0.0.1:{}", address.port()));
    let (user, noop, stat, cwd) = (
        position("USER tester"),
        position("NOOP"),
        position("STAT"),
        position("CWD /incoming"),
    );
    assert!(dead < alive, "addresses are tried in the order given");
    assert!(
        alive < user && user < noop,
        "login commands come after the login"
    );
    assert!(noop < stat, "login commands keep their order");
    assert!(
        stat < cwd,
        "the remote path is entered after the login commands"
    );
    assert!(
        log[dead..alive]
            .iter()
            .any(|(kind, _)| *kind == LogKind::Error),
        "the failure of the first address is shown"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_site_is_tried_as_many_times_as_it_allows() {
    let site = Site::parse("ftp://127.0.0.1:1/").unwrap();
    for retries in [0u32, 1, 3] {
        let mut spec = ConnectionSpec::from_address(&site, &settings(), &[]);
        spec.retries = retries;
        spec.retry_delay = Duration::from_millis(30);
        let mut engine = service::start(Arc::new(|| {}));
        let started = std::time::Instant::now();
        engine
            .requests
            .send(Request::Connect {
                pane: PaneId::Left,
                spec: Box::new(spec),
            })
            .unwrap();
        let (log, listed) = log_until_settled(&mut engine).await;
        assert_eq!(listed, None);
        let count = |prefix: &str| {
            u32::try_from(
                log.iter()
                    .filter(|(_, text)| text.starts_with(prefix))
                    .count(),
            )
            .unwrap()
        };
        assert_eq!(count("Connecting to"), retries + 1, "{log:?}");
        assert_eq!(count("Trying again"), retries);
        assert!(
            started.elapsed() >= Duration::from_millis(30) * retries,
            "the pause between attempts is respected"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_site_without_addresses_fails_at_once() {
    let site = Site::parse("ftp://127.0.0.1:1/").unwrap();
    let mut spec = ConnectionSpec::from_address(&site, &settings(), &[]);
    spec.endpoints.clear();
    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Left,
            spec: Box::new(spec),
        })
        .unwrap();
    let (_, listed) = log_until_settled(&mut engine).await;
    assert_eq!(listed, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnecting_stops_the_attempts_and_other_requests_wait_their_turn() {
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("here.txt"), b"x").unwrap();
    let site = Site::parse("ftp://127.0.0.1:1/").unwrap();
    let mut spec = ConnectionSpec::from_address(&site, &settings(), &[]);
    spec.retries = 50;
    spec.retry_delay = Duration::from_secs(30);

    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    let started = std::time::Instant::now();
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Left,
            spec: Box::new(spec),
        },
    );
    // The first attempt fails and the long pause begins.
    wait_for(&mut engine, |event| match event {
        Event::Log { text, .. } if text.starts_with("Trying again") => Some(()),
        _ => None,
    })
    .await;

    // Something for the other pane does not interrupt, and is not lost.
    send(
        &engine,
        Request::OpenLocal {
            pane: PaneId::Right,
            path: local.path().to_owned(),
        },
    );
    send(&engine, Request::Disconnect { pane: PaneId::Left });

    let mut stopped = false;
    let listed = wait_for(&mut engine, |event| match event {
        Event::Log { text, .. } if text == "Stopped trying to connect" => {
            stopped = true;
            None
        }
        Event::Listing {
            pane: PaneId::Right,
            entries,
            ..
        } => Some(names(entries)),
        _ => None,
    })
    .await;
    assert!(stopped, "the attempts ended before the other request ran");
    assert_eq!(listed, ["here.txt"]);
    wait_for(&mut engine, |event| {
        matches!(event, Event::PaneClosed { pane: PaneId::Left }).then_some(())
    })
    .await;
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "nobody waited for the 30 s pause"
    );
}

async fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Asks an ident service who owns a connection; `None` if nothing listens.
async fn ask_ident(port: u16) -> Option<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .ok()?;
    stream.write_all(b"40000, 21\r\n").await.ok()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply).await.ok()?;
    Some(reply)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ident_service_follows_the_preferences() {
    let port = free_port().await;
    let mut engine = service::start(Arc::new(|| {}));
    let configure = |engine: &Engine, enabled: bool, only_while_connecting: bool| {
        let mut settings = settings();
        settings.ident.enabled = enabled;
        settings.ident.only_while_connecting = only_while_connecting;
        settings.ident.port = port;
        settings.ident.user = "global-user".to_owned();
        settings.ident.system = "UNIX".to_owned();
        engine
            .requests
            .send(Request::Configure {
                settings: Box::new(settings),
                autosave: None,
            })
            .unwrap();
    };
    let note = |wanted: &'static str| {
        move |event: &Event| match event {
            Event::Log { text, .. } if text.contains(wanted) => Some(()),
            _ => None,
        }
    };

    // Always on.
    configure(&engine, true, false);
    wait_for(&mut engine, note("Ident service listening")).await;
    assert_eq!(
        ask_ident(port).await.as_deref(),
        Some("40000, 21 : USERID : UNIX : global-user\r\n")
    );

    // Off.
    configure(&engine, false, false);
    engine
        .requests
        .send(Request::Refresh { pane: PaneId::Left })
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ask_ident(port).await, None);

    // Only while connecting: not before.
    configure(&engine, true, true);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ask_ident(port).await, None, "nothing is being connected to");

    // During: a dead site that is tried again after a long pause.
    let site = Site::parse("ftp://127.0.0.1:1/").unwrap();
    let mut spec = ConnectionSpec::from_address(&site, &settings(), &[]);
    spec.retries = 5;
    spec.retry_delay = Duration::from_secs(30);
    spec.options.ident_user = "site-user".to_owned();
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Left,
            spec: Box::new(spec),
        })
        .unwrap();
    wait_for(&mut engine, note("Trying again")).await;
    assert_eq!(
        ask_ident(port).await.as_deref(),
        Some("40000, 21 : USERID : UNIX : site-user\r\n"),
        "the site's own ident user is the one given"
    );

    // And not after.
    engine
        .requests
        .send(Request::Disconnect { pane: PaneId::Left })
        .unwrap();
    wait_for(&mut engine, note("Stopped trying")).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(ask_ident(port).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ident_port_that_cannot_be_used_is_reported_and_nothing_else_suffers() {
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("there.txt"), b"x").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    // A port that is taken.
    let taken = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let mut settings = settings();
    settings.ident.enabled = true;
    settings.ident.port = taken.local_addr().unwrap().port();

    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Configure {
            settings: Box::new(settings),
            autosave: None,
        })
        .unwrap();
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Right,
            spec: spec(address),
        })
        .unwrap();
    let mut complained = false;
    let listed = wait_for(&mut engine, |event| match event {
        Event::Log { kind, text, .. } if text.contains("ident service cannot listen") => {
            assert_eq!(*kind, LogKind::Error);
            complained = true;
            None
        }
        Event::Listing { entries, .. } => Some(names(entries)),
        _ => None,
    })
    .await;
    assert!(complained);
    assert_eq!(
        listed,
        ["there.txt"],
        "the connection went ahead all the same"
    );
}

/// What a pane is asked to do about its files, on a site and on this
/// computer: make a folder, rename, move, delete.
#[tokio::test(flavor = "multi_thread")]
async fn folders_are_made_and_entries_renamed_moved_and_deleted_at_once() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    for root in [local.path(), remote.path()] {
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        std::fs::write(root.join("b.txt"), b"b").unwrap();
        std::fs::create_dir_all(root.join("full/inner")).unwrap();
        std::fs::write(root.join("full/inner/deep.bin"), b"deep").unwrap();
        std::fs::write(root.join("full/top.bin"), b"top").unwrap();
    }
    let address = start_server(remote.path().to_owned()).await;
    let mut settings = settings();
    settings.behaviour.enter_folder_after_create = false;
    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    send(
        &engine,
        Request::Configure {
            settings: Box::new(settings.clone()),
            autosave: None,
        },
    );
    send(
        &engine,
        Request::OpenLocal {
            pane: PaneId::Left,
            path: local.path().to_owned(),
        },
    );
    listing(&mut engine, PaneId::Left).await;
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Right,
            spec: spec(address),
        },
    );
    listing(&mut engine, PaneId::Right).await;

    for (pane, root) in [(PaneId::Left, local.path()), (PaneId::Right, remote.path())] {
        // A new folder: the pane shows it at once.
        send(
            &engine,
            Request::MakeFolder {
                pane,
                name: b"new".to_vec(),
            },
        );
        assert_eq!(
            listing(&mut engine, pane).await,
            ["a.txt", "b.txt", "full", "new"],
            "{pane:?}"
        );
        assert!(root.join("new").is_dir());

        // A name that is taken is said, and nothing changes.
        send(
            &engine,
            Request::MakeFolder {
                pane,
                name: b"new".to_vec(),
            },
        );
        wait_for(&mut engine, |event| match event {
            Event::Failed { pane: failed, .. } if *failed == Some(pane) => Some(()),
            _ => None,
        })
        .await;
        listing(&mut engine, pane).await;

        // A new name; then a new place.
        send(
            &engine,
            Request::Rename {
                pane,
                from: b"a.txt".to_vec(),
                to: b"renamed.txt".to_vec(),
            },
        );
        assert_eq!(
            listing(&mut engine, pane).await,
            ["b.txt", "full", "new", "renamed.txt"],
            "{pane:?}"
        );
        send(
            &engine,
            Request::Rename {
                pane,
                from: b"renamed.txt".to_vec(),
                to: b"new/moved.txt".to_vec(),
            },
        );
        assert_eq!(
            listing(&mut engine, pane).await,
            ["b.txt", "full", "new"],
            "{pane:?}"
        );
        assert_eq!(std::fs::read(root.join("new/moved.txt")).unwrap(), b"a");

        // A file and a folder with everything in it, in one go.
        send(
            &engine,
            Request::Delete {
                pane,
                names: vec![b"b.txt".to_vec(), b"full".to_vec()],
            },
        );
        assert_eq!(listing(&mut engine, pane).await, ["new"], "{pane:?}");
        assert!(!root.join("full").exists() && !root.join("b.txt").exists());

        // Something that is not there.
        send(
            &engine,
            Request::Delete {
                pane,
                names: vec![b"never-was".to_vec()],
            },
        );
        wait_for(&mut engine, |event| match event {
            Event::Failed { pane: failed, .. } if *failed == Some(pane) => Some(()),
            _ => None,
        })
        .await;
        assert_eq!(listing(&mut engine, pane).await, ["new"], "{pane:?}");
    }

    // FlashFXP "Enter folder after create".
    settings.behaviour.enter_folder_after_create = true;
    send(
        &engine,
        Request::Configure {
            settings: Box::new(settings),
            autosave: None,
        },
    );
    for pane in [PaneId::Left, PaneId::Right] {
        send(
            &engine,
            Request::MakeFolder {
                pane,
                name: b"entered".to_vec(),
            },
        );
        let path = wait_for(&mut engine, |event| match event {
            Event::Listing {
                pane: listed,
                path,
                entries,
            } if *listed == pane => {
                assert!(entries.is_empty(), "a new folder is empty");
                Some(String::from_utf8_lossy(path).into_owned())
            }
            Event::Failed { message, .. } => panic!("{message}"),
            _ => None,
        })
        .await;
        assert!(path.ends_with("/entered"), "{pane:?}: {path}");
    }
}

/// An engine with a local pane on `local` and a site pane on the test
/// server, both listed once.
async fn two_panes(
    settings: &Settings,
    local: &std::path::Path,
    spec: Box<ConnectionSpec>,
) -> Engine {
    let mut engine = service::start(Arc::new(|| {}));
    engine
        .requests
        .send(Request::Configure {
            settings: Box::new(settings.clone()),
            autosave: None,
        })
        .unwrap();
    engine
        .requests
        .send(Request::OpenLocal {
            pane: PaneId::Left,
            path: local.to_owned(),
        })
        .unwrap();
    listing(&mut engine, PaneId::Left).await;
    engine
        .requests
        .send(Request::Connect {
            pane: PaneId::Right,
            spec,
        })
        .unwrap();
    listing(&mut engine, PaneId::Right).await;
    engine
}

fn go(engine: &Engine, pane: PaneId, path: &str) {
    engine
        .requests
        .send(Request::ChangeDirectory {
            pane,
            path: path.as_bytes().to_vec(),
        })
        .unwrap();
}

/// Transfers one file of the left pane to the right one and waits for the
/// queue to end. Returns the listings of the right pane that arrived
/// meanwhile, unasked for.
async fn upload(engine: &mut Engine, name: &str) -> Vec<Vec<String>> {
    engine
        .requests
        .send(Request::Transfer {
            from: PaneId::Left,
            names: vec![name.as_bytes().to_vec()],
        })
        .unwrap();
    let mut shown = Vec::new();
    wait_for(engine, |event| match event {
        Event::Listing {
            pane: PaneId::Right,
            entries,
            ..
        } => {
            shown.push(names(entries));
            None
        }
        Event::QueueFinished { .. } => Some(()),
        _ => None,
    })
    .await;
    shown
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_gone_back_to_is_shown_as_it_was_unless_told_otherwise_or_changed_by_us() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("a")).unwrap();
    std::fs::create_dir(remote.path().join("b")).unwrap();
    std::fs::write(remote.path().join("a/x.bin"), b"x").unwrap();
    std::fs::write(local.path().join("up.bin"), b"up").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let settings = settings();

    // FlashFXP "Cache directories", on unless the site says otherwise.
    let mut engine = two_panes(&settings, local.path(), spec(address)).await;
    // Someone else adds a file at the top while we look elsewhere.
    std::fs::write(remote.path().join("theirs.txt"), b"theirs").unwrap();
    go(&engine, PaneId::Right, "a");
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["x.bin"]);
    go(&engine, PaneId::Right, "..");
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["a", "b"],
        "gone back to: shown as it was"
    );
    // Asking for a fresh listing always asks the site.
    engine
        .requests
        .send(Request::Refresh {
            pane: PaneId::Right,
        })
        .unwrap();
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["a", "b", "theirs.txt"]
    );

    // What we change ourselves is never shown as it was. A file moved
    // from one folder to another: both are listed afresh.
    go(&engine, PaneId::Right, "b");
    assert!(listing(&mut engine, PaneId::Right).await.is_empty());
    go(&engine, PaneId::Right, "/a");
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["x.bin"]);
    engine
        .requests
        .send(Request::Rename {
            pane: PaneId::Right,
            from: b"x.bin".to_vec(),
            to: b"/b/x.bin".to_vec(),
        })
        .unwrap();
    assert!(listing(&mut engine, PaneId::Right).await.is_empty());
    go(&engine, PaneId::Right, "/b");
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["x.bin"]);

    // A file uploaded into the folder a pane shows: the pane is listed
    // again when the queue ends, not before.
    go(&engine, PaneId::Right, "/a");
    assert!(listing(&mut engine, PaneId::Right).await.is_empty());
    let unasked = upload(&mut engine, "up.bin").await;
    assert!(unasked.is_empty(), "{unasked:?}");
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["up.bin"]);

    // FlashFXP "Folder Cache: Refresh on file transfer": the pane that
    // shows the folder lists it again as soon as the file is there.
    let mut eager = spec(address);
    eager.options.cache_refresh_on_transfer = true;
    let mut engine = two_panes(&settings, local.path(), eager).await;
    go(&engine, PaneId::Right, "b");
    assert_eq!(listing(&mut engine, PaneId::Right).await, ["x.bin"]);
    let unasked = upload(&mut engine, "up.bin").await;
    assert_eq!(unasked, [["up.bin", "x.bin"]]);

    // With the cache off every visit asks the site.
    let mut uncached = spec(address);
    uncached.options.cache_directories = false;
    let mut engine = two_panes(&settings, local.path(), uncached).await;
    std::fs::write(remote.path().join("later.txt"), b"later").unwrap();
    go(&engine, PaneId::Right, "a");
    listing(&mut engine, PaneId::Right).await;
    go(&engine, PaneId::Right, "..");
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["a", "b", "later.txt", "theirs.txt"]
    );
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_left_empty_by_uploads_given_up_on_is_removed_if_the_preferences_say_so() {
    use std::os::unix::fs::PermissionsExt as _;

    for remove in [false, true] {
        let local = tempfile::tempdir().unwrap();
        let remote = tempfile::tempdir().unwrap();
        std::fs::write(local.path().join("one.bin"), b"one").unwrap();
        std::fs::write(local.path().join("two.bin"), b"two").unwrap();
        // A folder nothing can be written into: every upload is refused.
        let sealed = remote.path().join("sealed");
        std::fs::create_dir(&sealed).unwrap();
        std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o555)).unwrap();
        let address = start_server(remote.path().to_owned()).await;
        let mut settings = settings();
        settings.transfer.remove_empty_folder_on_failure = remove;
        settings.transfer.retry_uploads = 0;

        let mut engine = two_panes(&settings, local.path(), spec(address)).await;
        go(&engine, PaneId::Right, "sealed");
        listing(&mut engine, PaneId::Right).await;
        engine
            .requests
            .send(Request::Transfer {
                from: PaneId::Left,
                names: vec![b"one.bin".to_vec(), b"two.bin".to_vec()],
            })
            .unwrap();
        let mut removals = 0;
        let mut still_there_after_the_first = None;
        let mut failures = 0;
        wait_for(&mut engine, |event| match event {
            Event::ItemState {
                state: ItemState::Failed(_),
                ..
            } => {
                failures += 1;
                if failures == 1 {
                    // The second file is still to be tried: not yet.
                    still_there_after_the_first = Some(sealed.exists());
                }
                None
            }
            Event::Log { text, .. } if text.contains("nothing was uploaded into it") => {
                removals += 1;
                None
            }
            Event::QueueFinished { failed, .. } => {
                assert_eq!(*failed, 2);
                Some(())
            }
            _ => None,
        })
        .await;
        assert_eq!(still_there_after_the_first, Some(true));
        // The removal follows the last failure: give it a moment.
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(sealed.exists(), !remove, "remove = {remove}");
        if sealed.exists() {
            std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let _ = removals;
    }
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn the_program_of_the_preferences_is_started_after_each_file_with_the_file_as_argument() {
    use std::os::unix::fs::PermissionsExt as _;

    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("my file.bin"), b"content").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    // A program that writes down what it was started with.
    let seen = tools.path().join("seen.txt");
    let program = tools.path().join("note.sh");
    std::fs::write(
        &program,
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", seen.display()),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let mut settings = settings();
    settings.transfer.run_after_transfer = program.display().to_string();
    settings.transfer.run_after_transfer_arguments = "--file %f \"two words\"".to_owned();
    let mut engine = two_panes(&settings, local.path(), spec(address)).await;
    upload(&mut engine, "my file.bin").await;
    let told = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            match std::fs::read_to_string(&seen) {
                Ok(text) if text.lines().count() == 3 => return text,
                _ => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
    })
    .await
    .expect("the program ran");
    // The file as it is on this computer, in one argument despite the space.
    let file = local.path().join("my file.bin").display().to_string();
    assert_eq!(
        told.lines().collect::<Vec<_>>(),
        ["--file", file.as_str(), "two words"]
    );

    // A program that is not there is said, and the transfer is still done.
    std::fs::remove_file(remote.path().join("my file.bin")).unwrap();
    settings.transfer.run_after_transfer = tools.path().join("missing").display().to_string();
    let mut engine = two_panes(&settings, local.path(), spec(address)).await;
    engine
        .requests
        .send(Request::Transfer {
            from: PaneId::Left,
            names: vec![b"my file.bin".to_vec()],
        })
        .unwrap();
    let mut said = false;
    wait_for(&mut engine, |event| match event {
        Event::Log { text, .. } if text.contains("could not be started") => {
            said = true;
            None
        }
        Event::QueueFinished { done, failed, .. } => {
            assert_eq!((*done, *failed), (1, 0));
            Some(())
        }
        _ => None,
    })
    .await;
    assert!(said);
    assert!(remote.path().join("my file.bin").exists());
}

/// Runs a search in the right pane and returns what it found, as
/// `folder/name`, sorted, with the counts of the end.
async fn search(
    engine: &mut Engine,
    criteria: lightfxp_engine::search::Criteria,
) -> (Vec<String>, usize, usize, bool) {
    engine
        .requests
        .send(Request::Search {
            pane: PaneId::Right,
            criteria: Box::new(criteria),
        })
        .unwrap();
    let mut found = Vec::new();
    let (folders, counted, unreadable, stopped) = wait_for(engine, |event| match event {
        Event::SearchFound { hits, .. } => {
            found.extend(hits.iter().map(|hit| {
                format!(
                    "{}/{}",
                    String::from_utf8_lossy(&hit.folder).trim_end_matches('/'),
                    String::from_utf8_lossy(&hit.entry.name)
                )
            }));
            None
        }
        Event::SearchEnded {
            folders,
            found,
            unreadable,
            stopped,
            ..
        } => Some((*folders, *found, *unreadable, *stopped)),
        _ => None,
    })
    .await;
    assert_eq!(counted, found.len(), "the count is of what was reported");
    found.sort();
    (found, folders, unreadable, stopped)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_site_is_searched_folder_by_folder_and_what_is_found_can_be_fetched() {
    use lightfxp_engine::search::{Criteria, Hit, Wanted};

    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(remote.path().join("a/deep/deeper")).unwrap();
    std::fs::create_dir(remote.path().join("b")).unwrap();
    std::fs::write(remote.path().join("top.nfo"), vec![0u8; 10]).unwrap();
    std::fs::write(remote.path().join("a/one.rar"), vec![1u8; 2000]).unwrap();
    std::fs::write(remote.path().join("a/deep/two.rar"), vec![2u8; 500]).unwrap();
    std::fs::write(remote.path().join("a/deep/deeper/three.nfo"), vec![3u8; 30]).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let named = |name: &str| Criteria {
        name: name.to_owned(),
        look_in: b"/".to_vec(),
        ..Criteria::default()
    };

    // Everywhere below the starting folder, every folder looked in once.
    let (found, folders, unreadable, stopped) = search(&mut engine, named("*.rar")).await;
    assert_eq!(found, ["/a/deep/two.rar", "/a/one.rar"]);
    assert_eq!((folders, unreadable, stopped), (5, 0, false));
    // A plain word is looked for anywhere in the name; folders count too.
    let (found, ..) = search(&mut engine, named("dee")).await;
    assert_eq!(found, ["/a/deep", "/a/deep/deeper"]);
    // Only so deep.
    let shallow = Criteria {
        depth: 2,
        ..named("*.rar;*.nfo")
    };
    let (found, folders, ..) = search(&mut engine, shallow).await;
    assert_eq!(found, ["/a/one.rar", "/top.nfo"]);
    assert_eq!(folders, 3, "the top, and the two folders in it");
    // Kind and size.
    let large = Criteria {
        at_least: Some(1000),
        ..named("")
    };
    assert_eq!(search(&mut engine, large).await.0, ["/a/one.rar"]);
    let only_folders = Criteria {
        wanted: Wanted::Folders,
        ..named("")
    };
    assert_eq!(
        search(&mut engine, only_folders).await.0,
        ["/a", "/a/deep", "/a/deep/deeper", "/b"]
    );
    // Changed long ago: nothing made just now.
    let old = Criteria {
        before: lightfxp_engine::search::parse_day("2001-01-01"),
        ..named("")
    };
    assert!(search(&mut engine, old).await.0.is_empty());

    // No folder named: the search starts where the pane is, and leaves it there.
    go(&engine, PaneId::Right, "a");
    listing(&mut engine, PaneId::Right).await;
    let here = Criteria {
        name: "*.nfo".to_owned(),
        ..Criteria::default()
    };
    assert_eq!(
        search(&mut engine, here).await.0,
        ["/a/deep/deeper/three.nfo"]
    );
    engine
        .requests
        .send(Request::Refresh {
            pane: PaneId::Right,
        })
        .unwrap();
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["deep", "one.rar"]
    );

    // Asked to stop before it began: over at once, and said so.
    engine
        .requests
        .send(Request::Search {
            pane: PaneId::Right,
            criteria: Box::new(named("")),
        })
        .unwrap();
    engine.requests.send(Request::StopSearch).unwrap();
    let stopped = wait_for(&mut engine, |event| match event {
        Event::SearchEnded { stopped, .. } => Some(*stopped),
        _ => None,
    })
    .await;
    assert!(stopped);
    // A stop with nothing to stop is nothing.
    engine.requests.send(Request::StopSearch).unwrap();

    // What was found is fetched to the folder the other pane shows.
    let hit = |folder: &str, name: &str, size: u64| {
        let mut entry =
            lightfxp_proto::Entry::new(name.as_bytes().to_vec(), lightfxp_proto::EntryKind::File);
        entry.size = Some(size);
        Hit {
            folder: folder.as_bytes().to_vec(),
            entry,
        }
    };
    engine
        .requests
        .send(Request::EnqueueFound {
            from: PaneId::Right,
            hits: vec![hit("/a", "one.rar", 2000), hit("/a/deep", "two.rar", 500)],
            start: true,
        })
        .unwrap();
    wait_for(&mut engine, |event| match event {
        Event::QueueFinished { done, failed, .. } => {
            assert_eq!((*done, *failed), (2, 0));
            Some(())
        }
        _ => None,
    })
    .await;
    assert_eq!(
        std::fs::read(local.path().join("one.rar")).unwrap().len(),
        2000
    );
    assert_eq!(
        std::fs::read(local.path().join("two.rar")).unwrap().len(),
        500
    );

    // A pane that shows this computer has no site to search.
    engine
        .requests
        .send(Request::Search {
            pane: PaneId::Left,
            criteria: Box::new(named("")),
        })
        .unwrap();
    let mut said = false;
    wait_for(&mut engine, |event| match event {
        Event::Failed { message, .. } => {
            said = message.contains("not connected to a site");
            None
        }
        Event::SearchEnded {
            pane: PaneId::Left,
            stopped,
            found,
            ..
        } => {
            assert!(*stopped && *found == 0);
            Some(())
        }
        _ => None,
    })
    .await;
    assert!(said);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_cannot_be_listed_is_passed_over_and_counted() {
    use std::os::unix::fs::PermissionsExt as _;

    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("open")).unwrap();
    std::fs::write(remote.path().join("open/seen.txt"), b"seen").unwrap();
    let closed = remote.path().join("closed");
    std::fs::create_dir(&closed).unwrap();
    std::fs::write(closed.join("unseen.txt"), b"unseen").unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;

    let (found, folders, unreadable, stopped) = search(
        &mut engine,
        lightfxp_engine::search::Criteria {
            name: "*.txt".to_owned(),
            look_in: b"/".to_vec(),
            ..Default::default()
        },
    )
    .await;
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(found, ["/open/seen.txt"]);
    assert!(!stopped, "one folder out of reach does not end the search");
    assert_eq!(
        folders + unreadable,
        3,
        "{folders} listed, {unreadable} not"
    );
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_starts_by_itself_at_the_moment_of_its_schedule() {
    use lightfxp_config::choices::OnComplete;
    use lightfxp_engine::Schedule;

    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("up.bin"), vec![5u8; 4096]).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();

    // A stop before the start makes no schedule.
    send(
        &engine,
        Request::Schedule(Schedule {
            start: now() + 100,
            stop_by: Some(now() + 50),
            on_complete: None,
        }),
    );
    let refused = wait_for(&mut engine, |event| match event {
        Event::Failed { message, .. } => Some(message.clone()),
        Event::Scheduled(Some(_)) => panic!("scheduled all the same"),
        _ => None,
    })
    .await;
    assert!(refused.contains("before it is started"), "{refused}");

    // A schedule is said to be in force, and taken back when asked.
    let later = Schedule {
        start: now() + 3600,
        stop_by: None,
        on_complete: None,
    };
    send(&engine, Request::Schedule(later));
    send(&engine, Request::Unschedule);
    let mut set = None;
    wait_for(&mut engine, |event| match event {
        Event::Scheduled(Some(schedule)) => {
            set = Some(*schedule);
            None
        }
        Event::Scheduled(None) => Some(()),
        _ => None,
    })
    .await;
    assert_eq!(set, Some(later));

    // Its moment comes with nothing waiting: said, and nothing starts.
    send(
        &engine,
        Request::Schedule(Schedule {
            start: now(),
            stop_by: None,
            on_complete: None,
        }),
    );
    wait_for(&mut engine, |event| match event {
        Event::Log { text, .. } if text.contains("nothing in the queue is waiting") => Some(()),
        Event::ScheduleStarted | Event::QueueRunning(true) => panic!("started with nothing"),
        _ => None,
    })
    .await;

    // Something is queued and not started; two seconds later it starts by
    // itself, and ends the way this schedule says, not the preferences.
    send(
        &engine,
        Request::Enqueue {
            from: PaneId::Left,
            names: vec![b"up.bin".to_vec()],
        },
    );
    let asked = now();
    send(
        &engine,
        Request::Schedule(Schedule {
            start: asked + 2,
            stop_by: None,
            on_complete: Some(OnComplete::Disconnect),
        }),
    );
    let mut order = Vec::new();
    wait_for(&mut engine, |event| match event {
        Event::Scheduled(Some(_)) => {
            assert!(
                !remote.path().join("up.bin").exists(),
                "not before its time"
            );
            order.push("scheduled");
            None
        }
        Event::Scheduled(None) => {
            order.push("its moment");
            None
        }
        Event::ScheduleStarted => {
            order.push("started");
            None
        }
        Event::QueueFinished {
            action,
            done,
            failed,
            ..
        } => {
            assert_eq!((*action, *done, *failed), (OnComplete::Disconnect, 1, 0));
            Some(())
        }
        _ => None,
    })
    .await;
    assert_eq!(order, ["scheduled", "its moment", "started"]);
    assert!(now() >= asked + 2, "not before its time");
    assert_eq!(
        std::fs::read(remote.path().join("up.bin")).unwrap().len(),
        4096
    );
    // "Disconnect" was this run's ending: the site pane closes.
    wait_for(&mut engine, |event| {
        matches!(
            event,
            Event::PaneClosed {
                pane: PaneId::Right
            }
        )
        .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scheduled_run_whose_time_is_up_is_stopped_and_ends_as_it_was_to_end() {
    use lightfxp_config::choices::OnComplete;
    use lightfxp_engine::Schedule;

    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("slow.bin"), vec![6u8; 600_000]).unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    // Thirty seconds' worth of upload.
    send(
        &engine,
        Request::SetSpeedLimits {
            download: None,
            upload: Some(20),
        },
    );
    send(
        &engine,
        Request::Enqueue {
            from: PaneId::Left,
            names: vec![b"slow.bin".to_vec()],
        },
    );
    let asked = now();
    send(
        &engine,
        Request::Schedule(Schedule {
            start: asked,
            stop_by: Some(asked + 3),
            on_complete: Some(OnComplete::Disconnect),
        }),
    );
    let mut stopped = false;
    wait_for(&mut engine, |event| match event {
        Event::ScheduleStopped => {
            stopped = true;
            None
        }
        Event::QueueFinished { action, done, .. } => {
            assert_eq!((*action, *done), (OnComplete::Disconnect, 0));
            Some(())
        }
        _ => None,
    })
    .await;
    assert!(stopped);
    assert!(now() >= asked + 3 && now() < asked + 15);
    // The item is not lost: it waits for another run.
    let mut waiting = false;
    wait_for(&mut engine, |event| match event {
        Event::ItemState {
            state: ItemState::Waiting,
            ..
        } => {
            waiting = true;
            None
        }
        Event::PaneClosed {
            pane: PaneId::Right,
        } => Some(()),
        _ => None,
    })
    .await;
    assert!(waiting);
    let arrived = std::fs::metadata(remote.path().join("slow.bin")).map_or(0, |file| file.len());
    assert!(arrived < 600_000, "{arrived} bytes arrived");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_file_is_fetched_and_put_back_at_once_outside_the_queue() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("docs")).unwrap();
    std::fs::write(remote.path().join("docs/notes.txt"), b"first draft\r\n").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    let fetched = async |engine: &mut Engine| {
        wait_for(engine, |event| match event {
            Event::Fetched { outcome, .. } => Some(outcome.clone()),
            _ => None,
        })
        .await
    };
    let put_back = async |engine: &mut Engine| {
        wait_for(engine, |event| match event {
            Event::PutBack { outcome, .. } => Some(outcome.clone()),
            Event::QueueAdded { .. } => panic!("it went through the queue"),
            _ => None,
        })
        .await
    };

    // Fetched as it is, byte for byte, into a folder made on the way.
    let copy = work.path().join("edits/1/notes.txt");
    send(
        &engine,
        Request::Fetch {
            pane: PaneId::Right,
            path: b"/docs/notes.txt".to_vec(),
            to: copy.clone(),
        },
    );
    assert_eq!(fetched(&mut engine).await, Ok(()));
    assert_eq!(std::fs::read(&copy).unwrap(), b"first draft\r\n");

    // A file that is not there: said, and nothing is left behind to open.
    let missing = work.path().join("missing.txt");
    send(
        &engine,
        Request::Fetch {
            pane: PaneId::Right,
            path: b"/docs/none.txt".to_vec(),
            to: missing.clone(),
        },
    );
    assert!(fetched(&mut engine).await.is_err());
    assert!(!missing.exists());
    // A pane that shows this computer has nothing to fetch from.
    send(
        &engine,
        Request::Fetch {
            pane: PaneId::Left,
            path: b"/docs/notes.txt".to_vec(),
            to: missing.clone(),
        },
    );
    let refused = fetched(&mut engine).await.unwrap_err();
    assert!(refused.contains("not connected to a site"), "{refused}");

    // Changed here and put back in its place.
    std::fs::write(&copy, b"second draft\n").unwrap();
    send(
        &engine,
        Request::PutBack {
            pane: PaneId::Right,
            from: copy.clone(),
            path: b"/docs/notes.txt".to_vec(),
            keep_as: None,
        },
    );
    assert_eq!(put_back(&mut engine).await, Ok(()));
    assert_eq!(
        std::fs::read(remote.path().join("docs/notes.txt")).unwrap(),
        b"second draft\n"
    );

    // Put back with what was there kept under another name; and the pane
    // that shows the folder shows both at once.
    go(&engine, PaneId::Right, "/docs");
    listing(&mut engine, PaneId::Right).await;
    std::fs::write(&copy, b"third draft\n").unwrap();
    send(
        &engine,
        Request::PutBack {
            pane: PaneId::Right,
            from: copy.clone(),
            path: b"/docs/notes.txt".to_vec(),
            keep_as: Some(b"/docs/notes.txt.bak".to_vec()),
        },
    );
    assert_eq!(put_back(&mut engine).await, Ok(()));
    assert_eq!(
        listing(&mut engine, PaneId::Right).await,
        ["notes.txt", "notes.txt.bak"]
    );
    assert_eq!(
        std::fs::read(remote.path().join("docs/notes.txt.bak")).unwrap(),
        b"second draft\n"
    );
    assert_eq!(
        std::fs::read(remote.path().join("docs/notes.txt")).unwrap(),
        b"third draft\n"
    );

    // A new file, with nothing there to keep: put all the same.
    send(
        &engine,
        Request::PutBack {
            pane: PaneId::Right,
            from: copy.clone(),
            path: b"/docs/new.txt".to_vec(),
            keep_as: Some(b"/docs/new.txt.bak".to_vec()),
        },
    );
    assert_eq!(put_back(&mut engine).await, Ok(()));
    assert!(remote.path().join("docs/new.txt").exists());
    assert!(!remote.path().join("docs/new.txt.bak").exists());

    // The file to send is gone: said, the site untouched.
    send(
        &engine,
        Request::PutBack {
            pane: PaneId::Right,
            from: work.path().join("gone.txt"),
            path: b"/docs/notes.txt".to_vec(),
            keep_as: Some(b"/docs/should-not-appear".to_vec()),
        },
    );
    assert!(put_back(&mut engine).await.is_err());
    assert!(!remote.path().join("docs/should-not-appear").exists());
    assert_eq!(
        std::fs::read(remote.path().join("docs/notes.txt")).unwrap(),
        b"third draft\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_is_saved_to_a_named_file_and_loaded_back() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let kept = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("one.bin"), b"one").unwrap();
    std::fs::write(local.path().join("two.bin"), b"two").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    let saved = async |engine: &mut Engine| {
        wait_for(engine, |event| match event {
            Event::QueueSaved { outcome, .. } => Some(outcome.clone()),
            _ => None,
        })
        .await
    };

    send(
        &engine,
        Request::Enqueue {
            from: PaneId::Left,
            names: vec![b"one.bin".to_vec(), b"two.bin".to_vec()],
        },
    );
    // Into a folder that is made on the way.
    let file = kept.path().join("queues/night.queue.toml");
    send(&engine, Request::SaveQueue { to: file.clone() });
    assert_eq!(saved(&mut engine).await, Ok(2));
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        lightfxp_engine::Queue::from_toml(&text)
            .unwrap()
            .items()
            .len(),
        2
    );
    assert!(
        !file.with_extension("tmp").exists(),
        "nothing left beside it"
    );

    // Somewhere that cannot be written: said, and the engine goes on.
    let impossible = file.join("inside-a-file.toml");
    send(&engine, Request::SaveQueue { to: impossible });
    assert!(saved(&mut engine).await.is_err());

    // Emptied, and loaded back from the file: the two items again.
    send(&engine, Request::ClearQueue);
    send(&engine, Request::LoadQueue { text });
    let loaded = wait_for(&mut engine, |event| match event {
        Event::QueueAdded { items, .. } => Some(
            items
                .iter()
                .map(|item| item.name.clone())
                .collect::<Vec<_>>(),
        ),
        _ => None,
    })
    .await;
    assert_eq!(loaded, ["one.bin", "two.bin"]);
    // And what was loaded runs.
    send(&engine, Request::Start);
    wait_for(&mut engine, |event| match event {
        Event::QueueFinished { done, failed, .. } => {
            assert_eq!((*done, *failed), (2, 0));
            Some(())
        }
        _ => None,
    })
    .await;
    assert!(remote.path().join("two.bin").exists());
}

/// A transfer can be stopped at any moment: while the folder it goes to is
/// being listed, while the data connection is being asked for, while the
/// bytes move. Whenever it is, the connection is brought back in step, and
/// the next transfer goes through on it.
#[tokio::test(flavor = "multi_thread")]
async fn a_transfer_stopped_at_any_moment_leaves_a_connection_that_still_works() {
    let local = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("slow.bin"), vec![6u8; 300_000]).unwrap();
    std::fs::write(local.path().join("small.bin"), b"small").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), local.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    send(
        &engine,
        Request::SetSpeedLimits {
            download: None,
            upload: Some(30),
        },
    );

    // Stopped sooner and later after the item becomes the one worked on.
    for pause in [0, 1, 3, 6, 10, 15, 25, 40, 80, 200] {
        let _ = std::fs::remove_file(remote.path().join("slow.bin"));
        let _ = std::fs::remove_file(remote.path().join("small.bin"));
        send(
            &engine,
            Request::Refresh {
                pane: PaneId::Right,
            },
        );
        listing(&mut engine, PaneId::Right).await;
        send(
            &engine,
            Request::Transfer {
                from: PaneId::Left,
                names: vec![b"slow.bin".to_vec()],
            },
        );
        wait_for(&mut engine, |event| {
            matches!(
                event,
                Event::ItemState {
                    state: ItemState::Active,
                    ..
                }
            )
            .then_some(())
        })
        .await;
        tokio::time::sleep(Duration::from_millis(pause)).await;
        send(&engine, Request::Abort);
        wait_for(&mut engine, |event| match event {
            Event::ItemState {
                state: ItemState::Waiting,
                ..
            } => Some(()),
            Event::QueueFinished { .. } => panic!("pause {pause}: it was to be stopped"),
            _ => None,
        })
        .await;
        send(&engine, Request::ClearQueue);

        // The same connection, in step: a file goes through at once.
        send(
            &engine,
            Request::Transfer {
                from: PaneId::Left,
                names: vec![b"small.bin".to_vec()],
            },
        );
        let mut reconnected = false;
        let mut said = Vec::new();
        wait_for(&mut engine, |event| match event {
            Event::Log { text, .. } => {
                reconnected |= text.contains("again");
                said.push(text.clone());
                None
            }
            Event::QueueFinished { done, failed, .. } => {
                assert_eq!((*done, *failed), (1, 0), "pause {pause}: {said:#?}");
                Some(())
            }
            _ => None,
        })
        .await;
        assert!(
            !reconnected,
            "pause {pause}: the connection was kept: {said:#?}"
        );
        assert_eq!(
            std::fs::read(remote.path().join("small.bin")).unwrap(),
            b"small",
            "pause {pause}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_the_transfer_does_not_use_is_closed_if_the_preferences_say_so() {
    use lightfxp_engine::queue::{Item, Location, Name, Place, Position, Synchronization, Work};

    for close in [false, true] {
        let here = tempfile::tempdir().unwrap();
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        // Larger than any buffer on the way to the disk, and not a multiple of one.
        let content: Vec<u8> = (0..700_001u32).map(|index| (index % 251) as u8).collect();
        std::fs::write(first.path().join("wanted.bin"), &content).unwrap();
        std::fs::write(second.path().join("other.txt"), b"other").unwrap();
        let (one, two) = (
            start_server(first.path().to_owned()).await,
            start_server(second.path().to_owned()).await,
        );
        let mut settings = settings();
        settings.transfer.close_unused_connections = close;
        // The smallest buffer FlashFXP allows: many writes for this file.
        settings.transfer.disk_buffer_kilobytes = 1;

        // A site in each pane; the item is between the first and this computer.
        let mut engine = service::start(Arc::new(|| {}));
        let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
        send(
            &engine,
            Request::Configure {
                settings: Box::new(settings.clone()),
                autosave: None,
            },
        );
        for (pane, address) in [(PaneId::Left, one), (PaneId::Right, two)] {
            send(
                &engine,
                Request::Connect {
                    pane,
                    spec: spec(address),
                },
            );
            listing(&mut engine, pane).await;
        }
        let target = here.path().join("wanted.bin");
        send(
            &engine,
            Request::AddItems {
                items: vec![Item::new(Work::Transfer {
                    folder: false,
                    source: Location {
                        place: Place::Site {
                            key: format!("tester@127.0.0.1:{}", one.port()),
                            name: "first".to_owned(),
                        },
                        path: Name::from("/wanted.bin"),
                    },
                    target: Location {
                        place: Place::Local,
                        path: Name::from(target.to_str().unwrap()),
                    },
                    size: Some(700_001),
                    synchronization: Synchronization::OneWay,
                })],
                position: Position::Bottom,
            },
        );
        send(&engine, Request::Start);
        let mut said_closed = false;
        let mut quit_sent = 0;
        wait_for(&mut engine, |event| match event {
            Event::Log {
                pane: Some(PaneId::Right),
                text,
                ..
            } => {
                said_closed |= text.contains("not used by this transfer");
                quit_sent += usize::from(text == "QUIT");
                None
            }
            Event::QueueFinished { done, failed, .. } => {
                assert_eq!((*done, *failed), (1, 0), "close = {close}");
                Some(())
            }
            _ => None,
        })
        .await;
        assert_eq!(said_closed, close, "close = {close}");
        assert_eq!(quit_sent, usize::from(close), "close = {close}");
        // What arrived is what was there, whatever the size of the buffer.
        assert_eq!(std::fs::read(&target).unwrap(), content, "close = {close}");

        // The pane that lost its connection gets it back when it is used:
        // said in the log when it was closed, silent when it never was.
        // (The end of the queue lists both panes again by itself.)
        let mut again = false;
        let listed = wait_for(&mut engine, |event| match event {
            Event::Log {
                pane: Some(PaneId::Right),
                text,
                ..
            } => {
                again |= text.contains("again");
                None
            }
            Event::Listing {
                pane: PaneId::Right,
                entries,
                ..
            } => Some(names(entries)),
            _ => None,
        })
        .await;
        assert_eq!(listed, ["other.txt"], "close = {close}");
        assert_eq!(again, close, "close = {close}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_dropped_from_elsewhere_is_queued_for_the_pane_it_was_dropped_on() {
    let shown = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(elsewhere.path().join("a.bin"), b"aaa").unwrap();
    std::fs::create_dir(elsewhere.path().join("dir")).unwrap();
    std::fs::write(elsewhere.path().join("dir/inner.txt"), b"inner").unwrap();
    let address = start_server(remote.path().to_owned()).await;
    let mut engine = two_panes(&settings(), shown.path(), spec(address)).await;
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    let dropped = vec![
        elsewhere.path().join("a.bin"),
        elsewhere.path().join("dir"),
        // Gone by the time it was dropped: left out, the rest goes on.
        elsewhere.path().join("missing.bin"),
    ];

    // On the pane of a site: uploaded there, the folder with what is in it.
    send(
        &engine,
        Request::EnqueueLocal {
            to: PaneId::Right,
            paths: dropped.clone(),
            start: true,
        },
    );
    let queued = wait_for(&mut engine, |event| match event {
        Event::QueueAdded { items, .. } => Some(
            items
                .iter()
                .map(|item| (item.name.clone(), item.kind, item.folder))
                .collect::<Vec<_>>(),
        ),
        _ => None,
    })
    .await;
    assert_eq!(
        queued,
        [
            ("a.bin".to_owned(), TransferKind::Upload, false),
            ("dir".to_owned(), TransferKind::Upload, true)
        ]
    );
    wait_for(&mut engine, |event| match event {
        Event::QueueFinished { failed, .. } => {
            assert_eq!(*failed, 0);
            Some(())
        }
        _ => None,
    })
    .await;
    assert_eq!(std::fs::read(remote.path().join("a.bin")).unwrap(), b"aaa");
    assert_eq!(
        std::fs::read(remote.path().join("dir/inner.txt")).unwrap(),
        b"inner"
    );

    // On the pane of this computer: copied into the folder it shows. Not
    // started unless asked to.
    send(
        &engine,
        Request::EnqueueLocal {
            to: PaneId::Left,
            paths: dropped,
            start: false,
        },
    );
    let kinds = wait_for(&mut engine, |event| match event {
        Event::QueueAdded { items, .. } => {
            Some(items.iter().map(|item| item.kind).collect::<Vec<_>>())
        }
        _ => None,
    })
    .await;
    assert_eq!(kinds, [TransferKind::LocalCopy, TransferKind::LocalCopy]);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!shown.path().join("a.bin").exists(), "queued, not started");
    send(&engine, Request::Start);
    wait_for(&mut engine, |event| {
        matches!(event, Event::QueueFinished { failed: 0, .. }).then_some(())
    })
    .await;
    assert_eq!(std::fs::read(shown.path().join("a.bin")).unwrap(), b"aaa");
    assert!(shown.path().join("dir/inner.txt").is_file());
    // Nothing that can be queued: nothing is, and nothing starts.
    send(
        &engine,
        Request::EnqueueLocal {
            to: PaneId::Left,
            paths: vec![elsewhere.path().join("missing.bin")],
            start: true,
        },
    );
    send(&engine, Request::Refresh { pane: PaneId::Left });
    wait_for(&mut engine, |event| match event {
        Event::QueueAdded { .. } | Event::QueueRunning(true) => panic!("something was queued"),
        Event::Listing {
            pane: PaneId::Left, ..
        } => Some(()),
        _ => None,
    })
    .await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn moving_copies_and_then_removes_and_removes_nothing_that_was_not_copied() {
    use std::os::unix::fs::PermissionsExt as _;

    let from = tempfile::tempdir().unwrap();
    let to = tempfile::tempdir().unwrap();
    std::fs::write(from.path().join("m.bin"), b"moved").unwrap();
    std::fs::create_dir(from.path().join("d")).unwrap();
    std::fs::write(from.path().join("d/x.txt"), b"x").unwrap();
    std::fs::write(from.path().join("stays.txt"), b"stays").unwrap();

    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    send(
        &engine,
        Request::Configure {
            settings: Box::new(settings()),
            autosave: None,
        },
    );
    for (pane, folder) in [(PaneId::Left, from.path()), (PaneId::Right, to.path())] {
        send(
            &engine,
            Request::OpenLocal {
                pane,
                path: folder.to_owned(),
            },
        );
        listing(&mut engine, pane).await;
    }
    let finished = async |engine: &mut Engine| {
        wait_for(engine, |event| match event {
            Event::QueueFinished { done, failed, .. } => Some((*done, *failed)),
            _ => None,
        })
        .await
    };

    // Moved: there, and no longer here. What was not named stays.
    send(
        &engine,
        Request::Move {
            from: PaneId::Left,
            names: vec![b"m.bin".to_vec(), b"d".to_vec()],
        },
    );
    let (_, failed) = finished(&mut engine).await;
    assert_eq!(failed, 0);
    assert_eq!(std::fs::read(to.path().join("m.bin")).unwrap(), b"moved");
    assert_eq!(std::fs::read(to.path().join("d/x.txt")).unwrap(), b"x");
    assert!(!from.path().join("m.bin").exists());
    assert!(!from.path().join("d").exists());
    assert!(from.path().join("stays.txt").is_file());

    // The copy cannot be made: what was to be moved is not removed.
    std::fs::set_permissions(to.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    for pane in PaneId::BOTH {
        send(&engine, Request::Refresh { pane });
        listing(&mut engine, pane).await;
    }
    send(
        &engine,
        Request::Move {
            from: PaneId::Left,
            names: vec![b"stays.txt".to_vec()],
        },
    );
    let (done, failed) = finished(&mut engine).await;
    std::fs::set_permissions(to.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(done, 0);
    assert!(failed >= 1);
    assert_eq!(
        std::fs::read(from.path().join("stays.txt")).unwrap(),
        b"stays",
        "not copied, so not removed"
    );
    assert!(!to.path().join("stays.txt").exists());
}

/// Waits until the left pane is listed with exactly these names.
async fn shows(engine: &mut Engine, wanted: &[&str]) {
    wait_for(engine, |event| match event {
        Event::Listing {
            pane: PaneId::Left,
            entries,
            ..
        } if names(entries) == wanted => Some(()),
        _ => None,
    })
    .await;
}

/// A bin for the tests: the thing is put aside under another name, next
/// to where it was. One thing it refuses, as a bin on a disk without one
/// would.
fn bin_beside(path: &std::path::Path) -> Result<(), String> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    if name.starts_with("no-bin") {
        return Err(format!("{name} cannot go to the bin here"));
    }
    std::fs::rename(path, path.with_file_name(format!("binned-{name}")))
        .map_err(|error| error.to_string())
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_deleted_on_this_computer_goes_to_the_bin_if_there_is_one_and_it_is_wanted() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let fill = || {
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        std::fs::create_dir_all(root.join("full/inner")).unwrap();
        std::fs::write(root.join("full/inner/deep.txt"), b"deep").unwrap();
    };
    fill();
    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    let delete = |engine: &Engine, names: &[&str]| {
        send(
            engine,
            Request::Delete {
                pane: PaneId::Left,
                names: names.iter().map(|name| name.as_bytes().to_vec()).collect(),
            },
        );
    };
    send(
        &engine,
        Request::OpenLocal {
            pane: PaneId::Left,
            path: root.to_owned(),
        },
    );
    assert_eq!(listing(&mut engine, PaneId::Left).await, ["a.txt", "full"]);

    // Wanted by default, but nobody gave the engine a bin: removed for good.
    assert!(Settings::new().file_browser.delete_to_bin);
    delete(&engine, &["a.txt", "full"]);
    assert!(listing(&mut engine, PaneId::Left).await.is_empty());
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);

    // With a bin: a file, and a folder whole with what is in it.
    fill();
    send(&engine, Request::UseBin(Some(bin_beside)));
    send(&engine, Request::Refresh { pane: PaneId::Left });
    assert_eq!(listing(&mut engine, PaneId::Left).await, ["a.txt", "full"]);
    delete(&engine, &["a.txt", "full"]);
    assert_eq!(
        listing(&mut engine, PaneId::Left).await,
        ["binned-a.txt", "binned-full"]
    );
    assert_eq!(std::fs::read(root.join("binned-a.txt")).unwrap(), b"a");
    assert_eq!(
        std::fs::read(root.join("binned-full/inner/deep.txt")).unwrap(),
        b"deep"
    );

    // A bin that cannot take something says so, and the thing stays.
    std::fs::write(root.join("no-bin.txt"), b"stays").unwrap();
    send(&engine, Request::Refresh { pane: PaneId::Left });
    shows(&mut engine, &["binned-a.txt", "binned-full", "no-bin.txt"]).await;
    delete(&engine, &["no-bin.txt"]);
    let said = wait_for(&mut engine, |event| match event {
        Event::Failed {
            pane: Some(PaneId::Left),
            message,
        } => Some(message.clone()),
        _ => None,
    })
    .await;
    assert!(said.contains("cannot go to the bin here"), "{said}");
    assert_eq!(std::fs::read(root.join("no-bin.txt")).unwrap(), b"stays");

    // Not wanted: removed for good, bin or no bin.
    let mut settings = settings();
    settings.file_browser.delete_to_bin = false;
    send(
        &engine,
        Request::Configure {
            settings: Box::new(settings),
            autosave: None,
        },
    );
    delete(&engine, &["no-bin.txt", "binned-full"]);
    shows(&mut engine, &["binned-a.txt"]).await;
    assert!(!root.join("no-bin.txt").exists() && !root.join("binned-full").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_of_this_computer_in_the_queue_is_weighed_if_the_preferences_say_so() {
    let from = tempfile::tempdir().unwrap();
    let to = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(from.path().join("release/sub")).unwrap();
    std::fs::write(from.path().join("release/a.bin"), vec![0u8; 3000]).unwrap();
    std::fs::write(from.path().join("release/sub/b.bin"), vec![0u8; 456]).unwrap();
    std::fs::write(from.path().join("single.bin"), vec![0u8; 77]).unwrap();
    let mut engine = service::start(Arc::new(|| {}));
    let send = |engine: &Engine, request| engine.requests.send(request).unwrap();
    for (pane, path) in [(PaneId::Left, from.path()), (PaneId::Right, to.path())] {
        send(
            &engine,
            Request::OpenLocal {
                pane,
                path: path.to_owned(),
            },
        );
        listing(&mut engine, pane).await;
    }
    let queue = |engine: &Engine| {
        send(
            engine,
            Request::Enqueue {
                from: PaneId::Left,
                names: vec![b"release".to_vec(), b"single.bin".to_vec()],
            },
        );
    };
    let added = |event: &Event| match event {
        Event::QueueAdded { items, .. } => Some(
            items
                .iter()
                .map(|item| (item.id, item.name.clone(), item.size))
                .collect::<Vec<_>>(),
        ),
        _ => None,
    };

    // On by default: the folder's weight follows it into the queue; a
    // file has its own from the start.
    assert!(Settings::new().transfer.measure_local_folders);
    queue(&engine);
    let items = wait_for(&mut engine, added).await;
    let folder = items.iter().find(|(_, name, _)| name == "release").unwrap();
    assert_ne!(folder.2, Some(3456), "not known yet when queued");
    assert!(items.contains(&(folder.0 + 1, "single.bin".to_owned(), Some(77))));
    let weighed = wait_for(&mut engine, |event| match event {
        Event::ItemSize { id, size } => Some((*id, *size)),
        _ => None,
    })
    .await;
    assert_eq!(weighed, (folder.0, 3456));

    // Off: queued the same, and never weighed.
    let mut settings = settings();
    settings.transfer.measure_local_folders = false;
    send(
        &engine,
        Request::Configure {
            settings: Box::new(settings),
            autosave: None,
        },
    );
    queue(&engine);
    wait_for(&mut engine, added).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    while let Ok(event) = engine.events.try_recv() {
        assert!(
            !matches!(event, Event::ItemSize { .. }),
            "weighed although turned off"
        );
    }
}
