// SPDX-License-Identifier: GPL-3.0-or-later

//! Renders the interface without a window and writes PNG files to
//! `target/screenshots/`.
//!
//! These need a GPU (or a software Vulkan driver), so they are ignored by
//! default. Run them with:
//!
//! ```sh
//! cargo test -p lightfxp-gui --test screenshots -- --ignored
//! ```

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::items_after_statements,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use lightfxp_gui::theme::Theme;
use lightfxp_gui::ui::site_manager::{Section, Selection};
use lightfxp_gui::{App, Language};

const SIZE: egui::Vec2 = egui::vec2(1360.0, 840.0);

fn output_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshots");
    std::fs::create_dir_all(&dir).expect("the screenshot directory can be created");
    dir
}

fn render(name: &str, mut app: App) {
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui(move |ui| app.show(ui));
    // A few frames let auto-sized columns and panels settle.
    harness.run_steps(6);
    let image = harness.render().expect("the interface renders");
    image
        .save(output_dir().join(format!("{name}.png")))
        .expect("the screenshot can be written");
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_dark() {
    render("main-dark-en", App::demo(Language::English));
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_light_italian() {
    let mut app = App::demo(Language::Italian);
    app.theme = Theme::Light;
    render("main-light-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn main_window_russian() {
    render("main-dark-ru", App::demo(Language::Russian));
}

#[test]
#[ignore = "needs a GPU"]
fn site_manager_general() {
    let mut app = App::demo(Language::Italian);
    app.site_manager.open = true;
    render("site-manager-general-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn site_manager_option_search() {
    let mut app = App::demo(Language::English);
    app.site_manager.open = true;
    let legacy = app
        .profile
        .book
        .sites
        .iter()
        .find(|site| site.name == "old-archive")
        .map(|site| site.id.clone())
        .expect("the demonstration has that site");
    app.site_manager
        .select(&app.profile, Selection::Site(legacy));
    app.site_manager.section = Section::Tls;
    app.site_manager.option_search = "mode".to_owned();
    render("site-manager-search-en", app);
}

#[test]
#[ignore = "needs a GPU"]
fn preferences_transfer() {
    let mut app = App::demo(Language::Italian);
    app.open_preferences();
    app.preferences.section = "transfer".to_owned();
    render("preferences-transfer-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn preferences_search() {
    let mut app = App::demo(Language::English);
    app.open_preferences();
    app.preferences.search = "retry".to_owned();
    render("preferences-search-en", app);
}

#[test]
#[ignore = "needs a GPU"]
fn preferences_rules() {
    use lightfxp_config::rules::{DateTest, Rule, RuleAction, SizeTest, TransferKind};
    let mut app = App::demo(Language::Italian);
    app.profile.settings.rules.rules = vec![
        Rule {
            size: SizeTest::Smaller,
            date: DateTest::Any,
            transfer: Some(TransferKind::Download),
            action: RuleAction::Resume,
        },
        Rule {
            size: SizeTest::Equal,
            date: DateTest::Any,
            transfer: None,
            action: RuleAction::Skip,
        },
        Rule {
            size: SizeTest::Any,
            date: DateTest::Older,
            transfer: Some(TransferKind::SiteToSite),
            action: RuleAction::Overwrite,
        },
    ];
    app.open_preferences();
    app.preferences.section = "rules".to_owned();
    render("preferences-rules-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn site_manager_sftp() {
    let mut app = App::demo(Language::Italian);
    app.site_manager.open = true;
    app.site_manager.section = Section::Sftp;
    render("site-manager-sftp-it", app);
}

/// The interface driving two real glftpd servers of the Docker lab through an
/// encrypted site-to-site transfer. Needs a GPU and `cargo xtask lab up gl1 gl2`.
#[test]
#[ignore = "needs a GPU and the Docker lab"]
fn live_site_to_site_between_two_glftpd() {
    use std::time::{Duration, Instant};

    use lightfxp_engine::service::PaneId;
    use lightfxp_gui::live::Live;
    use lightfxp_gui::model::{QueueKind, QueueState, Security};

    fn wait_until(harness: &mut Harness<'_, App>, what: &str, mut ready: impl FnMut(&App) -> bool) {
        let started = Instant::now();
        loop {
            harness.step();
            if ready(harness.state()) {
                return;
            }
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "timed out waiting for: {what}"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Connects a pane, approving the lab's certificate when asked.
    fn connect(harness: &mut Harness<'_, App>, pane: PaneId, host: &str) {
        {
            let app = harness.state_mut();
            app.active = pane;
            app.quick_connect = format!("ftpes://tester:tester@{host}:1337/");
            app.connect();
        }
        wait_until(harness, "the certificate question", |app| {
            app.pending_certificate().is_some()
        });
        harness.state_mut().answer_certificate(true);
        wait_until(harness, "the encrypted connection", |app| {
            let view = if pane == PaneId::Left {
                &app.left
            } else {
                &app.right
            };
            matches!(view.security, Security::Encrypted(_)) && view.path == "/"
        });
    }

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let release: Vec<String> = ["nfo", "sfv", "rar", "r00", "r01"]
        .iter()
        .map(|ext| format!("demo-{stamp}.{ext}"))
        .collect();
    let local = std::env::temp_dir().join(format!("lightfxp-shot-{stamp}"));
    std::fs::create_dir_all(&local).unwrap();
    for (index, name) in release.iter().enumerate() {
        let size = if index < 2 { 4096 } else { 6 * 1024 * 1024 };
        std::fs::write(local.join(name), vec![index as u8; size]).unwrap();
    }

    let app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    let mut harness = Harness::builder()
        .with_size(SIZE)
        .with_pixels_per_point(1.0)
        .wgpu()
        .build_ui_state(|ui, app: &mut App| app.show(ui), app);

    // Seed the first server from a local directory.
    harness.state_mut().open_local(PaneId::Left, local.clone());
    wait_until(&mut harness, "the local listing", |app| {
        app.left.rows.len() == release.len()
    });
    connect(&mut harness, PaneId::Right, "10.213.77.11");
    {
        let app = harness.state_mut();
        app.active = PaneId::Left;
        app.left.selected = (0..app.left.rows.len()).collect();
        app.transfer_selection();
    }
    wait_until(&mut harness, "the uploads", |app| {
        app.queue.len() == 5 && app.queue.iter().all(|item| item.state == QueueState::Done)
    });

    // Now the left pane becomes the second server, and the files go site to site.
    connect(&mut harness, PaneId::Left, "10.213.77.12");
    wait_until(&mut harness, "the first server's listing", |app| {
        release
            .iter()
            .all(|name| app.right.rows.iter().any(|row| &row.name == name))
    });
    {
        let app = harness.state_mut();
        app.active = PaneId::Right;
        app.right.selected = app
            .right
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| release.contains(&row.name))
            .map(|(index, _)| index)
            .collect();
        app.transfer_selection();
    }
    // A new run of the queue clears what the last one finished.
    wait_until(&mut harness, "the site-to-site transfers", |app| {
        app.queue.len() == 5
            && app
                .queue
                .iter()
                .all(|item| item.kind == QueueKind::SiteToSite && item.state == QueueState::Done)
    });
    wait_until(&mut harness, "the second server's listing", |app| {
        release
            .iter()
            .all(|name| app.left.rows.iter().any(|row| &row.name == name))
    });

    let app = harness.state();
    assert!(
        app.log.iter().any(|line| line.text.starts_with("SSCN ON")),
        "the transfer was encrypted"
    );

    harness.run_steps(4);
    let image = harness.render().expect("the interface renders");
    image
        .save(output_dir().join("live-fxp-glftpd.png"))
        .expect("the screenshot can be written");
    let _ = std::fs::remove_dir_all(&local);
}

#[test]
#[ignore = "needs a GPU"]
fn about_window_italian() {
    let mut app = App::demo(Language::Italian);
    app.about_open = true;
    render("about-dark-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn about_window_light() {
    let mut app = App::demo(Language::English);
    app.theme = Theme::Light;
    app.about_open = true;
    render("about-light-en", app);
}

#[test]
#[ignore = "needs a GPU"]
fn search_window_italian() {
    use lightfxp_engine::search::Hit;
    use lightfxp_engine::service::PaneId;
    use lightfxp_gui::ui::search::{Ended, SearchWindow};
    use lightfxp_proto::{Entry, EntryKind};

    let mut app = App::demo(Language::Italian);
    let mut window = SearchWindow::new(PaneId::Right, "glftpd-two", "/site/incoming");
    window.name = "*.nfo; sample".to_owned();
    let hit = |folder: &str, name: &str, kind, size| {
        let mut entry = Entry::new(name.as_bytes().to_vec(), kind);
        entry.size = size;
        Hit {
            folder: folder.as_bytes().to_vec(),
            entry,
        }
    };
    window.hits = vec![
        hit(
            "/site/incoming/Demo.Project.2026-LFXP",
            "demo.project-lfxp.nfo",
            EntryKind::File,
            Some(4096),
        ),
        hit(
            "/site/incoming/Demo.Project.2026-LFXP",
            "Sample",
            EntryKind::Directory,
            None,
        ),
        hit(
            "/site/incoming/Other.Release-GRP",
            "other.release-grp.nfo",
            EntryKind::File,
            Some(2210),
        ),
    ];
    window.selected = [0].into();
    window.ended = Some(Ended {
        folders: 14,
        found: 3,
        unreadable: 1,
        stopped: false,
    });
    app.search = Some(window);
    render("search-dark-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn panes_stacked_with_grid_lines() {
    use lightfxp_config::choices::{Orientation, VerticalPosition};

    let mut app = App::demo(Language::Italian);
    let settings = &mut app.profile.settings;
    settings.interface.panes = Orientation::Vertical;
    settings.interface.queue_position = VerticalPosition::Top;
    settings.interface.queue_and_status = Orientation::Vertical;
    settings.file_browser.grid_lines = true;
    settings.file_browser.full_row_select = false;
    settings.colours.log_url = "#4fc3f7".to_owned();
    settings.colours.log_queue_completed = "#66bb6a".to_owned();
    render("layout-stacked-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn transfer_graph_italian() {
    use lightfxp_config::choices::GraphMonitor;
    use lightfxp_gui::graph::Moment;

    let mut app = App::demo(Language::Italian);
    app.profile.settings.interface.show_graph = true;
    for second in 0..400u64 {
        // A transfer that speeds up, wavers and stalls for a moment.
        let wave = (second % 37) * 90_000;
        let speed = match second {
            0..120 => second * 60_000 + wave,
            200..215 => 0,
            _ => 7_500_000 + wave,
        };
        app.speed_graph.read(
            GraphMonitor::Continuously,
            Moment {
                speed,
                transferring: true,
                connected: true,
            },
        );
    }
    render("graph-dark-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn folder_trees_italian() {
    let mut app = App::demo(Language::Italian);
    app.profile.settings.interface.show_left_tree = true;
    app.profile.settings.interface.show_right_tree = true;
    render("tree-dark-it", app);
}

#[test]
#[ignore = "needs a GPU"]
fn guide_italian() {
    use lightfxp_gui::ui::help::Page;

    let mut app = App::demo(Language::Italian);
    app.help.open = true;
    app.help.page = Page::Section("transfer".to_owned());
    render("help-dark-it", app);
}
