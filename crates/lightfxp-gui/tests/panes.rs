// SPDX-License-Identifier: GPL-3.0-or-later

//! What the file panes offer beyond the list itself: the `..` row, hidden
//! files shown or not, a pane connected from its own menu, and the window
//! that says what the program is.
//!
//! Everything runs against folders made for the test and a server started
//! in the test: nothing of the person running it is read or written.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightfxp_config::Store;
use lightfxp_config::choices::ConnectionType;
use lightfxp_config::vault::KdfParameters;
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::Security;
use lightfxp_gui::profile::Profile;
use lightfxp_gui::ui::site_manager::Selection;
use lightfxp_gui::{App, Language};

const QUICK: KdfParameters = KdfParameters {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};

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

fn app_at(folder: &Path) -> App {
    let mut profile = Profile::load(Store::at(folder)).unwrap();
    profile.kdf = QUICK;
    App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        profile,
    )
}

/// Clicks the widget with this label that lies in the left or in the right
/// half of the window: both panes carry the same buttons.
fn click_in_half(harness: &mut Harness<'_, App>, label: &str, left: bool) {
    let middle = 1360.0 / 2.0;
    let node = harness
        .query_all_by_label(label)
        .filter(|node| {
            let rect = node.rect();
            // The buttons of the panes, not the one of the toolbar above them.
            (rect.center().x < middle) == left && rect.center().y > 80.0
        })
        .min_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap_or_else(|| panic!("no `{label}` in that half"));
    node.click();
    harness.run();
}

#[test]
fn the_parent_row_leads_up_and_hidden_files_follow_the_menu() {
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir(local.path().join("sub")).unwrap();
    std::fs::write(local.path().join("sub/inner.txt"), b"inside").unwrap();
    std::fs::write(local.path().join("plain.txt"), b"plain").unwrap();
    std::fs::write(local.path().join(".secret"), b"hidden").unwrap();
    std::fs::create_dir(local.path().join(".cache")).unwrap();

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    // Hidden files are not shown on this computer until asked for.
    wait_until(&mut harness, "the local listing", |app| {
        names(app, PaneId::Left) == ["sub", "plain.txt"]
    });
    harness.run();
    assert!(!harness.state().left.show_hidden);
    // One `..` row: in the pane that shows a folder, not in the empty one.
    assert_eq!(harness.query_all_by_label("..").count(), 1);

    // The menu of a row shows them, and the choice is kept.
    harness.get_by_label("plain.txt").click_secondary();
    harness.run();
    harness.get_by_label("Show hidden files").click();
    wait_until(&mut harness, "the hidden files", |app| {
        names(app, PaneId::Left) == [".cache", "sub", ".secret", "plain.txt"]
    });
    harness.run();
    assert!(harness.state().left.show_hidden);
    assert!(
        harness
            .state()
            .profile
            .settings
            .file_browser
            .show_hidden_local
    );
    let kept = std::fs::read_to_string(data.path().join("settings.toml")).unwrap();
    assert!(kept.contains("show_hidden_local = true"), "{kept}");
    // The lists of sites have a choice of their own, untouched by this one.
    assert!(
        harness
            .state()
            .profile
            .settings
            .file_browser
            .show_hidden_remote
    );

    // And hides them again: from the menu of the `..` row this time.
    harness.get_by_label("..").click_secondary();
    harness.run();
    harness.get_by_label("Show hidden files").click();
    wait_until(&mut harness, "the list without hidden files", |app| {
        names(app, PaneId::Left) == ["sub", "plain.txt"]
    });
    assert!(
        !harness
            .state()
            .profile
            .settings
            .file_browser
            .show_hidden_local
    );

    // The space the rows leave empty has the folder's menu too: an empty
    // folder would otherwise have none.
    let below = egui::pos2(300.0, 400.0);
    harness.hover_at(below);
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: below,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
    assert!(harness.query_by_label("Show hidden files").is_some());
    assert!(harness.query_by_label("Rename").is_none());
    assert!(
        harness.query_by_label("Delete").is_none(),
        "nothing there to delete"
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Show hidden files").is_none());

    // Into the folder, and back out through `..`.
    harness.state_mut().open_row(PaneId::Left, 0);
    wait_until(&mut harness, "the folder", |app| {
        names(app, PaneId::Left) == ["inner.txt"]
    });
    harness.run();
    // A single click on `..` selects nothing and goes nowhere.
    harness.get_by_label("..").click();
    harness.run();
    assert_eq!(names(harness.state(), PaneId::Left), ["inner.txt"]);
    assert!(harness.state().left.selected.is_empty());
    // A double click goes up. The two clicks arrive in one frame: the
    // harness lets a quarter of a second pass at every event it is given,
    // which would make two separate clicks of them.
    let at = harness.get_by_label("..").rect().center();
    harness.hover_at(at);
    harness.run_steps(4);
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    harness.step();
    wait_until(&mut harness, "the folder above", |app| {
        names(app, PaneId::Left) == ["sub", "plain.txt"]
    });
    // The indexes of the rows are still those of the files: the first one
    // is `sub`, whatever is drawn above it.
    harness.get_by_label("plain.txt").click();
    harness.run();
    assert_eq!(
        harness
            .state()
            .left
            .selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [1]
    );
    // The window is sound for a screen reader with the new row in it.
    harness.render().unwrap();
}

#[test]
fn hidden_files_of_a_site_are_shown_unless_turned_off() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.nfo"), b"hello").unwrap();
    std::fs::write(remote.path().join(".message"), b"welcome").unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    // What the site lists is shown, hidden files included.
    wait_until(&mut harness, "the remote listing", |app| {
        names(app, PaneId::Right) == ["incoming", ".message", "readme.nfo"]
    });
    harness.run();
    assert!(harness.state().right.show_hidden);
    // At the top of a site there is nothing above: no `..` on the right.
    // (The left pane shows a folder of this computer, which has one.)
    assert_eq!(harness.state().right.path, "/");
    assert!(!harness.state().right.has_parent());

    harness.state_mut().toggle_hidden(PaneId::Right);
    wait_until(&mut harness, "the listing without hidden files", |app| {
        names(app, PaneId::Right) == ["incoming", "readme.nfo"]
    });
    assert!(
        !harness
            .state()
            .profile
            .settings
            .file_browser
            .show_hidden_remote
    );
    // The lists of this computer have a choice of their own.
    assert!(
        !harness
            .state()
            .profile
            .settings
            .file_browser
            .show_hidden_local
    );

    // In a folder of the site there is a way up.
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the folder", |app| {
        app.right.path == "/incoming"
    });
    assert!(harness.state().right.has_parent());
}

#[test]
fn either_pane_is_connected_from_its_own_menu_and_two_sites_stay_side_by_side() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let beside = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.nfo"), b"hello").unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let mut harness = harness_for(app_at(data.path()));
    {
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        for (name, group) in [("First box", ""), ("Second box", "Archive")] {
            app.site_manager.new_site(&app.i18n);
            {
                let draft = app.site_manager.draft.as_mut().unwrap();
                draft.entry.name = name.to_owned();
                draft.entry.connection = ConnectionType::Ftp;
                draft.addresses = format!("127.0.0.1:{}", address.port());
                draft.entry.user = "tester".to_owned();
                draft.password = "not-a-real-password".to_owned();
                // FlashFXP shows this folder beside the site when it connects.
                draft.entry.local_path = beside.path().display().to_string();
                if !group.is_empty() {
                    draft.entry.group = vec![group.to_owned()];
                }
            }
            assert!(
                app.site_manager.save(&mut app.profile, &app.i18n),
                "{:?}",
                app.site_manager.message
            );
            assert!(matches!(app.site_manager.selection, Selection::Site(_)));
        }
        app.site_manager.open = false;
    }
    harness.run();
    assert_eq!(harness.state().left.security, Security::Local);
    assert_eq!(harness.state().right.security, Security::Offline);

    // The right pane, from its own menu: a site outside any group.
    click_in_half(&mut harness, "Connect", false);
    harness.get_by_label("First box").click();
    wait_until(&mut harness, "the first site on the right", |app| {
        app.right.security == Security::Plain && names(app, PaneId::Right) == ["readme.nfo"]
    });
    assert_eq!(harness.state().right.title, "First box");
    assert_eq!(harness.state().active, PaneId::Right);
    // Its local folder came up beside it, the other pane being local.
    wait_until(&mut harness, "the site's local folder", |app| {
        Path::new(&app.left.path) == beside.path()
    });

    // The left pane, which shows this computer, from its menu: a site in a group.
    click_in_half(&mut harness, "Connect", true);
    harness.get_by_label("Archive").click();
    harness.run();
    harness.get_by_label("Second box").click();
    wait_until(&mut harness, "the second site on the left", |app| {
        app.left.security == Security::Plain && names(app, PaneId::Left) == ["readme.nfo"]
    });
    assert_eq!(harness.state().left.title, "Second box");
    // The first site was not pushed out by the second one's local folder:
    // two sites side by side, which is what a site-to-site transfer needs.
    harness.run_steps(10);
    assert_eq!(harness.state().right.security, Security::Plain);
    assert_eq!(harness.state().right.title, "First box");

    // Back to this computer on the left, the site on the right untouched.
    click_in_half(&mut harness, "Connect", true);
    harness.get_by_label("Files of this computer").click();
    wait_until(&mut harness, "this computer on the left", |app| {
        app.left.security == Security::Local
    });
    assert_eq!(harness.state().right.security, Security::Plain);

    // And the right one closed from its menu.
    click_in_half(&mut harness, "Connect", false);
    // The one in the menu, below the one of the toolbar.
    harness
        .query_all_by_label("Disconnect")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .click();
    wait_until(&mut harness, "the right pane closed", |app| {
        app.right.security == Security::Offline
    });

    // The Site Manager is a click away from there, for the pane it was asked from.
    click_in_half(&mut harness, "Connect", true);
    harness.get_by_label("Site Manager…").click();
    harness.run();
    assert!(harness.state().site_manager.open);
    assert_eq!(harness.state().active, PaneId::Left);
}

#[test]
fn the_about_window_says_what_this_is_who_made_it_and_under_which_licence() {
    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness.run();
    assert!(!harness.state().about_open);

    harness.get_by_label("Help").click();
    harness.run();
    harness.get_by_label("About LightFXP").click();
    harness.run();
    assert!(harness.state().about_open);
    let version = format!("Version {}", env!("CARGO_PKG_VERSION"));
    assert!(harness.query_by_label(&version).is_some(), "{version}");
    assert!(harness.query_by_label_contains("Cesare Vairetti").is_some());
    assert!(
        harness
            .query_by_label_contains("GNU General Public License, version 3")
            .is_some()
    );
    // The logo is there, named for who cannot see it.
    assert!(harness.query_by_label("LightFXP").is_some());

    // In every language and in both themes, sound for a screen reader.
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
        assert!(harness.query_by_label_contains("Cesare Vairetti").is_some());
        assert!(
            harness
                .query_by_label_contains("GNU General Public License")
                .is_some()
        );
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.state_mut().theme = lightfxp_gui::theme::Theme::Light;
    harness.run();
    harness.render().unwrap();

    harness.get_by_label("Close").click();
    harness.run();
    assert!(!harness.state().about_open);
}

#[test]
fn the_enter_key_does_what_the_preferences_say_for_each_kind_of_list() {
    use lightfxp_config::choices::FileAction;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.nfo"), b"hello").unwrap();
    std::fs::create_dir(local.path().join("sub")).unwrap();
    std::fs::write(local.path().join("upload.bin"), vec![2u8; 4096]).unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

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
    wait_until(&mut harness, "both listings", |app| {
        names(app, PaneId::Left) == ["sub", "upload.bin"]
            && names(app, PaneId::Right) == ["readme.nfo"]
    });
    let select = |harness: &mut Harness<'_, App>, pane: PaneId, rows: &[usize]| {
        let app = harness.state_mut();
        app.active = pane;
        let view = if pane == PaneId::Left {
            &mut app.left
        } else {
            &mut app.right
        };
        view.selected = rows.iter().copied().collect();
    };
    let press_enter = |harness: &mut Harness<'_, App>| {
        harness.key_press(egui::Key::Enter);
        harness.run_steps(6);
    };

    // A file of this computer: opening it with its program is what
    // FlashFXP does by default, and that comes with the viewer. Nothing
    // is queued or sent meanwhile.
    select(&mut harness, PaneId::Left, &[1]);
    press_enter(&mut harness);
    assert!(harness.state().queue.is_empty());
    // Told to queue: queued, not started.
    harness.state_mut().profile.settings.actions.enter_local = FileAction::Queue;
    press_enter(&mut harness);
    wait_until(&mut harness, "the file in the queue", |app| {
        app.queue.len() == 1
    });
    assert_eq!(harness.state().queue[0].name, "upload.bin");
    assert!(!remote.path().join("upload.bin").exists());
    harness.state_mut().clear_queue();
    wait_until(&mut harness, "an empty queue", |app| app.queue.is_empty());

    // More than one row selected: Enter means none of them.
    select(&mut harness, PaneId::Left, &[0, 1]);
    press_enter(&mut harness);
    assert!(harness.state().queue.is_empty());
    assert!(
        harness
            .state()
            .left
            .path
            .ends_with(local.path().file_name().unwrap().to_str().unwrap())
    );

    // A file of a site: nothing by default; transferred when told so.
    select(&mut harness, PaneId::Right, &[0]);
    press_enter(&mut harness);
    assert!(harness.state().queue.is_empty());
    harness.state_mut().profile.settings.actions.enter_remote = FileAction::Transfer;
    press_enter(&mut harness);
    wait_until(&mut harness, "the download", |_| {
        std::fs::read(local.path().join("readme.nfo")).is_ok_and(|content| content == b"hello")
    });

    // While a window is asking something, Enter is not for the lists.
    wait_until(&mut harness, "the refreshed local list", |app| {
        names(app, PaneId::Left) == ["sub", "readme.nfo", "upload.bin"]
    });
    select(&mut harness, PaneId::Left, &[0]);
    harness.state_mut().about_open = true;
    press_enter(&mut harness);
    assert!(!harness.state().left.path.ends_with("sub"));
    harness.state_mut().about_open = false;

    // A folder is entered whatever the preferences say about files.
    harness.state_mut().profile.settings.actions.enter_local = FileAction::Nothing;
    press_enter(&mut harness);
    wait_until(&mut harness, "the folder", |app| {
        app.left.path.ends_with("sub")
    });
}

#[test]
fn the_password_of_a_site_is_shown_while_selected_only_if_the_preferences_say_so() {
    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));
    {
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        app.site_manager.new_site(&app.i18n);
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = "The box".to_owned();
        draft.password = "not-a-real-password".to_owned();
        app.site_manager.open = true;
    }
    harness.run();
    let shown = |harness: &Harness<'_, App>| {
        harness
            .query_all_by_label("Password")
            .filter_map(|node| node.value())
            .any(|value| value == "not-a-real-password")
    };
    let focus = |harness: &mut Harness<'_, App>| {
        harness
            .query_all_by_label("Password")
            .max_by(|one, other| one.rect().width().total_cmp(&other.rect().width()))
            .unwrap()
            .focus();
        harness.run_steps(4);
    };

    // Dots, selected or not, as long as the preferences do not say otherwise.
    assert!(!shown(&harness));
    focus(&mut harness);
    assert!(!shown(&harness), "selected, but not asked to reveal");

    // Asked to reveal: readable while the field is selected, and only then.
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .reveal_password = true;
    harness.run_steps(4);
    assert!(shown(&harness), "selected and asked to reveal");
    harness.key_press(egui::Key::Tab);
    harness.run_steps(4);
    assert!(!shown(&harness), "no longer selected");
}
