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

use lightfxp_config::Site;
use lightfxp_engine::service::{
    self, Engine, Event, LogKind, PaneId, PaneSecurity, Request, TransferKind,
};
use lightfxp_net::TrustPolicy;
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

fn site(address: SocketAddr) -> Site {
    Site::parse(&format!(
        "ftp://tester:secret@127.0.0.1:{}/",
        address.port()
    ))
    .unwrap()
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
            site: site(address),
            trust: TrustPolicy::default(),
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
        Event::TransferQueued { id, kind, size, .. } => Some((*id, *kind, *size)),
        _ => None,
    })
    .await;
    assert_eq!((kind, size), (TransferKind::Upload, Some(200_000)));
    let mut last_progress = 0;
    wait_for(&mut engine, |event| match event {
        Event::TransferProgress { id: seen, bytes } if *seen == id => {
            last_progress = *bytes;
            None
        }
        Event::TransferDone { id: seen } if *seen == id => Some(()),
        Event::TransferFailed { reason, .. } => panic!("upload failed: {reason}"),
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
        Event::TransferQueued { kind, .. } => Some(*kind),
        _ => None,
    })
    .await;
    assert_eq!(kind, TransferKind::Download);
    wait_for(&mut engine, |event| match event {
        Event::TransferDone { .. } => Some(()),
        Event::TransferFailed { reason, .. } => panic!("download failed: {reason}"),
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
            site: site(address),
            trust: TrustPolicy::default(),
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
    send(
        &engine,
        Request::Connect {
            pane: PaneId::Left,
            site: nowhere,
            trust: TrustPolicy::default(),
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
            site: site(address),
            trust: TrustPolicy::default(),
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

    // Folders are not transferred yet: said plainly, not silently skipped.
    send(
        &engine,
        Request::Transfer {
            from: PaneId::Right,
            names: vec![b"a folder".to_vec()],
        },
    );
    let reason = wait_for(&mut engine, |event| match event {
        Event::TransferFailed { reason, .. } => Some(reason.clone()),
        _ => None,
    })
    .await;
    assert!(reason.contains("Folders"), "{reason}");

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
