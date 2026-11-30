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
    clippy::assigning_clones,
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
    // A new run of the queue clears what the last one finished.
    wait_until(&mut harness, "the upload", |app| {
        app.queue.len() == 1
            && app.queue[0].kind == QueueKind::Upload
            && app.queue[0].state == QueueState::Done
    });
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

/// A local folder on the left, the site on the right, in a fresh application.
fn connected(
    server_runtime: &tokio::runtime::Runtime,
    local: &std::path::Path,
    remote: &std::path::Path,
    app: App,
) -> Harness<'static, App> {
    let address = start_server(server_runtime, remote.to_owned());
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, local.to_owned());
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "both listings", |app| {
        app.right.security == Security::Plain && app.left.security == Security::Local
    });
    harness
}

fn select(app: &mut App, pane: PaneId, name: &str) {
    app.active = pane;
    let view = if pane == PaneId::Left {
        &mut app.left
    } else {
        &mut app.right
    };
    let index = view
        .rows
        .iter()
        .position(|row| row.name == name)
        .unwrap_or_else(|| panic!("{name} is not listed"));
    view.selected.clear();
    view.selected.insert(index);
}

#[test]
fn a_file_that_already_exists_is_asked_about_and_the_answer_is_obeyed() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("file.bin"), vec![5u8; 50_000]).unwrap();
    std::fs::write(local.path().join("file.bin"), b"an older copy").unwrap();
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the remote file", |app| {
        names(app, PaneId::Right) == ["file.bin"]
    });

    select(harness.state_mut(), PaneId::Right, "file.bin");
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the question", |app| {
        app.asks_about_a_file() == Some("file.bin")
    });
    assert!(harness.state().queue_running);
    assert_eq!(
        std::fs::read(local.path().join("file.bin")).unwrap(),
        b"an older copy",
        "nothing is touched before the answer"
    );
    // The question is drawn like everything else.
    harness.run_steps(3);

    harness
        .state_mut()
        .answer_ask(lightfxp_engine::Answer::Overwrite);
    wait_until(&mut harness, "the download", |app| {
        app.queue.len() == 1 && app.queue[0].state == QueueState::Done
    });
    assert_eq!(harness.state().asks_about_a_file(), None);
    assert_eq!(
        std::fs::read(local.path().join("file.bin")).unwrap(),
        vec![5u8; 50_000]
    );
    wait_until(&mut harness, "the queue to be idle", |app| {
        !app.queue_running
    });
}

#[test]
fn queueing_waits_for_transfer_and_the_queue_can_be_cleared() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("a.bin"), b"aaa").unwrap();
    std::fs::write(remote.path().join("b.bin"), b"bbb").unwrap();
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the remote files", |app| {
        names(app, PaneId::Right) == ["a.bin", "b.bin"]
    });

    // FlashFXP "Queue selected": in the queue, and nothing happens.
    select(harness.state_mut(), PaneId::Right, "a.bin");
    harness.state_mut().queue_selection();
    wait_until(&mut harness, "the queued item", |app| app.queue.len() == 1);
    for _ in 0..10 {
        harness.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(harness.state().queue[0].state, QueueState::Pending);
    assert!(!harness.state().queue_running);
    assert!(!local.path().join("a.bin").exists());

    // Cleared, and queued again with another file.
    harness.state_mut().clear_queue();
    wait_until(&mut harness, "the empty queue", |app| app.queue.is_empty());
    select(harness.state_mut(), PaneId::Right, "b.bin");
    harness.state_mut().queue_selection();
    wait_until(&mut harness, "the queued item", |app| app.queue.len() == 1);

    // "Transfer" with nothing selected works through the queue.
    harness.state_mut().right.selected.clear();
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the transfer", |app| {
        app.queue.len() == 1 && app.queue[0].state == QueueState::Done
    });
    assert_eq!(std::fs::read(local.path().join("b.bin")).unwrap(), b"bbb");
    assert!(
        !local.path().join("a.bin").exists(),
        "the cleared item was not transferred"
    );
}

#[test]
fn what_is_left_in_the_queue_is_there_again_at_the_next_start() {
    use lightfxp_config::Store;
    use lightfxp_gui::profile::Profile;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("later.bin"), b"later").unwrap();
    let start = || {
        App::with_profile(
            Language::English,
            Live::start(egui::Context::default()).unwrap(),
            Profile::load(Store::at(data.path())).unwrap(),
        )
    };

    {
        let mut harness = connected(&server_runtime, local.path(), remote.path(), start());
        wait_until(&mut harness, "the remote file", |app| {
            names(app, PaneId::Right) == ["later.bin"]
        });
        select(harness.state_mut(), PaneId::Right, "later.bin");
        harness.state_mut().queue_selection();
        wait_until(&mut harness, "the queued item", |app| app.queue.len() == 1);
        // The queue is saved within a second or so of changing.
        let started = Instant::now();
        while !data.path().join("queue.toml").exists() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "the queue was not saved"
            );
            harness.step();
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    // A new run: the item is back, waiting, and nothing has been transferred.
    let mut harness = harness_for(start());
    // Asked about first, as FlashFXP does; and put back when told to.
    assert_eq!(harness.state().queue_restore(), Some(1));
    assert!(harness.state().queue.is_empty());
    harness
        .state_mut()
        .answer_queue_restore(lightfxp_gui::ui::queue_files::RestoreAnswer::Restore);
    wait_until(&mut harness, "the restored queue", |app| {
        app.queue.len() == 1
    });
    let app = harness.state();
    assert_eq!(app.queue[0].name, "later.bin");
    assert_eq!(app.queue[0].state, QueueState::Pending);
    assert_eq!(app.queue[0].kind, QueueKind::Download);
    assert!(!app.queue_running);
    assert!(!local.path().join("later.bin").exists());
}

#[test]
fn files_are_deleted_renamed_and_folders_made_from_the_panes() {
    use egui_kittest::kittest::Queryable;
    use lightfxp_gui::app::FilePrompt;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    for root in [local.path(), remote.path()] {
        std::fs::write(root.join("a.txt"), b"a").unwrap();
        std::fs::write(root.join("b.txt"), b"b").unwrap();
        std::fs::create_dir(root.join("old")).unwrap();
        std::fs::write(root.join("old/inside.bin"), b"x").unwrap();
    }
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the listings", |app| {
        names(app, PaneId::Left).len() == 3 && names(app, PaneId::Right).len() == 3
    });

    for (pane, root) in [(PaneId::Right, remote.path()), (PaneId::Left, local.path())] {
        // Deleting asks first, naming what is about to go.
        select(harness.state_mut(), pane, "a.txt");
        harness.state_mut().ask_delete(pane);
        assert!(matches!(
            harness.state().file_prompt(),
            Some(FilePrompt::Delete { names, .. }) if names.len() == 1 && names[0].1 == "a.txt"
        ));
        // The question is on screen in every language.
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.run_steps(2);
        }
        harness.state_mut().i18n.set_language(Language::English);
        harness.run_steps(2);
        assert!(harness.query_by_label("Delete a.txt?").is_some());
        // "Cancel" leaves everything as it was.
        harness.state_mut().answer_file_prompt(false);
        harness.run_steps(3);
        assert!(root.join("a.txt").exists());
        assert!(harness.state().file_prompt().is_none());

        // Asked again, and answered with the button of the window.
        harness.state_mut().ask_delete(pane);
        harness.run_steps(2);
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Delete")
            .click();
        wait_until(&mut harness, "the file to be gone", |app| {
            names(app, pane) == ["old", "b.txt"]
        });
        assert!(!root.join("a.txt").exists());

        // A folder goes with everything in it. Without "Confirmations:
        // Delete files/folders" nothing is asked.
        harness.state_mut().profile.settings.confirmations.delete = false;
        select(harness.state_mut(), pane, "old");
        harness.state_mut().ask_delete(pane);
        assert!(harness.state().file_prompt().is_none());
        wait_until(&mut harness, "the folder to be gone", |app| {
            names(app, pane) == ["b.txt"]
        });
        assert!(!root.join("old").exists());
        harness.state_mut().profile.settings.confirmations.delete = true;

        // Renaming starts from the name there is.
        select(harness.state_mut(), pane, "b.txt");
        harness.state_mut().ask_rename(pane);
        assert!(matches!(
            harness.state().file_prompt(),
            Some(FilePrompt::Rename { to, .. }) if to == "b.txt"
        ));
        harness.run_steps(2);
        // Unchanged, or blank: nothing is asked of anyone.
        harness.state_mut().answer_file_prompt(true);
        harness.state_mut().ask_rename(pane);
        harness.state_mut().type_in_file_prompt("  ");
        harness.state_mut().answer_file_prompt(true);
        harness.run_steps(3);
        assert!(root.join("b.txt").exists());
        harness.state_mut().ask_rename(pane);
        harness.state_mut().type_in_file_prompt("renamed.txt");
        harness.run_steps(2);
        harness.state_mut().answer_file_prompt(true);
        wait_until(&mut harness, "the new name", |app| {
            names(app, pane) == ["renamed.txt"]
        });
        assert_eq!(std::fs::read(root.join("renamed.txt")).unwrap(), b"b");

        // A new folder.
        harness.state_mut().ask_new_folder(pane);
        assert!(matches!(
            harness.state().file_prompt(),
            Some(FilePrompt::NewFolder { name, .. }) if name.is_empty()
        ));
        harness.run_steps(2);
        harness.state_mut().type_in_file_prompt("made here");
        harness.state_mut().answer_file_prompt(true);
        wait_until(&mut harness, "the new folder", |app| {
            names(app, pane) == ["made here", "renamed.txt"]
        });
        assert!(root.join("made here").is_dir());
    }

    // The menu of a right click: what is under the pointer is selected,
    // and the choice is carried out.
    harness.run_steps(2);
    harness
        .query_all_by_label("renamed.txt")
        .next()
        .expect("the row is on screen")
        .click_secondary();
    harness.run_steps(3);
    harness
        .get_by_role_and_label(egui::accesskit::Role::Button, "Rename")
        .click();
    harness.run_steps(3);
    assert!(
        matches!(
            harness.state().file_prompt(),
            Some(FilePrompt::Rename { to, .. }) if to == "renamed.txt"
        ),
        "{:?}",
        harness.state().file_prompt()
    );
    harness.state_mut().answer_file_prompt(false);

    // The raw command line: hidden until asked for, then what is typed
    // goes to the active pane's site and the line is ready for the next.
    {
        let app = harness.state_mut();
        app.profile.settings.interface.show_raw_command_line = true;
        app.active = PaneId::Right;
        app.raw_command = "  NOOP  ".to_owned();
    }
    harness.run_steps(2);
    harness.state_mut().send_raw_command();
    assert!(harness.state().raw_command.is_empty());
    wait_until(&mut harness, "the command in the log", |app| {
        app.log.iter().any(|line| line.text == "NOOP")
    });
}

#[test]
fn the_session_and_the_transfers_are_logged_to_files_when_asked() {
    use lightfxp_config::Store;
    use lightfxp_gui::profile::Profile;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("down.bin"), vec![5u8; 40_000]).unwrap();
    std::fs::write(local.path().join("up.bin"), vec![6u8; 30_000]).unwrap();
    let data = tempfile::tempdir().unwrap();
    let logs = tempfile::tempdir().unwrap();

    let mut app = App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        Profile::load(Store::at(data.path())).unwrap(),
    );
    assert!(app.session_log_path().is_none(), "off unless asked for");
    {
        let logging = &mut app.profile.settings.logging;
        logging.enabled = true;
        logging.folder = logs.path().to_string_lossy().into_owned();
        logging.uploads = false;
        logging.skipped = true;
    }
    app.profile.settings.rules.no_match = lightfxp_config::rules::RuleAction::Skip;
    app.settings_changed();
    let session = app.session_log_path().expect("logging is on").to_owned();
    assert!(session.starts_with(logs.path()));
    let transfers = session.with_file_name("transfers.log");

    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the listings", |app| {
        names(app, PaneId::Left) == ["up.bin"] && names(app, PaneId::Right) == ["down.bin"]
    });
    let finished = |harness: &mut Harness<'_, App>, what: &str| {
        wait_until(harness, what, |app| {
            !app.queue_running && app.queue.iter().all(|item| !item.state.is_live())
        });
    };

    // A download, an upload, and a download of what is already here.
    select(harness.state_mut(), PaneId::Right, "down.bin");
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the download", |app| {
        names(app, PaneId::Left).contains(&"down.bin".to_owned())
    });
    finished(&mut harness, "the queue to end");
    select(harness.state_mut(), PaneId::Left, "up.bin");
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the upload", |app| {
        names(app, PaneId::Right).contains(&"up.bin".to_owned())
    });
    finished(&mut harness, "the queue to end again");
    select(harness.state_mut(), PaneId::Right, "down.bin");
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the skip", |app| {
        app.queue
            .iter()
            .any(|item| matches!(item.state, QueueState::Skipped(_)))
    });
    finished(&mut harness, "the queue to end a third time");

    let dialogue = std::fs::read_to_string(&session).unwrap();
    assert!(dialogue.contains("[R] USER tester"), "{dialogue}");
    assert!(dialogue.contains("RETR /down.bin"), "{dialogue}");
    assert!(
        !dialogue.contains("STOR"),
        "the dialogue of uploads was switched off: {dialogue}"
    );
    assert!(
        !dialogue.contains("not-a-real-password"),
        "no password is ever in the log"
    );
    let fates = std::fs::read_to_string(&transfers).unwrap();
    let lines: Vec<&str> = fates.lines().collect();
    assert!(
        lines.iter().any(|line| line.contains("OK       down.bin")),
        "{fates}"
    );
    assert!(
        lines.iter().any(|line| line.contains("OK       up.bin")),
        "{fates}"
    );
    assert!(
        lines.iter().any(|line| line.contains("SKIPPED  down.bin")),
        "{fates}"
    );
    assert_eq!(
        lines.iter().filter(|line| line.contains("SUMMARY")).count(),
        3,
        "one summary per run of the queue: {fates}"
    );

    // Switched off, nothing more is written; the files that are there stay.
    let size = std::fs::metadata(&session).unwrap().len();
    harness.state_mut().profile.settings.logging.enabled = false;
    harness.state_mut().settings_changed();
    assert!(harness.state().session_log_path().is_none());
    harness.state_mut().refresh(PaneId::Right);
    harness.run_steps(20);
    assert_eq!(std::fs::metadata(&session).unwrap().len(), size);
}

#[test]
fn custom_commands_ask_their_questions_and_run_on_what_is_selected() {
    use lightfxp_config::{CustomCommand, Store};
    use lightfxp_gui::profile::Profile;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("UPPER.TXT"), b"x").unwrap();
    std::fs::create_dir(remote.path().join("sub")).unwrap();
    let data = tempfile::tempdir().unwrap();
    let app = App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        Profile::load(Store::at(data.path())).unwrap(),
    );
    // A fresh installation has the usual commands of glftpd sites.
    let position = |app: &App, name: &str| {
        app.profile
            .commands
            .commands
            .iter()
            .position(|command| command.name == name)
            .unwrap_or_else(|| panic!("there is a command called {name}"))
    };
    assert!(app.profile.commands.commands.len() > 20);
    assert!(
        app.profile
            .commands
            .commands
            .iter()
            .all(|command| command.menu == ["glftpd"])
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the listing", |app| {
        names(app, PaneId::Right).len() == 2
    });
    let sent = |app: &App, line: &str| app.log.iter().any(|logged| logged.text == line);

    // One that asks nothing goes at once, to the active pane's site.
    let who = position(harness.state(), "Who is online");
    harness.state_mut().run_command(who);
    assert!(harness.state().command_questions().is_none());
    wait_until(&mut harness, "SITE WHO", |app| sent(app, "SITE WHO"));

    // One that asks: the question is on screen, and the answer goes in.
    let newest = position(harness.state(), "Newest directories");
    harness.state_mut().run_command(newest);
    assert_eq!(
        harness.state().command_questions(),
        Some(&["How many".to_owned()][..])
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.state_mut().answer_command(None);
    harness.run_steps(3);
    assert!(
        !sent(harness.state(), "SITE NEW "),
        "given up: nothing is sent"
    );
    harness.state_mut().run_command(newest);
    harness
        .state_mut()
        .answer_command(Some(vec!["5".to_owned()]));
    wait_until(&mut harness, "SITE NEW 5", |app| sent(app, "SITE NEW 5"));

    // One that works on what is selected says so when nothing is.
    let lower = position(harness.state(), "Rename to lower case");
    harness.state_mut().right.selected.clear();
    harness.state_mut().run_command(lower);
    assert!(
        harness
            .state()
            .notice()
            .is_some_and(|notice| notice.contains("nothing is selected")),
        "{:?}",
        harness.state().notice()
    );
    // With a selection its two lines go together, and the file is renamed.
    select(harness.state_mut(), PaneId::Right, "UPPER.TXT");
    harness.state_mut().run_command(lower);
    assert!(harness.state().notice().is_none());
    wait_until(&mut harness, "the rename", |app| {
        sent(app, "RNTO upper.txt")
    });
    assert!(sent(harness.state(), "RNFR UPPER.TXT"));
    harness.state_mut().refresh(PaneId::Right);
    wait_until(&mut harness, "the new name", |app| {
        names(app, PaneId::Right).contains(&"upper.txt".to_owned())
    });

    // Commands of one's own: what the editor saves replaces the list, a
    // command without a name or a text is left out, and the file is written.
    harness.state_mut().open_commands_editor();
    harness.run_steps(2);
    let command = |name: &str, text: &str| CustomCommand {
        name: name.to_owned(),
        command: text.to_owned(),
        shortcut: String::new(),
        menu: vec!["Mine".to_owned(), "Deep".to_owned()],
    };
    harness.state_mut().save_commands(vec![
        command("Go and look", "&cd /sub\nDelay 0.05\nList\nNOOP"),
        command("Not yet", "&window Results"),
        command("", "SITE WHO"),
        command("No text", "  "),
    ]);
    assert_eq!(harness.state().profile.commands.commands.len(), 2);
    let on_disk = std::fs::read_to_string(data.path().join("commands.toml")).unwrap();
    assert!(
        on_disk.contains("Go and look") && !on_disk.contains("No text"),
        "{on_disk}"
    );
    // The menus draw with the new list.
    harness.run_steps(2);

    harness.state_mut().active = PaneId::Right;
    harness.state_mut().run_command(0);
    wait_until(&mut harness, "the folder to be entered", |app| {
        app.right.path == "/sub"
    });
    wait_until(&mut harness, "the command after the pause", |app| {
        sent(app, "NOOP")
    });
    // A step that cannot be done yet is said in the log, not dropped in silence.
    harness.state_mut().run_command(1);
    assert!(
        harness
            .state()
            .log
            .iter()
            .any(|line| line.text.contains("\"&window\"") && line.text.contains("not available")),
        "{:?}",
        harness.state().log.last()
    );

    // Another run has the list that was saved, not the starting one; and a
    // list emptied on purpose stays empty.
    drop(harness);
    let again = Profile::load(Store::at(data.path())).unwrap();
    let kept: Vec<&str> = again
        .commands
        .commands
        .iter()
        .map(|command| command.name.as_str())
        .collect();
    assert_eq!(kept, ["Go and look", "Not yet"]);
    let mut app = App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        again,
    );
    app.save_commands(Vec::new());
    assert!(
        Profile::load(Store::at(data.path()))
            .unwrap()
            .commands
            .commands
            .is_empty()
    );
}

#[test]
fn folders_are_compared_and_browsed_together() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    for root in [local.path(), remote.path()] {
        std::fs::create_dir_all(root.join("Shared/deeper")).unwrap();
        std::fs::write(root.join("same.bin"), vec![1u8; 100]).unwrap();
    }
    std::fs::write(local.path().join("differs.bin"), vec![1u8; 10]).unwrap();
    std::fs::write(remote.path().join("differs.bin"), vec![1u8; 20]).unwrap();
    std::fs::write(local.path().join("only-here.bin"), b"x").unwrap();
    std::fs::create_dir(remote.path().join("only-there")).unwrap();
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the listings", |app| {
        names(app, PaneId::Left).len() == 4 && names(app, PaneId::Right).len() == 4
    });
    let selected = |app: &App, pane: PaneId| {
        let view = if pane == PaneId::Left {
            &app.left
        } else {
            &app.right
        };
        view.selected
            .iter()
            .map(|index| view.rows[*index].name.clone())
            .collect::<Vec<_>>()
    };

    // What each side has that the other has not, or has differently.
    harness.state_mut().compare_folders();
    assert_eq!(
        selected(harness.state(), PaneId::Left),
        ["differs.bin", "only-here.bin"]
    );
    assert_eq!(
        selected(harness.state(), PaneId::Right),
        ["only-there", "differs.bin"]
    );
    harness.run_steps(2);

    // Apart: entering a folder on one side leaves the other where it was.
    assert!(!harness.state().synchronized_browsing);
    harness
        .state_mut()
        .browse(PaneId::Right, b"Shared".to_vec());
    wait_until(&mut harness, "the site in Shared", |app| {
        app.right.path == "/Shared"
    });
    assert_eq!(harness.state().left.path, local.path().to_string_lossy());
    harness.state_mut().browse(PaneId::Right, b"..".to_vec());
    wait_until(&mut harness, "the site back at the top", |app| {
        app.right.path == "/"
    });

    // Together: both enter, both go deeper, both come back up.
    harness.state_mut().synchronized_browsing = true;
    harness
        .state_mut()
        .browse(PaneId::Right, b"Shared".to_vec());
    wait_until(&mut harness, "both in Shared", |app| {
        app.right.path == "/Shared" && app.left.path.ends_with("Shared")
    });
    harness.state_mut().browse(PaneId::Left, b"deeper".to_vec());
    wait_until(&mut harness, "both in deeper", |app| {
        app.right.path == "/Shared/deeper" && app.left.path.ends_with("deeper")
    });
    harness.state_mut().browse(PaneId::Left, b"..".to_vec());
    harness.state_mut().browse(PaneId::Left, b"..".to_vec());
    wait_until(&mut harness, "both at the top", |app| {
        app.right.path == "/" && app.left.path == local.path().to_string_lossy()
    });
    // A folder only one side has is entered there alone, without an error.
    harness
        .state_mut()
        .browse(PaneId::Right, b"only-there".to_vec());
    wait_until(&mut harness, "the site alone in its folder", |app| {
        app.right.path == "/only-there"
    });
    harness.run_steps(5);
    assert_eq!(harness.state().left.path, local.path().to_string_lossy());
    assert!(
        harness.state().notice().is_none(),
        "{:?}",
        harness.state().notice()
    );
}

#[test]
fn closing_the_window_is_asked_about_while_there_is_work_and_tab_switches_panes() {
    use egui_kittest::kittest::Queryable;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("a.bin"), vec![1u8; 2000]).unwrap();
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = connected(&server_runtime, local.path(), remote.path(), app);
    wait_until(&mut harness, "the listing", |app| {
        names(app, PaneId::Right) == ["a.bin"]
    });

    // Nothing to lose: the window simply closes.
    assert_eq!(harness.state().reason_to_stay(), None);
    assert!(harness.state_mut().request_exit());

    // Something waiting in the queue: asked about, in every language.
    select(harness.state_mut(), PaneId::Right, "a.bin");
    harness.state_mut().queue_selection();
    wait_until(&mut harness, "the item in the queue", |app| {
        !app.queue.is_empty()
    });
    assert_eq!(harness.state().reason_to_stay(), Some("exit-with-queue"));
    assert!(!harness.state_mut().request_exit());
    assert_eq!(harness.state().exit_question(), Some("exit-with-queue"));
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("There are still items in the queue.")
            .is_some()
    );
    // "Cancel": the window stays, and the next attempt asks again.
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert_eq!(harness.state().exit_question(), None);
    assert!(!harness.state_mut().request_exit());
    // "Exit": nothing more is asked.
    harness.state_mut().answer_exit(true);
    assert!(harness.state_mut().request_exit());
    harness.state_mut().answer_exit(false);

    // With the confirmation switched off nothing is asked.
    harness
        .state_mut()
        .profile
        .settings
        .confirmations
        .exit_with_queue = false;
    assert_eq!(harness.state().reason_to_stay(), None);
    assert!(harness.state_mut().request_exit());

    // FlashFXP "Tab key switches between file lists": the key goes to the
    // panes and not to the next button or box. (Without the option Tab
    // moves the focus from one control to the next, as everywhere.)
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .tab_switches_lists = true;
    harness.state_mut().active = PaneId::Left;
    harness.run_steps(2);
    for expected in [PaneId::Right, PaneId::Left, PaneId::Right] {
        harness.key_press(egui::Key::Tab);
        harness.run_steps(2);
        assert_eq!(harness.state().active, expected);
    }

    // A quick connection is kept in the history only if the preferences say so.
    let before = harness.state().profile.book.quick_connect.len();
    {
        let app = harness.state_mut();
        app.profile.settings.behaviour.quick_connect_in_history = false;
        app.active = PaneId::Right;
        app.quick_connect = "ftp://someone@127.0.0.1:1/".to_owned();
        app.connect();
    }
    assert_eq!(harness.state().profile.book.quick_connect.len(), before);
    {
        let app = harness.state_mut();
        app.profile.settings.behaviour.quick_connect_in_history = true;
        app.quick_connect = "ftp://someone@127.0.0.1:1/".to_owned();
        app.connect();
    }
    assert_eq!(harness.state().profile.book.quick_connect.len(), before + 1);
}
