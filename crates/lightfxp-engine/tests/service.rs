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
