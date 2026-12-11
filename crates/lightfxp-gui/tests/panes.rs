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

#[test]
fn queue_items_are_selected_moved_set_aside_shown_and_removed_as_the_preferences_say() {
    use lightfxp_config::choices::QueueDoubleClick;
    use lightfxp_gui::app::QueuePrompt;
    use lightfxp_gui::model::QueueState;
    use lightfxp_gui::ui::queue::{QueueAction, Shift};

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    std::fs::create_dir(local.path().join("a")).unwrap();
    std::fs::write(local.path().join("a/one.bin"), vec![1u8; 2048]).unwrap();
    std::fs::write(local.path().join("two.bin"), vec![2u8; 2048]).unwrap();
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
        names(app, PaneId::Left) == ["a", "two.bin"] && names(app, PaneId::Right) == ["incoming"]
    });
    let ids = |app: &App| app.queue.iter().map(|item| item.id).collect::<Vec<u64>>();
    let queued = |app: &App| {
        app.queue
            .iter()
            .map(|item| item.name.clone())
            .collect::<Vec<String>>()
    };
    let at_the_top = |app: &App| Path::new(&app.left.path) == local.path() && app.right.path == "/";
    let go_to_the_top = |harness: &mut Harness<'_, App>| {
        harness
            .state_mut()
            .open_local(PaneId::Left, local.path().to_owned());
        harness.state_mut().go_to(PaneId::Right, "/");
        wait_until(harness, "both panes at the top", |app| {
            at_the_top(app) && names(app, PaneId::Left) == ["a", "two.bin"]
        });
    };

    // Two items: one from the top folders, one from a folder below on each side.
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.left.selected = [1].into();
        app.queue_selection();
    }
    wait_until(&mut harness, "the first item", |app| app.queue.len() == 1);
    harness.state_mut().open_row(PaneId::Left, 0);
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the folders below", |app| {
        names(app, PaneId::Left) == ["one.bin"] && app.right.path == "/incoming"
    });
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.left.selected = [0].into();
        app.queue_selection();
    }
    wait_until(&mut harness, "the second item", |app| app.queue.len() == 2);
    assert_eq!(queued(harness.state()), ["two.bin", "one.bin"]);
    let (two, one) = (ids(harness.state())[0], ids(harness.state())[1]);
    go_to_the_top(&mut harness);

    // A double click does nothing until the preferences say what.
    harness.state_mut().open_queue_item(one);
    harness.run_steps(10);
    assert!(at_the_top(harness.state()));
    // Both folders: each pane goes to its end of the item.
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .double_click_queue = QueueDoubleClick::OpenBoth;
    harness.state_mut().open_queue_item(one);
    wait_until(&mut harness, "both folders of the item", |app| {
        app.left.path.ends_with("/a") && app.right.path == "/incoming"
    });
    go_to_the_top(&mut harness);
    // One end only, from the preferences and from the menu.
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .double_click_queue = QueueDoubleClick::OpenSource;
    harness.state_mut().open_queue_item(one);
    wait_until(&mut harness, "the source folder", |app| {
        app.left.path.ends_with("/a")
    });
    harness.run_steps(10);
    assert_eq!(harness.state().right.path, "/");
    harness.state_mut().queue_action(QueueAction::Reveal {
        id: one,
        target: true,
    });
    wait_until(&mut harness, "the target folder", |app| {
        app.right.path == "/incoming"
    });

    // A click selects; the menu of a right click moves what is selected.
    // (The row of the queue: the one below the file of the same name.)
    harness
        .query_all_by_label("one.bin")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .click_secondary();
    harness.run();
    assert_eq!(
        harness
            .state()
            .queue_selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [one]
    );
    harness.get_by_label("Move to top").click();
    wait_until(&mut harness, "the new order", |app| {
        queued(app) == ["one.bin", "two.bin"]
    });
    harness
        .state_mut()
        .queue_action(QueueAction::Move(Shift::Bottom));
    wait_until(&mut harness, "the old order", |app| {
        queued(app) == ["two.bin", "one.bin"]
    });
    harness.state_mut().queue_action(QueueAction::Select {
        id: two,
        additive: true,
    });
    assert_eq!(harness.state().queue_selected.len(), 2);
    harness.state_mut().queue_action(QueueAction::Select {
        id: two,
        additive: false,
    });
    assert_eq!(
        harness
            .state()
            .queue_selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [two]
    );

    // Set aside as failed, and given another chance.
    harness.state_mut().queue_action(QueueAction::MarkFailed);
    wait_until(&mut harness, "the item set aside", |app| {
        matches!(app.queue[0].state, QueueState::Failed(_))
    });
    assert_eq!(harness.state().queue[1].state, QueueState::Pending);
    harness.state_mut().queue_action(QueueAction::Reset);
    wait_until(&mut harness, "the item waiting again", |app| {
        app.queue[0].state == QueueState::Pending
    });
    harness.state_mut().queue_action(QueueAction::MarkFailed);
    wait_until(&mut harness, "the item set aside again", |app| {
        matches!(app.queue[0].state, QueueState::Failed(_))
    });
    harness
        .state_mut()
        .queue_action(QueueAction::ResetAllFailed);
    wait_until(&mut harness, "nothing failed", |app| {
        app.queue
            .iter()
            .all(|item| item.state == QueueState::Pending)
    });

    // Removing asks first only if the preferences say so.
    assert!(
        !harness
            .state()
            .profile
            .settings
            .confirmations
            .delete_queue_items
    );
    harness.state_mut().queue_action(QueueAction::Remove);
    assert!(harness.state().queue_prompt().is_none());
    wait_until(&mut harness, "one item left", |app| {
        queued(app) == ["one.bin"]
    });
    assert!(harness.state().queue_selected.is_empty());
    // Nothing selected: nothing to remove, nothing asked.
    harness
        .state_mut()
        .profile
        .settings
        .confirmations
        .delete_queue_items = true;
    harness.state_mut().queue_action(QueueAction::Remove);
    assert!(harness.state().queue_prompt().is_none());
    harness.state_mut().queue_action(QueueAction::Point(one));
    harness.state_mut().queue_action(QueueAction::Remove);
    assert_eq!(
        harness.state().queue_prompt(),
        Some(&QueuePrompt::Remove(vec![one]))
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.render().unwrap();
    harness.state_mut().answer_queue_prompt(false);
    harness.run_steps(10);
    assert_eq!(queued(harness.state()), ["one.bin"]);

    // Emptying the queue asks, as FlashFXP does unless told not to.
    harness.state_mut().queue_action(QueueAction::Clear);
    assert_eq!(harness.state().queue_prompt(), Some(&QueuePrompt::Clear));
    harness.run();
    harness
        .get_by_label("Remove everything from the queue?")
        .hover();
    harness
        .query_all_by_label("Clear Queue")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .click();
    wait_until(&mut harness, "an empty queue", |app| app.queue.is_empty());
    assert!(harness.state().queue_prompt().is_none());
    // An empty queue is not asked about.
    harness.state_mut().queue_action(QueueAction::Clear);
    assert!(harness.state().queue_prompt().is_none());
    // Nothing was ever sent to the site.
    assert!(!remote.path().join("two.bin").exists());
    assert!(!remote.path().join("incoming/one.bin").exists());
}

#[test]
fn the_next_run_starts_in_the_last_folder_and_on_the_last_site_if_the_preferences_say_so() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let downloads = tempfile::tempdir().unwrap();
    let worked_in = tempfile::tempdir().unwrap();
    std::fs::write(downloads.path().join("in-downloads.txt"), b"1").unwrap();
    std::fs::write(worked_in.path().join("worked-here.txt"), b"2").unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());
    let selected = |app: &App| match &app.site_manager.selection {
        Selection::Site(id) => app.profile.book.site(id).map(|site| site.name.clone()),
        _ => None,
    };

    // The first run: nothing to remember, so the download folder it is.
    let second = {
        let mut app = app_at(data.path());
        app.profile.settings.general.default_download_folder =
            downloads.path().display().to_string();
        app.profile.save_settings().unwrap();
        drop(app);
        let mut harness = harness_for(app_at(data.path()));
        wait_until(&mut harness, "the download folder", |app| {
            names(app, PaneId::Left) == ["in-downloads.txt"]
        });
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        let mut ids = Vec::new();
        for name in ["First box", "Second box"] {
            app.site_manager.new_site(&app.i18n);
            {
                let draft = app.site_manager.draft.as_mut().unwrap();
                draft.entry.name = name.to_owned();
                draft.entry.connection = ConnectionType::Ftp;
                draft.addresses = format!("127.0.0.1:{}", address.port());
                draft.entry.user = "tester".to_owned();
                draft.password = "not-a-real-password".to_owned();
            }
            assert!(app.site_manager.save(&mut app.profile, &app.i18n));
            let Selection::Site(id) = app.site_manager.selection.clone() else {
                panic!("a site should be selected");
            };
            ids.push(id);
        }
        // Work somewhere else, on the second site.
        app.open_local(PaneId::Left, worked_in.path().to_owned());
        app.connect_site(PaneId::Right, &ids[1]);
        wait_until(&mut harness, "the other folder and the site", |app| {
            names(app, PaneId::Left) == ["worked-here.txt"] && app.right.security == Security::Plain
        });
        ids.remove(1)
    };
    let kept = std::fs::read_to_string(data.path().join("remembered.toml")).unwrap();
    assert!(kept.contains(&second), "{kept}");
    assert!(
        !kept.contains("not-a-real-password"),
        "nothing secret is remembered there"
    );

    // The next run starts where that one was, and the Site Manager opens
    // on the site used last, not on the first of the list.
    {
        let mut harness = harness_for(app_at(data.path()));
        wait_until(&mut harness, "the folder worked in", |app| {
            names(app, PaneId::Left) == ["worked-here.txt"]
        });
        harness.state_mut().site_manager.open = true;
        harness.run();
        assert_eq!(selected(harness.state()).as_deref(), Some("Second box"));
    }

    // Told not to: the download folder, and the first site of the list.
    {
        let mut app = app_at(data.path());
        app.profile.settings.general.use_last_working_folder = false;
        app.profile.settings.behaviour.remember_last_site = false;
        app.profile.save_settings().unwrap();
        drop(app);
        let mut harness = harness_for(app_at(data.path()));
        wait_until(&mut harness, "the download folder again", |app| {
            names(app, PaneId::Left) == ["in-downloads.txt"]
        });
        harness.state_mut().site_manager.open = true;
        harness.run();
        assert_eq!(selected(harness.state()).as_deref(), Some("First box"));
    }

    // A folder that is gone, a site that was deleted, a file that is not
    // what it should be: the run starts as a first run would.
    std::fs::write(
        data.path().join("remembered.toml"),
        "last_site = \"gone\"\nlocal_folder = \"/no/such/folder/anywhere\"\n",
    )
    .unwrap();
    for broken in [false, true] {
        if broken {
            std::fs::write(data.path().join("remembered.toml"), b"\xff\xfe not toml [").unwrap();
        }
        let mut app = app_at(data.path());
        app.profile.settings.general.use_last_working_folder = true;
        app.profile.settings.behaviour.remember_last_site = true;
        app.profile.save_settings().unwrap();
        drop(app);
        let mut harness = harness_for(app_at(data.path()));
        wait_until(&mut harness, "the download folder once more", |app| {
            names(app, PaneId::Left) == ["in-downloads.txt"]
        });
        harness.state_mut().site_manager.open = true;
        harness.run();
        assert_eq!(selected(harness.state()).as_deref(), Some("First box"));
    }
}

#[test]
fn the_address_of_a_file_on_a_site_is_copied_with_the_sites_web_mapping_if_it_has_one() {
    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("www")).unwrap();
    std::fs::write(remote.path().join("www/logo 1.png"), b"png").unwrap();
    std::fs::write(remote.path().join("readme.nfo"), b"hello").unwrap();
    std::fs::write(local.path().join("mine.txt"), b"mine").unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());
    let port = address.port();

    let mut harness = harness_for(app_at(data.path()));
    {
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        app.site_manager.new_site(&app.i18n);
        {
            let draft = app.site_manager.draft.as_mut().unwrap();
            draft.entry.name = "Web box".to_owned();
            draft.entry.connection = ConnectionType::Ftp;
            draft.addresses = format!("127.0.0.1:{port}");
            draft.entry.user = "tester".to_owned();
            draft.password = "not-a-real-password".to_owned();
            draft.entry.options.http_url = Some("https://www.example.net/".to_owned());
            draft.entry.options.http_root_path = Some("/www".to_owned());
        }
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));
        let Selection::Site(id) = app.site_manager.selection.clone() else {
            panic!("a site should be selected");
        };
        app.open_local(PaneId::Left, local.path().to_owned());
        app.connect_site(PaneId::Right, &id);
    }
    wait_until(&mut harness, "both listings", |app| {
        names(app, PaneId::Left) == ["mine.txt"]
            && names(app, PaneId::Right) == ["www", "readme.nfo"]
    });

    // The web root itself is the web address; outside it, the address on
    // the site, without who logs in.
    harness.state_mut().right.selected = [0, 1].into();
    assert_eq!(
        harness.state().selection_urls(PaneId::Right),
        [
            "https://www.example.net".to_owned(),
            format!("ftp://127.0.0.1:{port}/readme.nfo")
        ]
    );
    // A file of this computer has no address to give, and no such entry in its menu.
    harness.state_mut().left.selected = [0].into();
    assert!(harness.state().selection_urls(PaneId::Left).is_empty());
    harness.get_by_label("mine.txt").click_secondary();
    harness.run();
    assert!(harness.query_by_label("Copy URL").is_none());
    harness.key_press(egui::Key::Escape);
    harness.run();

    // Under the web root: the web address, from the menu, on the clipboard.
    harness.state_mut().open_row(PaneId::Right, 0);
    wait_until(&mut harness, "the web folder", |app| {
        names(app, PaneId::Right) == ["logo 1.png"]
    });
    harness.run();
    harness.get_by_label("logo 1.png").click_secondary();
    harness.run();
    harness.get_by_label("Copy URL").click();
    harness.step();
    let copied: Vec<String> = harness
        .output()
        .platform_output
        .commands
        .iter()
        .filter_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, ["https://www.example.net/logo%201.png"]);

    // Disconnected, there is nothing to give an address to.
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    assert!(harness.state().selection_urls(PaneId::Right).is_empty());
}

#[test]
fn the_panes_the_queue_and_the_log_are_laid_out_as_the_preferences_say() {
    use lightfxp_config::choices::{Orientation, VerticalPosition};

    let mut harness = harness_for(App::demo(Language::English));
    // Where the widget of that name is. The titles of the panes are also
    // written, smaller, in the rows of the queue: the tallest is the title.
    let place = |harness: &Harness<'_, App>, label: &str| {
        harness
            .query_all_by_label(label)
            .map(|node| node.rect())
            .max_by(|one, other| one.height().total_cmp(&other.height()))
            .unwrap_or_else(|| panic!("nothing called {label} on screen"))
    };
    let settle = |harness: &mut Harness<'_, App>| harness.run_steps(6);
    settle(&mut harness);

    // As FlashFXP starts: the panes side by side, the queue and the log
    // under them, side by side too.
    let (one, two, log) = (
        place(&harness, "glftpd-one"),
        place(&harness, "glftpd-two"),
        place(&harness, "Status"),
    );
    assert!((one.top() - two.top()).abs() < 2.0 && one.left() + 200.0 < two.left());
    assert!(log.top() > one.top() + 200.0, "the lower part is below");
    assert!(log.left() > 500.0, "the log beside the queue");

    // The panes one above the other.
    harness.state_mut().profile.settings.interface.panes = Orientation::Vertical;
    settle(&mut harness);
    let (one, two) = (place(&harness, "glftpd-one"), place(&harness, "glftpd-two"));
    assert!((one.left() - two.left()).abs() < 2.0, "{one:?} {two:?}");
    assert!(one.top() + 100.0 < two.top(), "{one:?} {two:?}");

    // The queue and the log above the panes.
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .queue_position = VerticalPosition::Top;
    settle(&mut harness);
    let (one, log) = (place(&harness, "glftpd-one"), place(&harness, "Status"));
    assert!(log.top() + 100.0 < one.top(), "{log:?} {one:?}");

    // The log under the queue instead of beside it.
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .queue_and_status = Orientation::Vertical;
    settle(&mut harness);
    let log = place(&harness, "Status");
    assert!(log.left() < 200.0, "{log:?}");

    // Grid lines, and the name alone marked when selected: drawn in
    // every arrangement without anything falling over.
    {
        let browser = &mut harness.state_mut().profile.settings.file_browser;
        browser.grid_lines = true;
        browser.full_row_select = false;
    }
    for (panes, position) in [
        (Orientation::Horizontal, VerticalPosition::Bottom),
        (Orientation::Vertical, VerticalPosition::Top),
    ] {
        let interface = &mut harness.state_mut().profile.settings.interface;
        interface.panes = panes;
        interface.queue_position = position;
        settle(&mut harness);
        harness.render().unwrap();
    }
    // The selection is still the same rows, however it is drawn.
    assert_eq!(
        harness
            .state()
            .left
            .selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [5, 6, 7]
    );
}

#[test]
fn fonts_columns_and_the_total_of_the_selection_follow_the_preferences() {
    let mut harness = harness_for(App::demo(Language::English));
    let height = |harness: &Harness<'_, App>, label: &str| {
        harness
            .query_all_by_label(label)
            .map(|node| node.rect().height())
            .fold(0.0_f32, f32::max)
    };
    harness.run_steps(6);

    // What is selected is counted and weighed under the list: three
    // parts of ninety megabytes in the pane on the left.
    assert!(harness.query_by_label_contains("3 selected").is_some());
    assert!(harness.query_by_label_contains("270").is_some());
    harness.state_mut().left.selected.clear();
    harness.run_steps(3);
    assert!(harness.query_by_label_contains("selected ·").is_none());
    harness.state_mut().left.selected = [5].into();

    // "Fonts: File Listing" makes the names of the lists larger, and
    // nothing else; "Fonts: Application" makes everything larger.
    // (A menu keeps its height whatever is written in it: its width tells.)
    let width = |harness: &Harness<'_, App>, label: &str| {
        harness
            .query_all_by_label(label)
            .map(|node| node.rect().width())
            .fold(0.0_f32, f32::max)
    };
    let (name, menu, log) = (
        height(&harness, "Proof"),
        width(&harness, "Tools"),
        height(&harness, "[R] SSCN ON"),
    );
    assert!(name > 0.0 && menu > 0.0 && log > 0.0);
    harness.state_mut().profile.settings.fonts.file_list = "Tahoma, 20".to_owned();
    harness.run_steps(6);
    assert!(height(&harness, "Proof") > name + 4.0);
    assert!((width(&harness, "Tools") - menu).abs() < 0.5);
    assert!((height(&harness, "[R] SSCN ON") - log).abs() < 0.5);
    harness.state_mut().profile.settings.fonts.status = "18".to_owned();
    harness.run_steps(6);
    assert!(height(&harness, "[R] SSCN ON") > log + 3.0);
    harness.state_mut().profile.settings.fonts.application = "Segoe UI, 17".to_owned();
    harness.run_steps(6);
    assert!(width(&harness, "Tools") > menu + 3.0);
    // Taken back: as it was.
    {
        let fonts = &mut harness.state_mut().profile.settings.fonts;
        fonts.application.clear();
        fonts.file_list.clear();
        fonts.status.clear();
        fonts.queue = "16".to_owned();
    }
    harness.run_steps(6);
    assert!((width(&harness, "Tools") - menu).abs() < 0.5);
    assert!((height(&harness, "Proof") - name).abs() < 0.5);

    // Columns that keep the width they were given, in the lists and in
    // the queue: drawn in every language without anything falling over.
    {
        let browser = &mut harness.state_mut().profile.settings.file_browser;
        browser.autosize_file_columns = false;
        browser.autosize_queue_columns = false;
    }
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
    }
    harness.render().unwrap();
}

#[test]
fn the_transfer_graph_is_shown_where_the_preferences_say_and_reads_when_they_say() {
    use lightfxp_config::choices::{GraphGrid, GraphMonitor, GraphPosition, GraphScale, GraphType};
    use lightfxp_gui::graph::Moment;

    let mut harness = harness_for(App::demo(Language::English));
    harness.run_steps(4);
    let graph = |harness: &Harness<'_, App>| {
        harness
            .query_by_label_contains("Top of the graph")
            .map(|node| node.rect())
    };
    assert!(graph(&harness).is_none(), "not shown until asked for");
    assert_eq!(harness.state().speed_graph.readings().len(), 0);

    // From the View menu: shown at the bottom, as wide as the window.
    harness.get_by_label("View").click();
    harness.run_steps(3);
    harness.get_by_label("Transfer Graph").click();
    harness.run_steps(4);
    assert!(harness.state().profile.settings.interface.show_graph);
    let bottom = graph(&harness).expect("the graph is on screen");
    assert!(bottom.width() > 1200.0, "{bottom:?}");
    // The demonstration has no queue running: "only during transfer"
    // reads nothing; "continuously" does, and reads the speed shown.
    assert_eq!(harness.state().speed_graph.readings().len(), 0);
    assert_eq!(
        harness.state().speed_moment(),
        Moment {
            speed: 11_534_336,
            transferring: false,
            connected: true
        }
    );
    {
        let app = harness.state_mut();
        app.profile.settings.graph.monitor = GraphMonitor::Continuously;
        for speed in [0, 2_000_000, 9_000_000, 4_000_000, 11_534_336] {
            app.speed_graph.read(
                GraphMonitor::Continuously,
                Moment {
                    speed,
                    transferring: true,
                    connected: true,
                },
            );
        }
    }
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("Speed now: 11.0 MB/s")
            .is_some()
    );

    // Under the status window, and under the queue.
    let status = harness
        .query_all_by_label("Status")
        .map(|node| node.rect())
        .next()
        .unwrap();
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .graph_position = GraphPosition::UnderStatus;
    harness.run_steps(4);
    let under_status = graph(&harness).unwrap();
    assert!(
        under_status.left() >= status.left() - 20.0,
        "{under_status:?} {status:?}"
    );
    assert!(under_status.top() > status.top() && under_status.width() < 800.0);
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .graph_position = GraphPosition::UnderQueue;
    harness.run_steps(4);
    let under_queue = graph(&harness).unwrap();
    assert!(
        under_queue.right() <= status.left() + 20.0,
        "{under_queue:?} {status:?}"
    );
    // With the queue put away there is nothing to be under: at the bottom.
    harness.state_mut().profile.settings.interface.show_queue = false;
    harness.run_steps(4);
    assert!(graph(&harness).unwrap().width() > 1200.0);
    harness.state_mut().profile.settings.interface.show_queue = true;

    // Every kind, grid and scale, with colours of its own and in every
    // language, is drawn without anything falling over.
    {
        let settings = &mut harness.state_mut().profile.settings.graph;
        settings.colour_transfer = "#ff8800".to_owned();
        settings.colour_text = "#ffffff".to_owned();
        settings.colour_grid = "#335577".to_owned();
        settings.colour_border = "#88aacc".to_owned();
        settings.colour_graph_background = "#001122".to_owned();
        settings.colour_background = "#000000".to_owned();
        settings.maximum_kbps = 100_000;
        settings.no_hint = true;
    }
    harness.state_mut().profile.settings.fonts.graph = "13".to_owned();
    for (kind, grid, scale) in [
        (GraphType::Solid, GraphGrid::Dotted, GraphScale::Left),
        (GraphType::Line, GraphGrid::Solid, GraphScale::Right),
        (GraphType::ThreeD, GraphGrid::None, GraphScale::Both),
        (GraphType::Solid, GraphGrid::None, GraphScale::None),
    ] {
        let settings = &mut harness.state_mut().profile.settings.graph;
        (settings.kind, settings.grid, settings.scale) = (kind, grid, scale);
        harness.run_steps(3);
        harness.render().unwrap();
    }
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    // A value chosen for the top of the graph is the one told.
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("Top of the graph: 11.9 MB/s")
            .is_some(),
        "100 mbps is 12.5 million bytes a second"
    );
}

#[test]
fn what_is_dragged_between_the_panes_or_dropped_from_outside_goes_as_the_preferences_say() {
    use lightfxp_config::choices::{FileAction, LocalDrop};

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let here = tempfile::tempdir().unwrap();
    let there = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let remote = tempfile::tempdir().unwrap();
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        std::fs::write(here.path().join(name), name.as_bytes()).unwrap();
    }
    std::fs::write(outside.path().join("dropped.bin"), b"dropped").unwrap();
    std::fs::write(outside.path().join("queued.bin"), b"queued").unwrap();
    let address = start_server(&server_runtime, remote.path().to_owned());

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = harness_for(app);
    harness
        .state_mut()
        .open_local(PaneId::Left, here.path().to_owned());
    harness
        .state_mut()
        .open_local(PaneId::Right, there.path().to_owned());
    wait_until(&mut harness, "both folders", |app| {
        names(app, PaneId::Left).len() == 4 && app.right.security == Security::Local
    });
    harness.run();
    let live_items = |app: &App| app.queue.iter().filter(|item| item.state.is_live()).count();

    // With the pointer: a row is taken, carried over the other pane and
    // let go there. Between two folders of this computer that moves it.
    let from = harness.get_by_label("a.txt").rect().center();
    let over_the_other = egui::pos2(1000.0, 300.0);
    harness.hover_at(from);
    harness.drag_at(from);
    harness.hover_at(from + egui::vec2(30.0, 10.0));
    harness.hover_at(over_the_other);
    harness.run_steps(3);
    assert_eq!(
        harness
            .state()
            .left
            .selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [0],
        "the row taken is what is dragged"
    );
    harness.drop_at(over_the_other);
    wait_until(&mut harness, "the file moved", |_| {
        there.path().join("a.txt").is_file() && !here.path().join("a.txt").exists()
    });
    wait_until(&mut harness, "the queue at rest", |app| !app.queue_running);

    // Let go over the pane it came from: nothing happens.
    wait_until(&mut harness, "the list after the move", |app| {
        names(app, PaneId::Left) == ["b.txt", "c.txt", "d.txt"]
    });
    harness.run();
    let from = harness.get_by_label("b.txt").rect().center();
    harness.hover_at(from);
    harness.drag_at(from);
    harness.hover_at(from + egui::vec2(30.0, 40.0));
    harness.drop_at(from + egui::vec2(30.0, 40.0));
    harness.run_steps(6);
    assert_eq!(live_items(harness.state()), 0);
    assert!(here.path().join("b.txt").is_file() && !there.path().join("b.txt").exists());

    // Told to copy: it is there, and still here.
    harness.state_mut().profile.settings.actions.local_to_local = LocalDrop::Copy;
    harness.state_mut().left.selected = [0].into();
    harness
        .state_mut()
        .dropped_between(PaneId::Left, PaneId::Right);
    wait_until(&mut harness, "the copy", |_| {
        there.path().join("b.txt").is_file()
    });
    assert!(here.path().join("b.txt").is_file());
    wait_until(&mut harness, "the queue at rest", |app| !app.queue_running);

    // The other pane on a site: transferred, queued or left alone as
    // "Drag Drop" says.
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
        app.password = "not-a-real-password".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "the site", |app| {
        app.right.security == Security::Plain
    });
    assert_eq!(
        names(harness.state(), PaneId::Left),
        ["b.txt", "c.txt", "d.txt"]
    );
    harness.state_mut().left.selected = [1].into();
    harness
        .state_mut()
        .dropped_between(PaneId::Left, PaneId::Right);
    wait_until(&mut harness, "the upload", |_| {
        std::fs::read(remote.path().join("c.txt")).is_ok_and(|content| content == b"c.txt")
    });
    wait_until(&mut harness, "the queue at rest", |app| !app.queue_running);
    harness.state_mut().clear_queue();
    harness.state_mut().profile.settings.actions.drag_drop = FileAction::Nothing;
    harness.state_mut().left.selected = [2].into();
    harness
        .state_mut()
        .dropped_between(PaneId::Left, PaneId::Right);
    harness.run_steps(10);
    assert_eq!(live_items(harness.state()), 0);
    harness.state_mut().profile.settings.actions.drag_drop = FileAction::Queue;
    harness
        .state_mut()
        .dropped_between(PaneId::Left, PaneId::Right);
    wait_until(&mut harness, "one item queued", |app| live_items(app) == 1);
    harness.run_steps(10);
    assert!(!remote.path().join("d.txt").exists(), "queued, not started");
    harness.state_mut().clear_queue();
    wait_until(&mut harness, "an empty queue", |app| live_items(app) == 0);

    // Dropped on a pane from the system's file manager: uploaded to the
    // site that pane shows, or queued for it, as the preferences say.
    harness
        .state_mut()
        .files_dropped(PaneId::Right, vec![outside.path().join("dropped.bin")]);
    wait_until(&mut harness, "the dropped file on the site", |_| {
        std::fs::read(remote.path().join("dropped.bin")).is_ok_and(|content| content == b"dropped")
    });
    assert_eq!(harness.state().active, PaneId::Right);
    wait_until(&mut harness, "the queue at rest", |app| !app.queue_running);
    harness.state_mut().clear_queue();
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .drag_from_system = FileAction::Queue;
    harness
        .state_mut()
        .files_dropped(PaneId::Right, vec![outside.path().join("queued.bin")]);
    wait_until(&mut harness, "the dropped file queued", |app| {
        live_items(app) == 1
    });
    harness.run_steps(10);
    assert!(!remote.path().join("queued.bin").exists());
    // On the pane of this computer it is copied into the folder shown.
    harness.state_mut().clear_queue();
    wait_until(&mut harness, "an empty queue", |app| live_items(app) == 0);
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .drag_from_system = FileAction::Transfer;
    harness
        .state_mut()
        .files_dropped(PaneId::Left, vec![outside.path().join("queued.bin")]);
    wait_until(&mut harness, "the copy into the local folder", |_| {
        here.path().join("queued.bin").is_file()
    });
    // A pane that shows nothing takes nothing.
    wait_until(&mut harness, "the queue at rest", |app| !app.queue_running);
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    harness.state_mut().clear_queue();
    harness
        .state_mut()
        .files_dropped(PaneId::Right, vec![outside.path().join("dropped.bin")]);
    harness.state_mut().left.selected = [0].into();
    harness
        .state_mut()
        .dropped_between(PaneId::Left, PaneId::Right);
    harness.run_steps(10);
    assert_eq!(live_items(harness.state()), 0);
}

#[test]
fn a_resumed_transfer_shows_what_was_already_there() {
    use lightfxp_gui::model::QueueState;

    let mut harness = harness_for(App::demo(Language::English));
    {
        let app = harness.state_mut();
        app.profile.settings.colours.progress_existing = "#888888".to_owned();
        app.profile.settings.colours.progress_new = "#00cc66".to_owned();
        let moving = app
            .queue
            .iter_mut()
            .find(|item| matches!(item.state, QueueState::Active { .. }))
            .expect("the demonstration has a transfer under way");
        moving.state = QueueState::Active {
            progress: 0.62,
            existing: 0.25,
            bytes_per_second: 11_534_336,
        };
    }
    // Drawn with and without the colour for what was there, and with a
    // part that is more than the whole or less than nothing.
    for existing in [0.25, 0.0, 1.5, -1.0] {
        for colour in ["#888888", ""] {
            let app = harness.state_mut();
            colour.clone_into(&mut app.profile.settings.colours.progress_existing);
            for item in &mut app.queue {
                if let QueueState::Active {
                    existing: shown, ..
                } = &mut item.state
                {
                    *shown = existing;
                }
            }
            harness.run_steps(2);
            harness.render().unwrap();
        }
    }
    assert!(harness.query_by_label_contains("62%").is_some());
}

#[test]
fn the_icon_the_views_of_the_log_and_the_style_of_the_lists_follow_the_preferences() {
    use lightfxp_config::choices::ListStyle;
    use lightfxp_gui::icon::Activity;
    use lightfxp_gui::model::LogView;

    let mut harness = harness_for(App::demo(Language::English));
    harness.run_steps(4);
    let icon_given = |harness: &Harness<'_, App>| {
        harness
            .output()
            .viewport_output
            .values()
            .flat_map(|viewport| viewport.commands.iter())
            .filter(|command| matches!(command, egui::ViewportCommand::Icon(Some(_))))
            .count()
    };

    // The icon says what the program is doing, and is given again only
    // when that changes, or when it is told to stay as it is.
    assert_eq!(harness.state().activity(), Activity::Connected);
    harness.step();
    assert_eq!(icon_given(&harness), 0, "nothing changed");
    harness.state_mut().queue_running = true;
    assert_eq!(harness.state().activity(), Activity::Transferring);
    harness.step();
    assert_eq!(icon_given(&harness), 1);
    harness.step();
    assert_eq!(icon_given(&harness), 0);
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .single_colour_icon = true;
    harness.step();
    assert_eq!(icon_given(&harness), 1, "back to the plain icon");
    harness.state_mut().queue_running = false;
    harness.step();
    assert_eq!(
        icon_given(&harness),
        0,
        "which says nothing of what goes on"
    );

    // The status window: the session, or what went wrong and what was
    // said about the queue.
    assert_eq!(harness.state().log_view, LogView::Session);
    assert!(harness.query_by_label("[R] SSCN ON").is_some());
    harness.get_by_label("Transfers and errors").click();
    harness.run_steps(3);
    assert_eq!(harness.state().log_view, LogView::Transfers);
    assert!(harness.query_by_label("[R] SSCN ON").is_none());
    assert!(
        harness
            .query_by_label_contains("removed from the queue")
            .is_some()
    );
    assert!(harness.query_by_label_contains("553 X-DUPE").is_some());
    // (The one of the status window, below the menu of that name.)
    harness
        .query_all_by_label("Session")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .click();
    harness.run_steps(3);
    assert!(harness.query_by_label("[R] SSCN ON").is_some());

    // The lists: every column, or the names alone; with large icons,
    // rows further apart.
    let headers = |harness: &Harness<'_, App>| harness.query_all_by_label("Permissions").count();
    let gap = |harness: &Harness<'_, App>| {
        let top = |label: &str| {
            harness
                .query_all_by_label(label)
                .map(|node| node.rect().top())
                .fold(f32::MAX, f32::min)
        };
        top("Proof") - top("Sample")
    };
    assert_eq!(headers(&harness), 2, "one for each pane");
    let usual = gap(&harness);
    harness.state_mut().profile.settings.interface.list_style = ListStyle::List;
    harness.run_steps(4);
    assert_eq!(headers(&harness), 0);
    assert!((gap(&harness) - usual).abs() < 0.5);
    // (The queue has a "Proof" of its own, further down.)
    assert!(
        harness.query_all_by_label("Proof").count() >= 1,
        "the names stay"
    );
    harness.state_mut().profile.settings.interface.list_style = ListStyle::LargeIcons;
    harness.run_steps(4);
    assert!(gap(&harness) > usual + 8.0);
    harness.render().unwrap();
    // The selection is the same rows whatever the style.
    assert_eq!(
        harness
            .state()
            .left
            .selected
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [5, 6, 7]
    );
}

#[test]
fn the_program_starts_on_the_transfer_view_of_the_log_and_cuts_long_menus_if_told_to() {
    use lightfxp_config::choices::LoginType;
    use lightfxp_gui::model::LogView;

    let data = tempfile::tempdir().unwrap();
    {
        let mut app = app_at(data.path());
        app.profile.settings.behaviour.start_with_transfer_status = true;
        app.profile.settings.interface.break_menu_at = 2;
        app.profile.save_settings().unwrap();
        for name in ["One", "Two", "Three", "Four", "Five"] {
            app.site_manager.new_site(&app.i18n);
            {
                let draft = app.site_manager.draft.as_mut().unwrap();
                draft.entry.name = name.to_owned();
                draft.entry.connection = ConnectionType::Ftp;
                draft.entry.login = LoginType::Anonymous;
                draft.addresses = "127.0.0.1:1".to_owned();
            }
            assert!(
                app.site_manager.save(&mut app.profile, &app.i18n),
                "{:?}",
                app.site_manager.message
            );
        }
    }
    let mut harness = harness_for(app_at(data.path()));
    harness.run_steps(4);
    assert_eq!(harness.state().log_view, LogView::Transfers);

    // Five sites, two to a part of the menu: two shown, the rest under
    // "More", and under the "More" of that.
    click_in_half(&mut harness, "Connect", false);
    assert!(harness.query_by_label("One").is_some() && harness.query_by_label("Two").is_some());
    assert!(harness.query_by_label("Three").is_none());
    harness.get_by_label("More").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Three").is_some() && harness.query_by_label("Four").is_some());
    assert!(harness.query_by_label("Five").is_none());
    assert_eq!(harness.query_all_by_label("More").count(), 2);
}

/// Clicks the leftmost widget with this label, `times` in one frame (the
/// harness lets a quarter of a second pass at every event it is given,
/// which would make separate clicks of them): with the tree beside the
/// list, that is the one in the tree.
fn click_leftmost(harness: &mut Harness<'_, App>, label: &str, times: usize) {
    let at = harness
        .query_all_by_label(label)
        .min_by(|one, other| one.rect().left().total_cmp(&other.rect().left()))
        .unwrap_or_else(|| panic!("nothing labelled {label:?}"))
        .rect()
        .center();
    harness.hover_at(at);
    harness.run_steps(4);
    for _ in 0..times {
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
}

#[test]
fn the_folder_tree_shows_the_way_to_where_a_pane_is_and_goes_where_it_is_told() {
    use lightfxp_config::choices::Orientation;

    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(local.path().join("alpha/deep")).unwrap();
    std::fs::create_dir_all(local.path().join("beta/inner")).unwrap();
    std::fs::write(local.path().join("plain.txt"), b"plain").unwrap();
    let shown = local
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let count = |harness: &Harness<'_, App>, label: &str| harness.query_all_by_label(label).count();
    let lefts = |harness: &Harness<'_, App>, label: &str| {
        let mut lefts: Vec<f32> = harness
            .query_all_by_label(label)
            .map(|node| node.rect().left())
            .collect();
        lefts.sort_by(f32::total_cmp);
        lefts
    };

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local listing", |app| {
        names(app, PaneId::Left) == ["alpha", "beta", "plain.txt"]
    });
    harness.run();
    // Not shown until asked for.
    assert_eq!(count(&harness, "alpha"), 1, "the list alone");
    assert_eq!(count(&harness, &shown), 0);
    let list_alone = lefts(&harness, "plain.txt")[0];

    // From the View menu, and kept.
    harness.get_by_label("View").click();
    harness.run_steps(3);
    harness.get_by_label("Left Folder Tree").click();
    harness.run_steps(4);
    assert!(harness.state().profile.settings.interface.show_left_tree);
    let kept = std::fs::read_to_string(data.path().join("settings.toml")).unwrap();
    assert!(kept.contains("show_left_tree = true"), "{kept}");
    // The way down to the folder shown, which keeps its branches to itself.
    assert_eq!(count(&harness, &shown), 1);
    assert_eq!(count(&harness, "alpha"), 1);
    // The tree is beside the list, which moved over to make room.
    assert!(lefts(&harness, "plain.txt")[0] > list_alone + 60.0);

    // The triangle brings the branches out, and puts them away.
    harness
        .get_by_label(&format!("Show the folders in {shown}"))
        .click();
    harness.run_steps(3);
    assert_eq!(count(&harness, "alpha"), 2, "in the tree and in the list");
    assert_eq!(count(&harness, "plain.txt"), 1, "files are not in the tree");
    let (in_tree, in_list) = (lefts(&harness, "alpha")[0], lefts(&harness, "alpha")[1]);
    assert!(in_tree + 60.0 < in_list, "{in_tree} {in_list}");
    harness
        .get_by_label(&format!("Hide the folders in {shown}"))
        .click();
    harness.run_steps(3);
    assert_eq!(count(&harness, "alpha"), 1);
    harness
        .get_by_label(&format!("Show the folders in {shown}"))
        .click();
    harness.run_steps(3);

    // A click on a folder of the tree goes there. Without "Auto expand
    // folders" what is in it shows in the list alone.
    click_leftmost(&mut harness, "alpha", 1);
    wait_until(&mut harness, "the folder chosen in the tree", |app| {
        names(app, PaneId::Left) == ["deep"]
    });
    harness.run();
    assert_eq!(
        harness.state().left.path,
        local.path().join("alpha").to_string_lossy()
    );
    assert_eq!(count(&harness, "deep"), 1);
    assert_eq!(
        count(&harness, "beta"),
        1,
        "the folders beside it stay in sight"
    );

    // With it, the folder gone to opens.
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .tree_auto_expand = true;
    click_leftmost(&mut harness, "beta", 1);
    wait_until(&mut harness, "the second folder", |app| {
        names(app, PaneId::Left) == ["inner"]
    });
    harness.run();
    assert_eq!(count(&harness, "inner"), 2);

    // "Double click to change folder": one click picks, and goes nowhere.
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .tree_double_click = true;
    click_leftmost(&mut harness, "alpha", 1);
    harness.run_steps(6);
    std::thread::sleep(Duration::from_millis(150));
    harness.run_steps(4);
    assert_eq!(names(harness.state(), PaneId::Left), ["inner"]);
    assert_eq!(
        harness.state().left.tree.picked.as_deref(),
        Some(&*local.path().join("alpha").to_string_lossy())
    );
    // Two do.
    click_leftmost(&mut harness, "alpha", 2);
    wait_until(&mut harness, "the folder double clicked", |app| {
        names(app, PaneId::Left) == ["deep"]
    });
    harness.run();
    assert_eq!(harness.state().left.tree.picked, None);
    assert_eq!(count(&harness, "deep"), 2, "opened, as the preferences say");

    // "Layout: Folder Tree": above the list instead of beside it.
    assert!(lefts(&harness, "deep")[1] > list_alone + 60.0);
    harness.state_mut().profile.settings.interface.folder_tree = Orientation::Vertical;
    harness.run_steps(5);
    assert_eq!(count(&harness, "deep"), 2);
    // The list has the whole width of the pane again.
    let list_row = harness
        .query_all_by_label("deep")
        .max_by(|one, other| one.rect().top().total_cmp(&other.rect().top()))
        .unwrap()
        .rect();
    assert!((list_row.left() - list_alone).abs() < 2.0, "{list_row:?}");

    // A pane that shows nothing has no tree, asked for or not; and every
    // language has the words.
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .show_right_tree = true;
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
        harness.render().unwrap();
    }
    assert_eq!(count(&harness, "deep"), 2);
}

#[test]
fn the_address_of_a_file_copied_on_this_computer_is_queued_or_transferred() {
    use lightfxp_gui::model::LogKind;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(remote.path().join("pub")).unwrap();
    std::fs::create_dir_all(remote.path().join("deep/er")).unwrap();
    std::fs::write(remote.path().join("pub/file.bin"), b"the file").unwrap();
    std::fs::write(remote.path().join("pub/other.bin"), b"the other").unwrap();
    std::fs::write(remote.path().join("deep/more.bin"), b"more").unwrap();
    let port = start_server(&server_runtime, remote.path().to_owned()).port();
    let at = |path: &str| format!("ftp://127.0.0.1:{port}{path}");
    let logins = |app: &App| {
        app.log
            .iter()
            .filter(|line| line.kind == LogKind::Command && line.text.starts_with("USER "))
            .count()
    };

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local listing", |app| {
        app.left.path == local.path().to_string_lossy()
    });
    // On unless the preferences say otherwise; nothing reads the clipboard
    // until something feeds the monitor, which this test does by hand.
    assert!(harness.state().clipboard_on);
    let mut feed = harness.state_mut().watch_clipboard();
    assert!(feed.wanted());

    // What was copied before the program looked is left alone.
    assert!(!feed.seen(Some(&at("/pub/other.bin"))));
    harness.run_steps(4);
    assert_eq!(harness.state().right.security, Security::Offline);
    assert!(harness.state().queue.is_empty());

    // A copy: the pane that shows nothing connects, goes to the folder,
    // and the file is queued towards the other pane. Nothing starts.
    assert!(feed.seen(Some(&at("/pub/file.bin"))));
    wait_until(&mut harness, "the copied file in the queue", |app| {
        app.queue.len() == 1
    });
    harness.run_steps(6);
    {
        let app = harness.state();
        assert_eq!(app.right.security, Security::Plain);
        assert_eq!(app.right.path, "/pub");
        assert_eq!(names(app, PaneId::Right), ["file.bin", "other.bin"]);
        assert_eq!(app.right.selected.iter().copied().collect::<Vec<_>>(), [0]);
        assert_eq!(app.queue[0].name, "file.bin");
        assert_eq!(
            app.notice(),
            Some("Copied address: file.bin added to the queue")
        );
        assert_eq!(logins(app), 1);
    }
    assert!(
        !local.path().join("file.bin").exists(),
        "queued, not started"
    );

    // Another address of the same site: the pane goes there as it is.
    assert!(feed.seen(Some(&at("/deep/more.bin"))));
    wait_until(&mut harness, "the second copied file", |app| {
        app.queue.len() == 2 && app.right.path == "/deep"
    });
    assert_eq!(logins(harness.state()), 1, "no second connection");

    // An address that ends at a folder shows it, and queues nothing.
    assert!(feed.seen(Some(&at("/deep/er/"))));
    wait_until(&mut harness, "the copied folder", |app| {
        app.right.path == "/deep/er"
    });
    harness.run_steps(4);
    assert_eq!(harness.state().queue.len(), 2);

    // A file that is not there is said to be missing.
    assert!(feed.seen(Some(&at("/pub/gone.bin"))));
    wait_until(&mut harness, "the missing file", |app| {
        app.notice() == Some("Copied address: gone.bin is not there")
    });
    assert_eq!(harness.state().queue.len(), 2);

    // "Auto Transfer": the file comes over at once.
    harness
        .state_mut()
        .profile
        .settings
        .actions
        .clipboard_auto_transfer = true;
    assert!(feed.seen(Some(&at("/pub/other.bin"))));
    wait_until(&mut harness, "the file transferred by itself", |_| {
        std::fs::read(local.path().join("other.bin")).is_ok_and(|bytes| bytes == b"the other")
    });

    // Off from the Tools menu, and remembered: the clipboard is no longer
    // to be read, and nothing is taken up.
    harness.get_by_label("Tools").click();
    harness.run_steps(3);
    harness.get_by_label("URL Clipboard Monitor").click();
    harness.run_steps(4);
    assert!(!harness.state().clipboard_on);
    assert!(!feed.wanted());
    feed.rest();
    let kept = std::fs::read_to_string(data.path().join("remembered.toml")).unwrap();
    assert!(kept.contains("clipboard_monitor = false"), "{kept}");
    let queued = harness.state().queue.len();
    harness.state_mut().address_copied("not an address");
    harness.run_steps(4);
    assert_eq!(harness.state().queue.len(), queued);

    // "Use previous setting": the next run starts as this one was left.
    {
        use lightfxp_config::choices::ClipboardMonitor;
        let mut again = Profile::load(Store::at(data.path())).unwrap();
        assert_eq!(again.remembered.clipboard_monitor, Some(false));
        again.settings.actions.clipboard_monitor = ClipboardMonitor::Previous;
        again.kdf = QUICK;
        let app = App::with_profile(
            Language::English,
            Live::start(egui::Context::default()).unwrap(),
            again,
        );
        assert!(!app.clipboard_on);
    }

    // Both panes on a site, and the address on a third: asked first. A
    // password in the address is not shown.
    harness.state_mut().set_clipboard_monitor(true);
    harness.run_steps(3);
    assert!(feed.wanted());
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.quick_connect = at("/pub");
        app.connect();
    }
    wait_until(&mut harness, "a site on the left as well", |app| {
        app.left.security == Security::Plain && app.left.path == "/pub"
    });
    let elsewhere = format!("ftp://someone:hunter2@localhost:{port}/deep/more.bin");
    assert!(!feed.seen(Some("x")));
    assert!(feed.seen(Some(&elsewhere)));
    harness.run_steps(4);
    assert!(harness.state().clipboard_question.is_some());
    assert_eq!(harness.state().right.path, "/pub", "nothing done yet");
    assert!(
        harness
            .query_by_label_contains(&format!("ftp://someone@localhost:{port}/deep/more.bin"))
            .is_some()
    );
    assert!(harness.query_by_label_contains("hunter2").is_none());
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
        harness.render().unwrap();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(3);
    harness.get_by_label("Ignore").click();
    harness.run_steps(4);
    assert!(harness.state().clipboard_question.is_none());
    assert_eq!(harness.state().right.title, "127.0.0.1");

    // Asked again, and told to go ahead: the right pane leaves its site.
    harness.state_mut().address_copied(&elsewhere);
    harness.run_steps(4);
    harness.get_by_label("Connect the right pane").click();
    wait_until(
        &mut harness,
        "the right pane on the address copied",
        |app| {
            app.right.title == "localhost"
                && app.right.path == "/deep"
                && app
                    .queue
                    .iter()
                    .any(|item| item.name == "more.bin" && item.source == "localhost")
        },
    );
    assert!(
        harness
            .state()
            .log
            .iter()
            .all(|line| !line.text.contains("hunter2")),
        "the password is never written in the log"
    );
}

#[test]
fn a_folder_of_this_computer_shows_its_weight_while_it_waits_in_the_queue() {
    let data = tempfile::tempdir().unwrap();
    let from = tempfile::tempdir().unwrap();
    let to = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(from.path().join("release/sub")).unwrap();
    std::fs::write(from.path().join("release/a.bin"), vec![0u8; 2_000_000]).unwrap();
    std::fs::write(from.path().join("release/sub/b.bin"), vec![0u8; 500_000]).unwrap();

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, from.path().to_owned());
    harness
        .state_mut()
        .open_local(PaneId::Right, to.path().to_owned());
    wait_until(&mut harness, "both folders", |app| {
        names(app, PaneId::Left) == ["release"] && app.right.security == Security::Local
    });
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.left.selected = [0].into();
        app.queue_selection();
    }
    // `DirSizeWorker`: worked out aside, it arrives after the item.
    wait_until(&mut harness, "the weight of the folder", |app| {
        app.queue.len() == 1 && app.queue[0].size == Some(2_500_000)
    });
    harness.run();
    assert!(harness.state().queue[0].folder);
    assert!(
        harness.query_by_label_contains("2.38 MB").is_some(),
        "shown in the queue"
    );
    assert!(!to.path().join("release").exists(), "nothing started");
}

/// A bin for the test: the thing is put aside under another name.
fn bin_beside(path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::rename(path, path.with_file_name(format!("binned-{name}")))
        .map_err(|error| error.to_string())
}

#[test]
fn what_is_deleted_on_this_computer_goes_to_the_bin_and_the_question_says_so() {
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("a.txt"), b"a").unwrap();
    std::fs::write(local.path().join("b.txt"), b"b").unwrap();
    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local listing", |app| {
        names(app, PaneId::Left) == ["a.txt", "b.txt"]
    });
    let ask = |harness: &mut Harness<'_, App>, row: usize| {
        let app = harness.state_mut();
        app.left.selected = [row].into();
        app.ask_delete(PaneId::Left);
        harness.run_steps(3);
    };
    let confirm = |harness: &mut Harness<'_, App>| {
        harness
            .get_by_role_and_label(egui::accesskit::Role::Button, "Delete")
            .click();
    };

    // A run that was given no bin (every test) deletes for good, and says so.
    ask(&mut harness, 0);
    assert!(harness.query_by_label_contains("go to the bin").is_none());
    assert!(
        harness
            .query_by_label_contains("deleted with everything in them")
            .is_some()
    );
    confirm(&mut harness);
    wait_until(&mut harness, "the file gone", |app| {
        names(app, PaneId::Left) == ["b.txt"]
    });
    assert_eq!(std::fs::read_dir(local.path()).unwrap().count(), 1);

    // With a bin, as the real program has: said in the question, in
    // every language, and done.
    harness.state_mut().use_bin(bin_beside);
    ask(&mut harness, 0);
    assert!(harness.query_by_label_contains("go to the bin").is_some());
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
        harness.render().unwrap();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(3);
    confirm(&mut harness);
    wait_until(&mut harness, "the file in the bin", |app| {
        names(app, PaneId::Left) == ["binned-b.txt"]
    });
    assert_eq!(
        std::fs::read(local.path().join("binned-b.txt")).unwrap(),
        b"b"
    );

    // The preference off: for good again.
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .delete_to_bin = false;
    harness.state_mut().apply_settings();
    ask(&mut harness, 0);
    assert!(harness.query_by_label_contains("go to the bin").is_none());
    confirm(&mut harness);
    wait_until(&mut harness, "nothing left", |app| {
        names(app, PaneId::Left).is_empty()
    });
    assert_eq!(std::fs::read_dir(local.path()).unwrap().count(), 0);
}

#[test]
fn the_things_that_happen_make_the_sound_the_preferences_give_them() {
    use lightfxp_engine::service::{Event, ItemState};
    use lightfxp_gui::sounds::Sound;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("file.bin"), b"the file").unwrap();
    let port = start_server(&server_runtime, remote.path().to_owned()).port();

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    wait_until(&mut harness, "the local listing", |app| {
        app.left.path == local.path().to_string_lossy()
    });
    // A file for every event, named after it. Nothing is played here: the
    // test holds the end the real program gives to its player.
    {
        let sounds = &mut harness.state_mut().profile.settings.sounds;
        sounds.connect = "connect.wav".to_owned();
        sounds.disconnect = "disconnect.wav".to_owned();
        sounds.connection_lost = "lost.wav".to_owned();
        sounds.queue_complete = "complete.wav".to_owned();
        sounds.error = "error.wav".to_owned();
        sounds.file_exists = "exists.wav".to_owned();
        sounds.keep_alive_sent = "alive.wav".to_owned();
        sounds.transfer_error = "failed.wav".to_owned();
        sounds.schedule_start = "start.wav".to_owned();
        sounds.schedule_end = "end.wav".to_owned();
        sounds.search_completed = "search.wav".to_owned();
        sounds.space_calculated = "space.wav".to_owned();
        sounds.edit_uploaded = "edit.wav".to_owned();
    }
    let due = harness.state_mut().sound_events();
    let heard = |due: &std::sync::mpsc::Receiver<PathBuf>| {
        due.try_iter()
            .map(|file| file.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let connect = |harness: &mut Harness<'_, App>, port: u16| {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://127.0.0.1:{port}/");
        app.connect();
    };

    // "Enable Sound Events" off: a connection is made in silence.
    connect(&mut harness, port);
    wait_until(&mut harness, "the site", |app| {
        names(app, PaneId::Right) == ["file.bin"]
    });
    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed", |app| {
        app.right.security == Security::Offline
    });
    assert!(heard(&due).is_empty());

    // On: connecting, a queue that completes, an error, disconnecting.
    harness.state_mut().profile.settings.sounds.enabled = true;
    connect(&mut harness, port);
    wait_until(&mut harness, "the site again", |app| {
        names(app, PaneId::Right) == ["file.bin"]
    });
    assert_eq!(heard(&due), ["connect.wav"]);

    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.right.selected = [0].into();
        app.transfer_selection();
    }
    wait_until(&mut harness, "the file here", |_| {
        std::fs::read(local.path().join("file.bin")).is_ok_and(|bytes| bytes == b"the file")
    });
    wait_until(&mut harness, "the queue at its end", |app| {
        app.queue
            .iter()
            .all(|item| !matches!(item.state, lightfxp_gui::model::QueueState::Active { .. }))
            && app
                .notice()
                .is_none_or(|notice| !notice.contains("Transferring"))
    });
    harness.run_steps(6);
    assert_eq!(heard(&due), ["complete.wav"]);

    harness.state_mut().go_to(PaneId::Right, "/no/such/folder");
    wait_until(&mut harness, "the refusal", |app| app.notice().is_some());
    harness.run_steps(4);
    assert_eq!(heard(&due), ["error.wav"]);

    harness.state_mut().disconnect(PaneId::Right);
    wait_until(&mut harness, "the pane closed again", |app| {
        app.right.security == Security::Offline
    });
    assert_eq!(heard(&due), ["disconnect.wav"]);

    // A site that cannot be reached is an error, not a disconnection: the
    // pane never was on it.
    let nobody = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = nobody.local_addr().unwrap().port();
    drop(nobody);
    harness.state_mut().profile.settings.site.retry_count = 0;
    harness.state_mut().apply_settings();
    connect(&mut harness, dead);
    wait_until(&mut harness, "the failure", |app| {
        app.notice().is_some() && app.activity() == lightfxp_gui::icon::Activity::Offline
    });
    harness.run_steps(6);
    let after_failure = heard(&due);
    assert!(
        after_failure.contains(&"error.wav".to_owned()),
        "{after_failure:?}"
    );
    assert!(
        !after_failure.contains(&"disconnect.wav".to_owned())
            && !after_failure.contains(&"connect.wav".to_owned()),
        "{after_failure:?}"
    );

    // The rest by the event itself: each has the sound FlashFXP names.
    let app = harness.state();
    let pane = PaneId::Right;
    for (event, sound) in [
        (Event::ConnectionLost { pane }, Sound::ConnectionLost),
        (Event::KeptAlive { pane }, Sound::KeepAliveSent),
        (Event::ScheduleStarted, Sound::ScheduleStart),
        (Event::ScheduleStopped, Sound::ScheduleEnd),
        (
            Event::ItemState {
                id: 1,
                state: ItemState::Failed("no".to_owned()),
            },
            Sound::TransferError,
        ),
        (
            Event::SearchEnded {
                pane,
                folders: 3,
                found: 1,
                unreadable: 0,
                stopped: false,
            },
            Sound::SearchCompleted,
        ),
    ] {
        assert_eq!(app.sound_of(&event), Some(sound), "{event:?}");
    }
    // What is ordinary makes none: an item that is done, a search that
    // was stopped, a pane closing that showed no site.
    for event in [
        Event::ItemState {
            id: 1,
            state: ItemState::Done,
        },
        Event::SearchEnded {
            pane,
            folders: 3,
            found: 1,
            unreadable: 0,
            stopped: true,
        },
        Event::PaneClosed { pane },
        Event::QueueRunning(true),
    ] {
        assert_eq!(app.sound_of(&event), None, "{event:?}");
    }
}

/// A tray for the test: what the icon was made to look like is kept, and
/// the test says what was asked of it.
#[derive(Clone, Default)]
struct FakeTray {
    looks: std::sync::Arc<std::sync::Mutex<Vec<Option<lightfxp_gui::tray::Look>>>>,
    asks: std::sync::Arc<std::sync::Mutex<Vec<lightfxp_gui::tray::Asked>>>,
    /// Whether the desktop has lost its tray.
    gone: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Whether the system can put windows away and says when one is
    /// minimised.
    told: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl lightfxp_gui::tray::Driver for FakeTray {
    fn puts_windows_away(&self) -> bool {
        self.told.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn available(&mut self) -> bool {
        !self.gone.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn show(&mut self, look: Option<&lightfxp_gui::tray::Look>) {
        self.looks.lock().unwrap().push(look.cloned());
    }
    fn asked(&mut self) -> Option<lightfxp_gui::tray::Asked> {
        let mut asks = self.asks.lock().unwrap();
        (!asks.is_empty()).then(|| asks.remove(0))
    }
}

#[test]
fn the_window_goes_to_the_tray_and_comes_back_as_the_preferences_and_the_icon_say() {
    use lightfxp_gui::tray::Asked;

    let tray = FakeTray::default();
    let mut harness = harness_for(App::demo(Language::English));
    harness.state_mut().use_tray(Box::new(tray.clone()));
    let commands = |harness: &Harness<'_, App>| {
        harness
            .output()
            .viewport_output
            .values()
            .flat_map(|viewport| viewport.commands.iter().cloned())
            .collect::<Vec<_>>()
    };
    let last_look = |tray: &FakeTray| tray.looks.lock().unwrap().last().cloned().flatten();
    let told = tray.told.clone();
    let minimized = |harness: &mut Harness<'_, App>, state: Option<bool>| {
        // A system that cannot say still reports "not minimised".
        told.store(state.is_some(), std::sync::atomic::Ordering::SeqCst);
        harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .minimized = Some(state.unwrap_or(false));
    };

    // The preference off: no icon, whatever is asked of one.
    harness.run_steps(3);
    tray.asks.lock().unwrap().push(Asked::Show);
    harness.run_steps(3);
    assert!(tray.looks.lock().unwrap().is_empty());
    assert!(!harness.state().in_tray());

    // On, where windows cannot be put away (Wayland): the icon is there
    // all the time, with the program's name under the pointer.
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .minimize_to_tray = true;
    minimized(&mut harness, None);
    harness.run_steps(3);
    let look = last_look(&tray).expect("an icon");
    assert_eq!(look.tooltip, "LightFXP");
    assert_eq!(look.show, "Show LightFXP");
    assert_eq!(look.quit, "Exit");
    assert_eq!(
        tray.looks.lock().unwrap().len(),
        1,
        "shown once, not every frame"
    );

    // "Extended taskbar tray tooltip window": what is going on as well.
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .extended_tray_tooltip = true;
    harness.run_steps(3);
    let tooltip = last_look(&tray).unwrap().tooltip;
    assert!(tooltip.starts_with("LightFXP\n"), "{tooltip}");
    assert!(
        tooltip.contains("demo.project-lfxp.r03") && tooltip.contains("11.0 MB/s"),
        "{tooltip}"
    );
    assert!(tooltip.contains("9 items"), "{tooltip}");

    // A click on the icon brings the window to the front, and never puts
    // it away: there it could not be.
    tray.asks.lock().unwrap().push(Asked::Show);
    harness.step();
    assert!(!harness.state().in_tray());
    let front = commands(&harness);
    assert!(front.contains(&egui::ViewportCommand::Focus), "{front:?}");
    assert!(
        !front.contains(&egui::ViewportCommand::Visible(false)),
        "{front:?}"
    );

    // Where the system can: the icon is there only while the window is
    // away, and minimising is what puts it away.
    minimized(&mut harness, Some(false));
    harness.run_steps(3);
    assert_eq!(tray.looks.lock().unwrap().last(), Some(&None), "taken away");
    minimized(&mut harness, Some(true));
    harness.step();
    assert!(harness.state().in_tray());
    assert!(commands(&harness).contains(&egui::ViewportCommand::Visible(false)));
    assert!(last_look(&tray).is_some());
    harness.run_steps(3);
    assert!(harness.state().in_tray(), "it stays away");
    // In another language the icon speaks it.
    harness.state_mut().i18n.set_language(Language::Italian);
    harness.run_steps(2);
    assert_eq!(last_look(&tray).unwrap().show, "Mostra LightFXP");
    harness.state_mut().i18n.set_language(Language::English);
    // A click on the icon brings it back, in front.
    tray.asks.lock().unwrap().push(Asked::Show);
    harness.step();
    assert!(!harness.state().in_tray());
    let back = commands(&harness);
    assert!(
        back.contains(&egui::ViewportCommand::Visible(true))
            && back.contains(&egui::ViewportCommand::Minimized(false))
            && back.contains(&egui::ViewportCommand::Focus),
        "{back:?}"
    );
    // The system still says "minimised" for a moment: not away again.
    harness.step();
    assert!(!harness.state().in_tray());
    minimized(&mut harness, Some(false));
    harness.run_steps(2);

    // "Exit" in the icon's menu while the window is away: the window back
    // first, then the way out everybody takes, which may have to ask.
    minimized(&mut harness, Some(true));
    harness.step();
    assert!(harness.state().in_tray());
    tray.asks.lock().unwrap().push(Asked::Quit);
    harness.step();
    assert!(!harness.state().in_tray());
    let leaving = commands(&harness);
    assert!(
        leaving.contains(&egui::ViewportCommand::Visible(true))
            && leaving.contains(&egui::ViewportCommand::Close),
        "{leaving:?}"
    );
    minimized(&mut harness, Some(false));
    harness.run_steps(2);

    // The preference turned off while the window is away: back it comes,
    // and the icon goes.
    minimized(&mut harness, Some(true));
    harness.step();
    assert!(harness.state().in_tray());
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .minimize_to_tray = false;
    harness.step();
    assert!(!harness.state().in_tray());
    assert!(commands(&harness).contains(&egui::ViewportCommand::Visible(true)));
    assert_eq!(tray.looks.lock().unwrap().last(), Some(&None));
    minimized(&mut harness, Some(false));
    harness.run_steps(2);

    // A desktop whose tray goes away while the window is in it: the
    // window comes back, and stays while there is no tray to go to.
    harness
        .state_mut()
        .profile
        .settings
        .behaviour
        .minimize_to_tray = true;
    harness.run_steps(2);
    minimized(&mut harness, Some(true));
    harness.step();
    assert!(harness.state().in_tray());
    tray.gone.store(true, std::sync::atomic::Ordering::SeqCst);
    harness.step();
    assert!(!harness.state().in_tray());
    assert!(commands(&harness).contains(&egui::ViewportCommand::Visible(true)));
    minimized(&mut harness, Some(false));
    harness.run_steps(2);
    minimized(&mut harness, Some(true));
    harness.run_steps(2);
    assert!(!harness.state().in_tray(), "nowhere to go");
}

#[test]
fn what_the_engine_says_is_taken_in_while_the_window_is_not_being_drawn() {
    // On some systems a window nobody can see (another workspace, the
    // tray) is not asked to draw itself at all. What does not need drawing
    // goes on all the same.
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("seen.txt"), b"seen").unwrap();
    let mut app = app_at(data.path());
    app.profile.settings.sounds.enabled = true;
    app.profile.settings.sounds.error = "error.wav".to_owned();
    let due = app.sound_events();
    let ctx = egui::Context::default();
    let until = |app: &mut App, what: &str, ready: &dyn Fn(&App) -> bool| {
        let started = Instant::now();
        while !ready(app) {
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "timed out waiting for: {what}"
            );
            app.background(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
    };

    app.open_local(PaneId::Left, local.path().to_owned());
    until(&mut app, "the listing", &|app| {
        names(app, PaneId::Left) == ["seen.txt"]
    });
    // Something that fails is noted, and makes its sound.
    app.go_to(PaneId::Left, "/no/such/folder/anywhere");
    until(&mut app, "the refusal", &|app| app.notice().is_some());
    assert_eq!(
        due.try_iter().collect::<Vec<_>>(),
        [PathBuf::from("error.wav")]
    );
}

/// What the stand-in for the web answers a check for updates with, how
/// often it was asked, and the pages it was told to show.
static UPDATE_FEED: std::sync::Mutex<Option<Result<String, String>>> = std::sync::Mutex::new(None);
static UPDATE_FETCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static UPDATE_PAGES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn fake_fetch(address: &str, _: &lightfxp_gui::updates::Route) -> Result<String, String> {
    assert_eq!(address, "the feed of the test");
    UPDATE_FETCHES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    UPDATE_FEED
        .lock()
        .unwrap()
        .clone()
        .expect("the test set an answer")
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "a stand-in for what shows a page, which can fail"
)]
fn fake_page(address: &str) -> Result<(), String> {
    UPDATE_PAGES.lock().unwrap().push(address.to_owned());
    Ok(())
}

#[test]
fn a_newer_version_is_told_of_and_nothing_is_fetched_but_the_list_of_releases() {
    use lightfxp_config::choices::ReleaseChannel;
    use lightfxp_gui::app::UpdateNotice;

    const DAY: u64 = 24 * 60 * 60;
    let answer = |text: Result<&str, &str>| {
        *UPDATE_FEED.lock().unwrap() = Some(text.map(str::to_owned).map_err(str::to_owned));
    };
    let fetches = || UPDATE_FETCHES.load(std::sync::atomic::Ordering::SeqCst);
    let running = lightfxp_gui::updates::running().to_string();
    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));
    harness.run_steps(3);

    // A run that was given no way to the web (every test, the
    // demonstration) checks nothing, asked or not.
    assert!(!harness.state().can_check_for_updates());
    harness
        .state_mut()
        .profile
        .settings
        .updates
        .check_automatically = true;
    harness.state_mut().check_for_updates(true);
    harness.run_steps(3);
    assert_eq!(harness.state().update_notice, None);
    harness
        .state_mut()
        .profile
        .settings
        .updates
        .check_automatically = false;

    // With one, and "Auto check for update" off: nothing until asked.
    harness
        .state_mut()
        .use_updates(fake_fetch, "the feed of the test", fake_page);
    answer(Ok(
        r#"[{"tag_name": "v999.0.0"}, {"tag_name": "v1000.0.0-beta.1"}]"#,
    ));
    harness.run_steps(6);
    assert_eq!(fetches(), 0);

    // Asked from the Help menu: the answer, whatever it is.
    harness.get_by_label("Help").click();
    harness.run_steps(3);
    harness.get_by_label("Check for Updates…").click();
    wait_until(&mut harness, "the newer version", |app| {
        app.update_notice == Some(UpdateNotice::Newer("999.0.0".to_owned()))
    });
    assert_eq!(fetches(), 1);
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("LightFXP 999.0.0 is available")
            .is_some()
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
        harness.render().unwrap();
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(3);
    // The page shown is the project's own, not something from the answer.
    harness.get_by_label("Open the download page").click();
    harness.run_steps(3);
    assert_eq!(
        *UPDATE_PAGES.lock().unwrap(),
        [lightfxp_gui::updates::DOWNLOADS]
    );
    assert_eq!(harness.state().update_notice, None);
    let kept = std::fs::read_to_string(data.path().join("remembered.toml")).unwrap();
    assert!(kept.contains("last_update_check"), "{kept}");

    // "Release type": betas only for who asks for them.
    harness.state_mut().profile.settings.updates.channel = ReleaseChannel::Beta;
    harness.state_mut().check_for_updates(true);
    wait_until(&mut harness, "the beta", |app| {
        app.update_notice == Some(UpdateNotice::Newer("1000.0.0-beta.1".to_owned()))
    });
    harness.state_mut().profile.settings.updates.channel = ReleaseChannel::Stable;

    // Nothing newer, and a check that fails: said, because asked.
    answer(Ok(r#"[{"tag_name": "v0.0.1"}]"#));
    harness.state_mut().check_for_updates(true);
    wait_until(&mut harness, "nothing newer", |app| {
        app.update_notice == Some(UpdateNotice::Latest)
    });
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains(&format!("This is the latest version ({running})"))
            .is_some()
    );
    answer(Err("the web is elsewhere today"));
    harness.state_mut().check_for_updates(true);
    wait_until(
        &mut harness,
        "the failure",
        |app| matches!(&app.update_notice, Some(UpdateNotice::Failed(reason)) if reason.contains("elsewhere")),
    );
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("the web is elsewhere today")
            .is_some()
    );
    harness.get_by_label("Close").click();
    harness.run_steps(3);
    assert_eq!(harness.state().update_notice, None);

    // "Auto check for update every N days": not before the days are up...
    let asked_so_far = fetches();
    {
        let app = harness.state_mut();
        app.profile.settings.updates.check_automatically = true;
        app.profile.settings.updates.check_every_days = 7;
    }
    harness.run_steps(8);
    assert_eq!(fetches(), asked_so_far, "checked a moment ago");
    // ...then once, in silence when there is nothing to tell...
    let long_ago = lightfxp_gui::updates::now() - 8 * DAY;
    harness.state_mut().profile.remembered.last_update_check = Some(long_ago);
    wait_until(&mut harness, "the check made by itself", |_| {
        fetches() == asked_so_far + 1
    });
    harness.run_steps(8);
    std::thread::sleep(Duration::from_millis(100));
    harness.run_steps(4);
    assert_eq!(
        harness.state().update_notice,
        None,
        "a failure nobody asked about"
    );
    assert_eq!(fetches(), asked_so_far + 1, "once, not at every frame");
    assert!(
        harness.state().profile.remembered.last_update_check > Some(long_ago),
        "and the days start again"
    );
    // ...and speaking up when there is a newer version.
    answer(Ok(r#"[{"tag_name": "v999.0.0"}]"#));
    harness.state_mut().profile.remembered.last_update_check = Some(long_ago);
    wait_until(&mut harness, "the newer version, unasked", |app| {
        app.update_notice == Some(UpdateNotice::Newer("999.0.0".to_owned()))
    });
    assert_eq!(fetches(), asked_so_far + 2);
}

#[test]
fn a_click_on_the_heading_of_a_column_sorts_the_list_and_another_turns_it_round() {
    use lightfxp_config::choices::SortColumn;

    let server_runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    for folder in [local.path(), remote.path()] {
        std::fs::create_dir(folder.join("zeta")).unwrap();
        std::fs::create_dir(folder.join("alpha")).unwrap();
        std::fs::write(folder.join("b.bin"), vec![0u8; 3000]).unwrap();
        std::fs::write(folder.join("a.bin"), vec![0u8; 20]).unwrap();
        std::fs::write(folder.join("c.txt"), vec![0u8; 500]).unwrap();
    }
    let port = start_server(&server_runtime, remote.path().to_owned()).port();

    let mut harness = harness_for(app_at(data.path()));
    harness
        .state_mut()
        .open_local(PaneId::Left, local.path().to_owned());
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.quick_connect = format!("ftp://127.0.0.1:{port}/");
        app.connect();
    }
    let by_name = ["alpha", "zeta", "a.bin", "b.bin", "c.txt"];
    wait_until(&mut harness, "both lists", |app| {
        names(app, PaneId::Left) == by_name && names(app, PaneId::Right) == by_name
    });
    harness.run_steps(3);
    assert_eq!(
        harness.state().left.sort.shown(),
        (SortColumn::Name, false),
        "as the preferences say, until a heading is clicked"
    );

    // One file selected on each side, to see that it stays selected.
    harness.state_mut().left.selected = [3].into();
    harness.state_mut().right.selected = [2].into();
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

    // This computer's list, by size: smallest first, folders still on top.
    click_in_half(&mut harness, "Size", true);
    harness.run_steps(3);
    assert_eq!(
        names(harness.state(), PaneId::Left),
        ["alpha", "zeta", "a.bin", "c.txt", "b.bin"]
    );
    assert_eq!(harness.state().left.sort.shown(), (SortColumn::Size, false));
    assert_eq!(selected(harness.state(), PaneId::Left), ["b.bin"]);
    assert_eq!(harness.state().active, PaneId::Left);
    // The other pane is left as it was.
    assert_eq!(names(harness.state(), PaneId::Right), by_name);
    // Again: largest first, and everything else turned round with it.
    click_in_half(&mut harness, "Size", true);
    harness.run_steps(3);
    assert_eq!(
        names(harness.state(), PaneId::Left),
        ["zeta", "alpha", "b.bin", "c.txt", "a.bin"]
    );
    assert_eq!(harness.state().left.sort.shown(), (SortColumn::Size, true));
    assert_eq!(selected(harness.state(), PaneId::Left), ["b.bin"]);

    // The site's list, by name from last to first: two clicks on the
    // column it is sorted by already.
    click_in_half(&mut harness, "Name", false);
    harness.run_steps(3);
    assert_eq!(
        names(harness.state(), PaneId::Right),
        ["zeta", "alpha", "c.txt", "b.bin", "a.bin"]
    );
    assert_eq!(selected(harness.state(), PaneId::Right), ["a.bin"]);
    click_in_half(&mut harness, "Name", false);
    harness.run_steps(3);
    assert_eq!(names(harness.state(), PaneId::Right), by_name);
    // Every other heading sorts too.
    for (heading, column) in [
        ("Modified", SortColumn::Date),
        ("Permissions", SortColumn::Attributes),
        ("Owner", SortColumn::Owner),
        ("Size", SortColumn::Size),
    ] {
        click_in_half(&mut harness, heading, false);
        harness.run_steps(3);
        assert_eq!(
            harness.state().right.sort.shown(),
            (column, false),
            "{heading}"
        );
    }
    assert_eq!(
        names(harness.state(), PaneId::Right),
        ["alpha", "zeta", "a.bin", "c.txt", "b.bin"]
    );

    // The order stays when the list comes again: refreshed, or another
    // folder and back.
    harness
        .state_mut()
        .go_to(PaneId::Left, &local.path().join("alpha").to_string_lossy());
    wait_until(&mut harness, "the folder below", |app| {
        names(app, PaneId::Left).is_empty() && app.left.path.ends_with("alpha")
    });
    harness
        .state_mut()
        .go_to(PaneId::Left, &local.path().to_string_lossy());
    wait_until(&mut harness, "back, largest first as before", |app| {
        names(app, PaneId::Left) == ["zeta", "alpha", "b.bin", "c.txt", "a.bin"]
    });

    // A default changed in the preferences takes over from what was
    // clicked, in the lists of that kind; drawn in every language.
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .sort_local_descending = true;
    harness.state_mut().settings_changed();
    harness.run_steps(3);
    assert_eq!(harness.state().left.sort.shown(), (SortColumn::Name, true));
    assert_eq!(
        names(harness.state(), PaneId::Left),
        ["zeta", "alpha", "c.txt", "b.bin", "a.bin"]
    );
    assert_eq!(
        harness.state().right.sort.shown(),
        (SortColumn::Size, false),
        "the site's list keeps what was clicked there"
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(3);
        harness.render().unwrap();
    }
}
