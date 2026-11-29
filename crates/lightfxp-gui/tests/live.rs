// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface connected to the real engine, against an FTP server running
//! inside the test process. No window is opened: the interface is stepped
//! frame by frame.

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
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::{FileKind, QueueKind, QueueState, Security};
use lightfxp_gui::{App, Language};

fn start_server(runtime: &tokio::runtime::Runtime, root: PathBuf) -> SocketAddr {
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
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
    })
}

/// Steps the interface until the condition holds.
fn wait_until(harness: &mut Harness<'_, App>, what: &str, mut ready: impl FnMut(&App) -> bool) {
    let started = Instant::now();
    loop {
        harness.step();
        if ready(harness.state()) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "timed out waiting for: {what}"
        );
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn names(app: &App, pane: PaneId) -> Vec<String> {
    let view = if pane == PaneId::Left {
        &app.left
    } else {
        &app.right
    };
    view.rows.iter().map(|row| row.name.clone()).collect()
}

fn harness_for(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1360.0, 840.0))
        .build_ui_state(|ui, app: &mut App| app.show(ui), app)
}

#[test]
fn connect_browse_and_transfer_through_the_interface() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    std::fs::write(
        remote.path().join("incoming/release.r00"),
        vec![1u8; 300_000],
    )
    .unwrap();
    std::fs::write(remote.path().join("readme.nfo"), b"hello").unwrap();
    std::fs::write(local.path().join("upload.bin"), vec![2u8; 150_000]).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);

    // The left pane shows a local directory.
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local listing", |app| {
        names(app, PaneId::Left) == ["upload.bin"]
    });
    assert_eq!(harness.state().left.security, Security::Local);

    // Quick connect on the right pane.
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the remote listing", |app| {
        names(app, PaneId::Right) == ["incoming", "readme.nfo"]
    });
    {
        let app = harness.state();
        assert_eq!(app.right.title, "127.0.0.1");
        assert!(
            !app.quick_connect.contains("password"),
            "the address box shows no password"
        );
        assert_eq!(app.right.security, Security::Plain);
        assert_eq!(app.right.path, "/");
        assert_eq!(
            app.right.rows[0].kind,
            FileKind::Folder,
            "folders come first"
        );
        assert!(
            app.log.iter().any(|line| line.text == "PASS ****"),
            "the dialogue is in the log"
        );
        assert!(
            app.log
                .iter()
                .all(|line| !line.text.contains("not-a-real-password")),
            "the password is not"
        );
    }

    // Double click on the folder enters it.
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the folder's listing", |app| {
        names(app, PaneId::Right) == ["release.r00"]
    });
    assert_eq!(harness.state().right.path, "/incoming");

    // Double click on a remote file does nothing unless the preferences say
    // otherwise, as in FlashFXP.
    harness.state_mut().open_row(PaneId::Right, 0);
    for _ in 0..5 {
        harness.step();
    }
    assert!(harness.state().queue.is_empty());

    // Set to transfer, a double click downloads the file to the other pane.
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .double_click_remote = lightfxp_config::choices::FileAction::Transfer;
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the download", |app| {
        app.queue
            .first()
            .is_some_and(|item| item.state == QueueState::Done)
    });
    assert_eq!(harness.state().queue[0].kind, QueueKind::Download);
    assert_eq!(
        std::fs::read(local.path().join("release.r00")).unwrap(),
        vec![1u8; 300_000]
    );
    wait_until(&mut harness, "the refreshed local listing", |app| {
        names(app, PaneId::Left) == ["release.r00", "upload.bin"]
    });

    // Select a local file and press Transfer: it is uploaded.
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        let index = app
            .left
            .rows
            .iter()
            .position(|row| row.name == "upload.bin")
            .unwrap();
        app.left.selected.insert(index);
        app.transfer_selection();
    }
    wait_until(&mut harness, "the upload", |app| {
        app.queue.len() == 2 && app.queue[1].state == QueueState::Done
    });
    assert_eq!(harness.state().queue[1].kind, QueueKind::Upload);
    assert_eq!(
        std::fs::read(remote.path().join("incoming/upload.bin")).unwrap(),
        vec![2u8; 150_000]
    );
    wait_until(&mut harness, "the refreshed remote listing", |app| {
        names(app, PaneId::Right) == ["release.r00", "upload.bin"]
    });
}

#[test]
fn a_bad_address_is_explained_in_the_status_bar_without_contacting_anything() {
    let app = App::live(
        Language::Italian,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    {
        let app = harness.state_mut();
        app.quick_connect = "http://example.org".to_owned();
        app.connect();
    }
    harness.step();
    // Nothing was sent to a server: the log has no command.
    assert!(
        harness
            .state()
            .log
            .iter()
            .all(|line| line.kind != lightfxp_gui::model::LogKind::Command)
    );
    assert_eq!(harness.state().right.security, Security::Offline);
}

#[test]
fn a_refused_connection_is_reported() {
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    {
        let app = harness.state_mut();
        app.quick_connect = "ftp://127.0.0.1:1/".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the error in the log", |app| {
        app.log
            .iter()
            .any(|line| line.kind == lightfxp_gui::model::LogKind::Error)
    });
    assert_eq!(harness.state().right.security, Security::Offline);
}
