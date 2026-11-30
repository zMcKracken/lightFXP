// SPDX-License-Identifier: GPL-3.0-or-later

//! The tools of the Tools menu, through the interface, against a server
//! started in the test and folders made for it.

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
use egui_kittest::kittest::Queryable;
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::Security;
use lightfxp_gui::ui::search::SearchAction;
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

fn harness_for(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1360.0, 840.0))
        .build_ui_state(|ui, app: &mut App| app.show(ui), app)
}

fn found(app: &App) -> Vec<String> {
    app.search.as_ref().map_or_else(Vec::new, |window| {
        window
            .hits
            .iter()
            .map(|hit| {
                format!(
                    "{}/{}",
                    String::from_utf8_lossy(&hit.folder).trim_end_matches('/'),
                    String::from_utf8_lossy(&hit.entry.name)
                )
            })
            .collect()
    })
}

fn search_and_wait(harness: &mut Harness<'_, App>) {
    harness.state_mut().search_action(SearchAction::Start);
    wait_until(harness, "the end of the search", |app| {
        app.search
            .as_ref()
            .is_some_and(|window| !window.running && window.ended.is_some())
    });
}

#[test]
fn files_are_found_on_the_site_of_a_pane_gone_to_queued_and_fetched() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(remote.path().join("incoming/Demo/Sample")).unwrap();
    std::fs::write(remote.path().join("top.nfo"), b"top").unwrap();
    std::fs::write(remote.path().join("incoming/Demo/demo.nfo"), b"demo").unwrap();
    std::fs::write(
        remote.path().join("incoming/Demo/demo.r00"),
        vec![7u8; 3000],
    )
    .unwrap();
    std::fs::write(
        remote.path().join("incoming/Demo/Sample/sample.mkv"),
        vec![8u8; 500],
    )
    .unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local pane", |app| {
        app.left.security == Security::Local
    });

    // No pane shows a site: there is nothing to search, and that is said.
    harness.state_mut().open_search();
    assert!(harness.state().search.is_none());
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Connect a panel to a site first")
            .is_some()
    );

    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the site", |app| {
        app.right.security == Security::Plain && app.right.rows.len() == 2
    });

    // From the menu, with the local pane active: the site of the other
    // pane is the one searched, starting where that pane is.
    harness.state_mut().active = PaneId::Left;
    harness.get_by_label("Tools").click();
    harness.run();
    harness.get_by_label("Find Files on Server…").click();
    harness.run();
    {
        let window = harness.state().search.as_ref().expect("the window is open");
        assert_eq!(window.pane, PaneId::Right);
        assert_eq!(window.look_in, "/");
        assert_eq!(window.site, "127.0.0.1");
    }
    // The window draws in every language, sound for a screen reader.
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run();
    harness.render().unwrap();

    // Something typed that cannot be used is said, and nothing is searched.
    harness.state_mut().search.as_mut().unwrap().at_least_kb = "big".to_owned();
    harness.get_by_label("Search").click();
    harness.run();
    assert!(!harness.state().search.as_ref().unwrap().running);
    assert!(harness.query_by_label_contains("whole numbers").is_some());
    harness
        .state_mut()
        .search
        .as_mut()
        .unwrap()
        .at_least_kb
        .clear();

    // By name, everywhere below the top.
    harness.state_mut().search.as_mut().unwrap().name = "*.nfo".to_owned();
    harness.get_by_label("Search").click();
    wait_until(&mut harness, "the end of the search", |app| {
        app.search
            .as_ref()
            .is_some_and(|window| !window.running && window.ended.is_some())
    });
    assert_eq!(
        found(harness.state()),
        ["/top.nfo", "/incoming/Demo/demo.nfo"]
    );
    harness.run();
    assert!(
        harness
            .query_by_label_contains("2 found in 4 folders")
            .is_some()
    );

    // A result is selected with a click, and its folder shown in the pane.
    harness.get_by_label("demo.nfo").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .search
            .as_ref()
            .unwrap()
            .selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [1]
    );
    harness.get_by_label("Go to folder").click();
    wait_until(&mut harness, "the folder of the result", |app| {
        app.right.path == "/incoming/Demo"
    });
    assert_eq!(harness.state().active, PaneId::Right);

    // What is selected is fetched to the folder the other pane shows.
    harness.state_mut().search_action(SearchAction::Transfer);
    wait_until(&mut harness, "the download", |_| {
        std::fs::read(local.path().join("demo.nfo")).is_ok_and(|content| content == b"demo")
    });
    assert!(!local.path().join("top.nfo").exists(), "not selected");
    // A site busy with a transfer cannot be searched: wait for it to be free.
    wait_until(&mut harness, "the end of the transfer", |app| {
        !app.queue_running
    });

    // By size and kind; with nothing selected, everything found is queued.
    {
        let window = harness.state_mut().search.as_mut().unwrap();
        window.name.clear();
        window.at_least_kb = "1".to_owned();
        window.look_in = "/incoming".to_owned();
    }
    search_and_wait(&mut harness);
    assert_eq!(found(harness.state()), ["/incoming/Demo/demo.r00"]);
    {
        let window = harness.state_mut().search.as_mut().unwrap();
        window.at_least_kb.clear();
        window.depth = "2".to_owned();
    }
    search_and_wait(&mut harness);
    // (Within a folder the order is the server's.)
    let mut two_levels = found(harness.state());
    two_levels.sort();
    assert_eq!(
        two_levels,
        [
            "/incoming/Demo",
            "/incoming/Demo/Sample",
            "/incoming/Demo/demo.nfo",
            "/incoming/Demo/demo.r00"
        ],
        "two levels: the folder and the one below it"
    );
    harness.state_mut().search.as_mut().unwrap().name = "*.r00;*.mkv".to_owned();
    harness.state_mut().search.as_mut().unwrap().depth.clear();
    search_and_wait(&mut harness);
    harness.state_mut().search_action(SearchAction::Queue);
    wait_until(&mut harness, "two items in the queue", |app| {
        app.queue.iter().filter(|item| item.state.is_live()).count() == 2
    });
    assert!(
        !local.path().join("demo.r00").exists(),
        "queued, not started"
    );
    harness.state_mut().clear_queue();

    // Stopping ends the search, whatever it had found by then.
    harness.state_mut().search_action(SearchAction::Start);
    harness.state_mut().search_action(SearchAction::Stop);
    wait_until(&mut harness, "the search to stop", |app| {
        app.search.as_ref().is_some_and(|window| !window.running)
    });

    // The window closes with its button, and with the site it was about.
    harness.get_by_label("Close").click();
    harness.run();
    assert!(harness.state().search.is_none());
    harness.state_mut().open_search();
    assert!(harness.state().search.is_some());
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    assert!(harness.state().search.is_none());
}

#[test]
fn the_queue_is_scheduled_shown_as_scheduled_unscheduled_and_started_by_its_schedule() {
    use lightfxp_gui::ui::schedule::{ScheduleAction, written};

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("up.bin"), vec![4u8; 2048]).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    };

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "both panes", |app| {
        app.left.rows.len() == 1 && app.right.security == Security::Plain
    });
    // Something in the queue, not started.
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.left.selected = [0].into();
        app.queue_selection();
    }
    wait_until(&mut harness, "the item in the queue", |app| {
        app.queue.len() == 1
    });

    // The window, from the menu, proposing a start a few minutes from now.
    harness.get_by_label("Tools").click();
    harness.run();
    harness.get_by_label("Schedule…").click();
    harness.run();
    {
        let window = harness.state().schedule_window.as_ref().expect("open");
        assert!(!window.stop && window.on_complete.is_none());
        assert_eq!(window.date, written(now() + 600).0);
    }
    assert!(harness.query_by_label_contains("No schedule").is_some());
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run();
    harness.render().unwrap();

    // Something typed that is not a time: said, nothing scheduled.
    harness.state_mut().schedule_window.as_mut().unwrap().time = "soon".to_owned();
    harness.get_by_label("Schedule").click();
    harness.run();
    assert!(harness.query_by_label_contains("times as HH:MM").is_some());
    assert!(harness.state().scheduled.is_none());
    // A stop that is not after the start.
    // (One reading of the clock for all that follows: a minute may turn.)
    let tomorrow = now() + 86_400;
    {
        let window = harness.state_mut().schedule_window.as_mut().unwrap();
        (window.date, window.time) = written(tomorrow);
        window.stop = true;
        (window.stop_date, window.stop_time) = written(tomorrow - 3600);
    }
    harness.state_mut().schedule_action(ScheduleAction::Set);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("cannot be stopped before it is started")
            .is_some()
    );
    assert!(harness.state().scheduled.is_none());

    // For tomorrow, with a stop two hours later: in force, and shown as
    // such in the window and at the bottom of the main window.
    {
        let window = harness.state_mut().schedule_window.as_mut().unwrap();
        (window.stop_date, window.stop_time) = written(tomorrow + 7200);
    }
    harness.get_by_label("Schedule").click();
    wait_until(&mut harness, "the schedule in force", |app| {
        app.scheduled.is_some()
    });
    harness.run();
    let scheduled = harness.state().scheduled.unwrap();
    assert_eq!(scheduled.start, tomorrow / 60 * 60);
    assert_eq!(scheduled.stop_by, Some((tomorrow + 7200) / 60 * 60));
    assert_eq!(
        harness
            .query_all_by_label_contains("The queue starts on")
            .count(),
        2
    );
    assert!(
        harness
            .query_by_label_contains("and is stopped on")
            .is_some()
    );
    assert!(
        !remote.path().join("up.bin").exists(),
        "nothing moves before its time"
    );

    // Taken back.
    harness.get_by_label("Remove the schedule").click();
    wait_until(&mut harness, "no schedule", |app| app.scheduled.is_none());
    harness.run();
    assert!(
        harness
            .query_by_label_contains("The queue starts on")
            .is_none()
    );

    // For this very minute: the queue starts by itself, and the schedule is spent.
    {
        let window = harness.state_mut().schedule_window.as_mut().unwrap();
        (window.date, window.time) = written(now());
        window.stop = false;
    }
    harness.state_mut().schedule_action(ScheduleAction::Set);
    wait_until(&mut harness, "the upload started by the schedule", |_| {
        std::fs::read(remote.path().join("up.bin")).is_ok_and(|content| content.len() == 2048)
    });
    wait_until(&mut harness, "the schedule spent", |app| {
        app.scheduled.is_none() && !app.queue_running
    });

    harness.get_by_label("Close").click();
    harness.run();
    assert!(harness.state().schedule_window.is_none());
}

#[test]
fn a_file_of_a_site_is_viewed_edited_and_sent_back_as_the_preferences_say() {
    use lightfxp_config::Store;
    use lightfxp_config::choices::{EditOnSave, FileAction};
    use lightfxp_gui::edits::{EditState, Purpose};
    use lightfxp_gui::profile::Profile;
    use lightfxp_gui::ui::edits::EditsAction;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("docs")).unwrap();
    let on_site = remote.path().join("docs/notes.txt");
    std::fs::write(&on_site, "first\n").unwrap();
    std::fs::write(remote.path().join("docs/data.bin"), [0xff, 0x00, 0xfe]).unwrap();
    std::fs::write(local.path().join("mine.txt"), "mine\n").unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let profile = Profile::load(Store::at(data.path())).unwrap();
    let app = App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        profile,
    );
    let mut harness = harness_for(app);
    {
        let app = harness.state_mut();
        let view_edit = &mut app.profile.settings.view_edit;
        view_edit.viewer = "internal".to_owned();
        view_edit.editor = "internal".to_owned();
        view_edit.temporary_folder = work.path().display().to_string();
        app.open_local(PaneId::Left, local.path().to_owned());
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/docs", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the folder on the site", |app| {
        app.right.path == "/docs" && app.right.rows.len() == 2
    });
    let copies = work
        .path()
        .join(format!("lightfxp-edit-{}", std::process::id()));
    let state_of = |app: &App, id: u64| {
        app.edits
            .iter()
            .find(|edit| edit.id == id)
            .map(|edit| edit.state.clone())
    };
    // Writes in the built-in editor and saves, as typing and "Save" do.
    let save = |harness: &mut Harness<'_, App>, text: &str| {
        // The clock of the file system has to tell this save from the last.
        std::thread::sleep(Duration::from_millis(30));
        let window = harness.state_mut().texts.first_mut().expect("an editor");
        window.text = text.to_owned();
        window.unsaved = true;
        harness.run();
        harness.get_by_label("Save").click();
        harness.run();
        assert!(!harness.state().texts[0].unsaved);
    };

    // Looked at, from the menu of the row: fetched, shown, not editable,
    // and the window of the files being edited stays closed.
    harness.get_by_label("notes.txt").click_secondary();
    harness.run();
    // (The entry of the row's menu, below the menu of that name in the bar.)
    harness
        .query_all_by_label("View")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .click();
    wait_until(&mut harness, "the viewer", |app| app.texts.len() == 1);
    {
        let app = harness.state();
        assert_eq!(app.texts[0].text, "first\n");
        assert!(!app.texts[0].editable);
        assert_eq!(app.edits[0].purpose, Purpose::View);
        assert_eq!(app.edits[0].state, EditState::Unchanged);
        assert!(app.edits[0].local.starts_with(&copies));
        assert!(!app.edits_open);
        assert!(app.profile.remembered.edit_history.is_empty());
    }
    harness.run();
    assert!(harness.query_by_label("Read only").is_some());
    harness.state_mut().edits_action(EditsAction::Forget(1));
    assert!(harness.state().texts.is_empty() && harness.state().edits.is_empty());

    // Edited: the window of the files being edited comes up, and the file
    // joins the history, which is kept.
    harness.state_mut().right.selected = [1].into();
    assert_eq!(harness.state().right.rows[1].name, "notes.txt");
    harness
        .state_mut()
        .open_selected(PaneId::Right, Purpose::Edit);
    wait_until(&mut harness, "the editor", |app| app.texts.len() == 1);
    let id = harness.state().edits[0].id;
    {
        let app = harness.state();
        assert!(app.texts[0].editable && app.edits_open);
        assert_eq!(
            app.profile.remembered.edit_history,
            [("127.0.0.1".to_owned(), "/docs/notes.txt".to_owned())]
        );
    }
    let kept = std::fs::read_to_string(data.path().join("remembered.toml")).unwrap();
    assert!(kept.contains("/docs/notes.txt"), "{kept}");
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run();
    harness.render().unwrap();

    // Saved: asked about, as FlashFXP does unless told otherwise. Not now:
    // marked as changed, the site untouched.
    save(&mut harness, "second\n");
    wait_until(&mut harness, "the question about the saved file", |app| {
        app.edit_question() == Some(id)
    });
    harness.run();
    assert!(
        harness
            .query_by_label_contains("notes.txt was saved. Upload it to 127.0.0.1?")
            .is_some()
    );
    harness.get_by_label("Not now").click();
    harness.run();
    assert_eq!(harness.state().edit_question(), None);
    assert_eq!(state_of(harness.state(), id), Some(EditState::Changed));
    harness.run_steps(20);
    assert_eq!(
        harness.state().edit_question(),
        None,
        "not asked again unsaved"
    );
    assert_eq!(std::fs::read_to_string(&on_site).unwrap(), "first\n");
    // Saved again, and sent this time.
    save(&mut harness, "third\n");
    wait_until(&mut harness, "the question again", |app| {
        app.edit_question() == Some(id)
    });
    harness.state_mut().answer_edit_question(true);
    wait_until(&mut harness, "the upload", |app| {
        state_of(app, id) == Some(EditState::Uploaded)
    });
    assert_eq!(std::fs::read_to_string(&on_site).unwrap(), "third\n");

    // Told to upload on save: no question.
    harness.state_mut().profile.settings.view_edit.on_save = EditOnSave::Upload;
    save(&mut harness, "fourth\n");
    wait_until(&mut harness, "the upload by itself", |_| {
        std::fs::read_to_string(&on_site).is_ok_and(|text| text == "fourth\n")
    });
    assert_eq!(harness.state().edit_question(), None);
    wait_until(&mut harness, "the state after it", |app| {
        state_of(app, id) == Some(EditState::Uploaded)
    });

    // Told to do nothing: marked, and sent from the window when asked,
    // with what was on the site kept once under another name.
    {
        let view_edit = &mut harness.state_mut().profile.settings.view_edit;
        view_edit.on_save = EditOnSave::Nothing;
        view_edit.backup_before_upload = true;
    }
    save(&mut harness, "fifth\n");
    wait_until(&mut harness, "the mark", |app| {
        state_of(app, id) == Some(EditState::Changed)
    });
    harness.run_steps(10);
    assert_eq!(harness.state().edit_question(), None);
    assert_eq!(std::fs::read_to_string(&on_site).unwrap(), "fourth\n");
    harness.state_mut().edits_action(EditsAction::Upload(id));
    wait_until(&mut harness, "the upload from the window", |app| {
        state_of(app, id) == Some(EditState::Uploaded)
    });
    assert_eq!(std::fs::read_to_string(&on_site).unwrap(), "fifth\n");
    let backups = || -> Vec<String> {
        std::fs::read_dir(remote.path().join("docs"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("notes.txt.bak-"))
            .collect()
    };
    let first = backups();
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(
        std::fs::read_to_string(remote.path().join("docs").join(&first[0])).unwrap(),
        "fourth\n"
    );
    save(&mut harness, "sixth\n");
    wait_until(&mut harness, "the mark again", |app| {
        state_of(app, id) == Some(EditState::Changed)
    });
    harness.state_mut().edits_action(EditsAction::Upload(id));
    wait_until(&mut harness, "the second upload", |app| {
        state_of(app, id) == Some(EditState::Uploaded)
    });
    assert_eq!(backups(), first, "what was there is set aside once");

    // What is not text is shown, with a word about it, and not editable.
    harness
        .state_mut()
        .open_file(PaneId::Right, b"data.bin", Purpose::Edit);
    wait_until(&mut harness, "the second window", |app| {
        app.texts.len() == 2
    });
    assert!(!harness.state().texts[1].editable);
    harness.run();
    assert!(harness.query_by_label_contains("Not text").is_some());
    let binary = harness.state().edits[1].id;
    harness
        .state_mut()
        .edits_action(EditsAction::Forget(binary));

    // A double click views, when the preferences say so.
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .double_click_remote = FileAction::View;
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the viewer from a double click", |app| {
        app.edits.len() == 2 && app.edits[1].state == EditState::Unchanged
    });
    assert_eq!(harness.state().edits[1].purpose, Purpose::View);
    let viewed = harness.state().edits[1].id;
    harness
        .state_mut()
        .edits_action(EditsAction::Forget(viewed));

    // The pane no longer shows the site: the file cannot go back, and that is said.
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    harness.state_mut().edits_action(EditsAction::Upload(id));
    assert!(
        matches!(state_of(harness.state(), id), Some(EditState::Failed(reason)) if reason.contains("no longer shows 127.0.0.1"))
    );

    // Forgotten: no longer listed, its window closed, its copy removed.
    let copy = harness.state().edits[0].local.clone();
    assert!(copy.is_file());
    harness.state_mut().edits_action(EditsAction::Forget(id));
    assert!(harness.state().edits.is_empty() && harness.state().texts.is_empty());
    assert!(!copy.exists());

    // A file of this computer is edited where it is: nothing to fetch or send.
    harness
        .state_mut()
        .open_file(PaneId::Left, b"mine.txt", Purpose::Edit);
    harness.run();
    assert_eq!(harness.state().texts.len(), 1);
    assert_eq!(harness.state().texts[0].path, local.path().join("mine.txt"));
    assert!(harness.state().edits.is_empty());
    save(&mut harness, "mine, changed\n");
    assert_eq!(
        std::fs::read_to_string(local.path().join("mine.txt")).unwrap(),
        "mine, changed\n"
    );
    harness.state_mut().texts.clear();

    // The folder of the copies does not outlive the run.
    assert!(copies.is_dir());
    drop(harness);
    assert!(!copies.exists());
}

#[cfg(unix)]
#[test]
fn a_program_of_the_preferences_opens_the_file_and_one_that_is_missing_is_said() {
    use std::os::unix::fs::PermissionsExt as _;

    use lightfxp_gui::edits::Purpose;

    let local = tempfile::tempdir().unwrap();
    let tools = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("my notes.txt"), "mine\n").unwrap();
    let seen = tools.path().join("seen.txt");
    let program = tools.path().join("editor.sh");
    std::fs::write(
        &program,
        format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", seen.display()),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local pane", |app| {
        app.left.rows.len() == 1
    });

    harness.state_mut().profile.settings.view_edit.editor =
        format!("{} --line 1", program.display());
    harness
        .state_mut()
        .open_file(PaneId::Left, b"my notes.txt", Purpose::Edit);
    let started = Instant::now();
    let told = loop {
        match std::fs::read_to_string(&seen) {
            Ok(text) if text.lines().count() == 3 => break text,
            _ => {
                assert!(
                    started.elapsed() < Duration::from_secs(10),
                    "the program ran"
                );
                std::thread::sleep(Duration::from_millis(30));
            }
        }
    };
    let file = local.path().join("my notes.txt").display().to_string();
    assert_eq!(
        told.lines().collect::<Vec<_>>(),
        ["--line", "1", file.as_str()]
    );
    assert!(harness.state().texts.is_empty(), "not the built-in window");

    // A viewer that is not there: said at the bottom of the window.
    harness.state_mut().profile.settings.view_edit.viewer =
        tools.path().join("missing").display().to_string();
    harness
        .state_mut()
        .open_file(PaneId::Left, b"my notes.txt", Purpose::View);
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Could not be opened")
            .is_some()
    );
}

#[test]
fn the_space_used_under_a_folder_of_a_site_is_counted_as_a_whole_and_part_by_part() {
    use lightfxp_gui::ui::space::{SpaceAction, Tally};

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(remote.path().join("incoming/Demo/Sample")).unwrap();
    std::fs::create_dir(remote.path().join("incoming/Empty")).unwrap();
    std::fs::write(remote.path().join("incoming/readme.nfo"), vec![1u8; 100]).unwrap();
    std::fs::write(
        remote.path().join("incoming/Demo/demo.r00"),
        vec![2u8; 5000],
    )
    .unwrap();
    std::fs::write(remote.path().join("incoming/Demo/demo.nfo"), vec![3u8; 50]).unwrap();
    std::fs::write(
        remote.path().join("incoming/Demo/Sample/sample.mkv"),
        vec![4u8; 700],
    )
    .unwrap();
    std::fs::write(remote.path().join("outside.bin"), vec![5u8; 9000]).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    // No site: said, no window.
    harness.state_mut().open_space();
    assert!(harness.state().space.is_none());
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the site", |app| {
        app.right.security == Security::Plain && app.right.rows.len() == 2
    });
    let count_and_wait = |harness: &mut Harness<'_, App>| {
        harness.state_mut().space_action(SpaceAction::Start);
        wait_until(harness, "the end of the count", |app| {
            app.space
                .as_ref()
                .is_some_and(|window| !window.running && window.ended.is_some())
        });
    };

    // From the menu, with one folder selected: the count starts there.
    assert_eq!(harness.state().right.rows[0].name, "incoming");
    harness.state_mut().right.selected = [0].into();
    harness.get_by_label("Tools").click();
    harness.run();
    harness.get_by_label("Space Used on Server…").click();
    harness.run();
    assert_eq!(
        harness.state().space.as_ref().expect("open").start_in,
        "/incoming"
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run();
    harness.render().unwrap();

    // Something typed that cannot be used is said, and nothing is counted.
    harness.state_mut().space.as_mut().unwrap().depth = "deep".to_owned();
    harness.get_by_label("Calculate").click();
    harness.run();
    assert!(!harness.state().space.as_ref().unwrap().running);
    assert!(harness.query_by_label_contains("whole numbers").is_some());
    harness.state_mut().space.as_mut().unwrap().depth.clear();

    // Everything under the folder, and nothing beside it.
    harness.get_by_label("Calculate").click();
    wait_until(&mut harness, "the end of the count", |app| {
        app.space
            .as_ref()
            .is_some_and(|window| !window.running && window.ended.is_some())
    });
    {
        let window = harness.state().space.as_ref().unwrap();
        assert_eq!(
            window.total,
            Tally {
                files: 4,
                folders: 3,
                bytes: 5850
            }
        );
        assert_eq!(
            window.heaviest_first(),
            [
                (
                    "Demo",
                    Tally {
                        files: 3,
                        folders: 1,
                        bytes: 5750
                    }
                ),
                (
                    "",
                    Tally {
                        files: 1,
                        folders: 0,
                        bytes: 100
                    }
                ),
                ("Empty", Tally::default()),
            ]
        );
        assert_eq!(window.ended.map(|ended| ended.stopped), Some(false));
    }
    harness.run();
    assert!(
        harness
            .query_by_label_contains("4 files in 3 folders:")
            .is_some()
    );
    assert!(harness.query_by_label("(files in this folder)").is_some());

    // Only so deep: the folder itself, and the count starts afresh.
    harness.state_mut().space.as_mut().unwrap().depth = "1".to_owned();
    count_and_wait(&mut harness);
    assert_eq!(
        harness.state().space.as_ref().unwrap().total,
        Tally {
            files: 1,
            folders: 2,
            bytes: 100
        }
    );

    // The site is looked through for one asker at a time.
    harness.state_mut().open_search();
    harness.state_mut().search.as_mut().unwrap().running = true;
    harness.state_mut().space_action(SpaceAction::Start);
    assert_eq!(
        harness.state().space.as_ref().unwrap().problem,
        Some("search-busy")
    );
    // (A window that says it is searching keeps drawing: a few frames, then.)
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("being searched already")
            .is_some()
    );
    harness.state_mut().search.as_mut().unwrap().running = false;
    harness.state_mut().space.as_mut().unwrap().running = true;
    harness
        .state_mut()
        .search_action(lightfxp_gui::ui::search::SearchAction::Start);
    assert_eq!(
        harness.state().search.as_ref().unwrap().problem,
        Some("search-busy")
    );
    harness.state_mut().space.as_mut().unwrap().running = false;
    harness.state_mut().search = None;

    // Without a folder selected the count starts where the pane is; the
    // window goes with the site it was about.
    harness.state_mut().space_action(SpaceAction::Close);
    assert!(harness.state().space.is_none());
    harness.state_mut().right.selected.clear();
    harness.state_mut().open_space();
    assert_eq!(harness.state().space.as_ref().unwrap().start_in, "/");
    count_and_wait(&mut harness);
    assert_eq!(harness.state().space.as_ref().unwrap().total.bytes, 14_850);
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    assert!(harness.state().space.is_none());
}

#[test]
fn queues_are_saved_by_name_loaded_deleted_and_the_last_one_asked_about_at_the_start() {
    use lightfxp_config::Store;
    use lightfxp_gui::profile::Profile;
    use lightfxp_gui::ui::queue_files::{QueueFilesAction, RestoreAnswer};

    let data = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let to = tempfile::tempdir().unwrap();
    std::fs::write(from.path().join("a.bin"), b"a").unwrap();
    std::fs::write(from.path().join("b.bin"), b"b").unwrap();
    let start = || {
        App::with_profile(
            Language::English,
            Live::start(egui::Context::default()).unwrap(),
            Profile::load(Store::at(data.path())).unwrap(),
        )
    };
    let live_items = |app: &App| app.queue.iter().filter(|item| item.state.is_live()).count();
    let queue_file = data.path().join("queue.toml");
    let night = data.path().join("queues/night.queue.toml");

    {
        let mut harness = harness_for(start());
        assert_eq!(
            harness.state().queue_restore(),
            None,
            "a first run has none"
        );
        // Nothing in the queue: nothing to save, and that is said.
        harness.state_mut().open_save_queue();
        assert!(harness.state().save_queue.is_none());
        harness.run();
        assert!(
            harness
                .query_by_label_contains("The queue is empty")
                .is_some()
        );

        harness
            .state_mut()
            .open_local(PaneId::Left, from.path().to_owned());
        harness
            .state_mut()
            .open_local(PaneId::Right, to.path().to_owned());
        wait_until(&mut harness, "both folders", |app| {
            app.left.rows.len() == 2 && app.right.security == Security::Local
        });
        {
            let app = harness.state_mut();
            app.active = PaneId::Left;
            app.left.selected = [0, 1].into();
            app.queue_selection();
        }
        wait_until(&mut harness, "two items", |app| live_items(app) == 2);

        // Saved under a name; a name that cannot be a file is said.
        harness.state_mut().open_save_queue();
        harness.run();
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.run();
        }
        harness.state_mut().i18n.set_language(Language::English);
        harness.run();
        harness.render().unwrap();
        harness.state_mut().save_queue.as_mut().unwrap().name = "../night".to_owned();
        harness.get_by_label("Save").click();
        harness.run();
        assert!(
            harness
                .query_by_label_contains("A name is made of")
                .is_some()
        );
        assert!(!night.exists());
        harness.state_mut().save_queue.as_mut().unwrap().name = " night ".to_owned();
        harness.get_by_label("Save").click();
        wait_until(&mut harness, "the saved queue", |app| {
            night.is_file()
                && app
                    .log
                    .iter()
                    .any(|line| line.text == "2 items saved as night")
        });
        assert!(harness.state().save_queue.is_none());
        assert!(
            !data.path().join("night.queue.toml").exists(),
            "nowhere but its folder"
        );

        // Emptied, and loaded back from the list of saved queues.
        harness.state_mut().clear_queue();
        wait_until(&mut harness, "an empty queue", |app| live_items(app) == 0);
        harness.state_mut().open_load_queue();
        assert_eq!(
            harness.state().load_queue.as_ref().unwrap().names,
            ["night"]
        );
        harness.run();
        harness.render().unwrap();
        harness.get_by_label("Load").click();
        wait_until(&mut harness, "the loaded queue", |app| live_items(app) == 2);
        assert!(harness.state().load_queue.is_none());

        // Deleting a saved queue is asked about first, unless told not to.
        harness.state_mut().open_load_queue();
        harness
            .state_mut()
            .queue_files_action(QueueFilesAction::Delete("night".to_owned()));
        harness.run();
        assert!(
            harness
                .query_by_label_contains("Delete the saved queue night?")
                .is_some()
        );
        harness
            .state_mut()
            .queue_files_action(QueueFilesAction::ConfirmDelete(false));
        assert!(night.is_file());
        harness
            .state_mut()
            .queue_files_action(QueueFilesAction::Delete("night".to_owned()));
        harness
            .state_mut()
            .queue_files_action(QueueFilesAction::ConfirmDelete(true));
        assert!(!night.exists());
        assert!(
            harness
                .state()
                .load_queue
                .as_ref()
                .unwrap()
                .names
                .is_empty()
        );
        harness.run();
        assert!(harness.query_by_label("No saved queues.").is_some());
        harness
            .state_mut()
            .queue_files_action(QueueFilesAction::CloseLoad);

        // Leaving: with "save on exit" and not "on change", the queue is
        // written before the window may close.
        {
            let app = harness.state_mut();
            app.profile.settings.general.autosave_queue_on_change = false;
            app.profile.settings.general.autosave_queue_on_exit = true;
            app.profile.settings.confirmations.exit_with_queue = false;
            app.profile.save_settings().unwrap();
            app.apply_settings();
        }
        let _ = std::fs::remove_file(&queue_file);
        harness.run_steps(5);
        assert!(!harness.state_mut().leave(), "the queue is saved first");
        wait_until(&mut harness, "the window free to close", |_| {
            queue_file.is_file()
        });
        let started = Instant::now();
        while !harness.state_mut().leave() {
            assert!(started.elapsed() < Duration::from_secs(5));
            harness.step();
        }
    }
    let left_behind = std::fs::read_to_string(&queue_file).unwrap();

    // The next run asks what to do with it. Not now: nothing is put back,
    // and it is still there the time after.
    {
        let mut harness = harness_for(start());
        assert_eq!(harness.state().queue_restore(), Some(2));
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.run();
        }
        harness.state_mut().i18n.set_language(Language::English);
        harness.run();
        harness.render().unwrap();
        assert!(
            harness
                .query_by_label_contains("2 items were left in the queue last time")
                .is_some()
        );
        harness.get_by_label("Not now").click();
        harness.run();
        assert_eq!(harness.state().queue_restore(), None);
        harness.run_steps(10);
        assert_eq!(live_items(harness.state()), 0);
    }
    assert!(queue_file.is_file());

    // Thrown away: asked once more, taken back, then done.
    {
        let mut harness = harness_for(start());
        harness
            .state_mut()
            .answer_queue_restore(RestoreAnswer::Delete);
        assert_eq!(harness.state().queue_restore(), Some(2), "asked once more");
        harness.run();
        assert!(
            harness
                .query_by_label_contains("Delete the queue left from last time?")
                .is_some()
        );
        harness
            .state_mut()
            .answer_queue_restore(RestoreAnswer::Later);
        assert!(queue_file.is_file());
        assert_eq!(
            harness.state().queue_restore(),
            Some(2),
            "back to the question"
        );
        harness
            .state_mut()
            .answer_queue_restore(RestoreAnswer::Delete);
        harness
            .state_mut()
            .answer_queue_restore(RestoreAnswer::Delete);
        assert_eq!(harness.state().queue_restore(), None);
        assert!(!queue_file.exists());
    }

    // Put back when told to.
    std::fs::write(&queue_file, &left_behind).unwrap();
    {
        let mut harness = harness_for(start());
        harness
            .state_mut()
            .answer_queue_restore(RestoreAnswer::Restore);
        wait_until(&mut harness, "the restored queue", |app| {
            live_items(app) == 2
        });
    }
    // Told not to ask: put back at once.
    std::fs::write(&queue_file, &left_behind).unwrap();
    {
        let mut profile = Profile::load(Store::at(data.path())).unwrap();
        profile.settings.general.restore_queue_dialog = false;
        // Neither saved on change nor on exit: the queue of a run is not kept.
        profile.settings.general.autosave_queue_on_exit = false;
        profile.save_settings().unwrap();
        let mut harness = harness_for(start());
        assert_eq!(harness.state().queue_restore(), None);
        wait_until(&mut harness, "the queue put back unasked", |app| {
            live_items(app) == 2
        });
        assert!(queue_file.is_file());
        assert!(harness.state_mut().leave());
        assert!(!queue_file.exists(), "nothing is kept of this run");
    }

    // A profile that lives only in memory has nowhere to keep queues.
    let mut harness = harness_for(App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    ));
    harness.state_mut().open_load_queue();
    assert!(harness.state().load_queue.is_none());
    harness.run();
    assert!(
        harness
            .query_by_label_contains("not kept on disk")
            .is_some()
    );
    assert!(harness.state_mut().leave());
}

#[test]
fn the_window_is_called_after_what_moves_and_the_end_of_a_queue_is_counted_down() {
    use lightfxp_config::choices::OnComplete;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("slow.bin"), vec![7u8; 400_000]).unwrap();
    std::fs::write(local.path().join("small.bin"), vec![8u8; 1000]).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    // What the window is told to be called, frame by frame.
    let titles = |harness: &Harness<'_, App>| -> Vec<String> {
        harness
            .output()
            .viewport_output
            .values()
            .flat_map(|viewport| viewport.commands.iter())
            .filter_map(|command| match command {
                egui::ViewportCommand::Title(title) => Some(title.clone()),
                _ => None,
            })
            .collect()
    };
    let asked_to_focus = |harness: &Harness<'_, App>| {
        harness
            .output()
            .viewport_output
            .values()
            .flat_map(|viewport| viewport.commands.iter())
            .any(|command| matches!(command, egui::ViewportCommand::Focus))
    };
    // Named at the first frame, which building the harness drew; not
    // again while nothing changes.
    harness.step();
    assert!(titles(&harness).is_empty());

    {
        let app = harness.state_mut();
        app.open_local(PaneId::Left, local.path().to_owned());
        // Thirteen seconds' worth of upload for the larger file.
        app.profile.settings.site.upload_limit_kbps = 30;
        app.profile.settings.behaviour.activate_on_connect = true;
        app.apply_settings();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    // "Activate window on connect": asked for when the site opens.
    let started = Instant::now();
    let mut focused = false;
    while harness.state().right.security != Security::Plain || !focused {
        harness.step();
        focused |= asked_to_focus(&harness);
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "connected and focused"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    wait_until(&mut harness, "the local list", |app| {
        app.left.rows.len() == 2
    });

    // Idle: the program's name; the site's first when a screen reader is to be told.
    assert_eq!(harness.state().caption(), "LightFXP");
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .screen_reader_caption = true;
    assert_eq!(harness.state().caption(), "127.0.0.1 - LightFXP");
    harness.state_mut().active = PaneId::Left;
    assert_eq!(
        harness.state().caption(),
        "LightFXP",
        "the local pane has no site"
    );
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .screen_reader_caption = false;

    // While a file moves: the caption of the preferences, written out.
    assert_eq!(harness.state().left.rows[0].name, "slow.bin");
    harness.state_mut().left.selected = [0].into();
    harness.state_mut().transfer_selection();
    wait_until(&mut harness, "the transfer under way", |app| {
        app.queue_running && app.caption().contains("slow.bin")
    });
    let caption = harness.state().caption();
    assert!(caption.starts_with("LightFXP "), "{caption}");
    assert!(caption.contains('%') && caption.contains("/s"), "{caption}");
    harness
        .state_mut()
        .profile
        .settings
        .transfer
        .caption_transfer = "%n to %tsite, %f left".to_owned();
    assert_eq!(harness.state().caption(), "slow.bin to 127.0.0.1, 1 left");
    harness.step();
    assert_eq!(titles(&harness), ["slow.bin to 127.0.0.1, 1 left"]);
    harness.state_mut().abort();
    // Stopped, and the item back to waiting: only then can it be cleared.
    wait_until(&mut harness, "the queue stopped", |app| {
        !app.queue_running
            && app
                .queue
                .iter()
                .all(|item| item.state == lightfxp_gui::model::QueueState::Pending)
    });
    assert_eq!(harness.state().caption(), "LightFXP");
    harness.state_mut().clear_queue();
    wait_until(&mut harness, "an empty queue", |app| {
        !app.queue.iter().any(|item| item.state.is_live())
    });

    // Takes the small file off the site, and lets the pane see that it is
    // gone: a file the pane believes is there would be left alone.
    let forget_small = |harness: &mut Harness<'_, App>| {
        wait_until(harness, "the queue at rest", |app| !app.queue_running);
        std::fs::remove_file(remote.path().join("small.bin")).unwrap();
        harness.state_mut().refresh(PaneId::Right);
        wait_until(harness, "the site without the file", |app| {
            app.right.rows.iter().all(|row| row.name != "small.bin")
        });
    };

    // The queue ends with "quit": counted down first, and stopped by a word.
    {
        let app = harness.state_mut();
        app.profile.settings.site.upload_limit_kbps = 0;
        app.profile.settings.transfer.on_complete = OnComplete::Quit;
        app.apply_settings();
        assert_eq!(app.left.rows[1].name, "small.bin");
        app.left.selected = [1].into();
        app.transfer_selection();
    }
    wait_until(&mut harness, "the countdown", |app| {
        app.pending_completion() == Some(OnComplete::Quit)
    });
    assert!(!harness.state().is_quitting());
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.step();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.step();
    assert!(
        harness
            .query_by_label_contains("Exit the application in")
            .is_some()
    );
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert_eq!(harness.state().pending_completion(), None);
    assert!(!harness.state().is_quitting());

    // Not confirmed, and an ending that is the system's: this run was
    // never told it may act on the system, and says so instead.
    forget_small(&mut harness);
    {
        let app = harness.state_mut();
        app.profile.settings.transfer.on_complete = OnComplete::ShutDown;
        app.profile.settings.transfer.confirm_completion_action = false;
        app.apply_settings();
        app.left.selected = [1].into();
        app.transfer_selection();
    }
    wait_until(&mut harness, "the refusal", |app| {
        app.notice()
            .is_some_and(|notice| notice.contains("not allowed in this run"))
    });
    assert_eq!(harness.state().pending_completion(), None);

    // Confirmed "quit" with "do it now".
    forget_small(&mut harness);
    {
        let app = harness.state_mut();
        app.profile.settings.transfer.on_complete = OnComplete::Quit;
        app.profile.settings.transfer.confirm_completion_action = true;
        app.apply_settings();
        app.left.selected = [1].into();
        app.transfer_selection();
    }
    wait_until(&mut harness, "the countdown again", |app| {
        app.pending_completion() == Some(OnComplete::Quit)
    });
    harness.state_mut().answer_completion(true);
    assert!(harness.state().is_quitting());
}
