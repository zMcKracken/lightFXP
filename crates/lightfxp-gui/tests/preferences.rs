// SPDX-License-Identifier: GPL-3.0-or-later

//! The Preferences window: every setting reachable, labelled in every
//! language, changed through the widgets and kept on disk.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::Path;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightfxp_config::choices::ThemeChoice;
use lightfxp_config::{Kind, Settings, SiteOptions, Store};
use lightfxp_gui::i18n::I18n;
use lightfxp_gui::live::Live;
use lightfxp_gui::profile::Profile;
use lightfxp_gui::theme::Theme;
use lightfxp_gui::ui::preferences::{choice_key, label_key};
use lightfxp_gui::{App, Language};

fn harness_for(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1360.0, 840.0))
        .build_ui_state(|ui, app: &mut App| app.show(ui), app)
}

fn app_at(folder: &Path) -> App {
    App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        Profile::load(Store::at(folder)).unwrap(),
    )
}

/// An application that keeps nothing and talks to nothing.
fn offline(language: Language) -> App {
    let mut app = App::demo(language);
    app.profile = Profile::in_memory();
    app
}

#[test]
fn every_setting_section_and_alternative_has_a_label_in_every_language() {
    let i18n = I18n::new(Language::English);
    let mut missing = Vec::new();
    let mut labels = 0;
    for language in Language::ALL {
        let mut check = |key: String| {
            labels += 1;
            if !i18n.has(language, &key) {
                missing.push(format!("{}: {key}", language.code()));
            }
        };
        for section in Settings::sections() {
            check(format!("prefs-section-{}", section.id));
            for setting in &section.settings {
                check(label_key(section.id, setting.key));
                if let Kind::Choice(names) = &setting.kind {
                    for name in names {
                        check(choice_key(name));
                    }
                }
            }
        }
        for (group, _) in SiteOptions::GROUPS {
            check(format!("prefs-group-{group}"));
        }
    }
    assert!(missing.is_empty(), "no label for: {missing:#?}");
    assert!(labels > 2000, "{labels} labels were checked");
}

#[test]
fn every_section_draws_in_every_language_and_every_setting_is_found_by_its_label() {
    for language in Language::ALL {
        let mut app = offline(language);
        app.open_preferences();
        let mut harness = harness_for(app);
        for section in Settings::sections() {
            harness.state_mut().preferences.section = section.id.to_owned();
            harness.run_steps(2);
        }
        // Searching for a setting's own label always finds it, whatever
        // section it is in: none is unreachable.
        if language == Language::English || language == Language::Italian {
            for section in Settings::sections() {
                for setting in &section.settings {
                    let label = harness.state().i18n.t(&label_key(section.id, setting.key));
                    harness.state_mut().preferences.search = label.clone();
                    harness.run_steps(2);
                    assert!(
                        harness.query_all_by_label(&label).next().is_some(),
                        "{language:?}: `{label}` ({}.{}) is not on screen",
                        section.id,
                        setting.key
                    );
                }
            }
        }
        // A search that matches nothing says so.
        harness.state_mut().preferences.search = "zzzz-no-such-option".to_owned();
        harness.run_steps(2);
        let nothing = harness.state().i18n.t("prefs-nothing-found");
        assert!(harness.query_by_label(&nothing).is_some(), "{language:?}");
    }
}

#[test]
fn settings_are_changed_through_the_widgets_and_kept_on_disk() {
    let data = tempfile::tempdir().unwrap();
    {
        let mut app = app_at(data.path());
        app.open_preferences();
        let mut harness = harness_for(app);

        // A tick box.
        harness.state_mut().preferences.section = "ident".to_owned();
        harness.run_steps(2);
        assert!(!harness.state().profile.settings.ident.enabled);
        harness.get_by_label("Enable Ident").click();
        harness.run_steps(2);
        assert_eq!(
            harness.state().preferences.value("ident", "enabled"),
            Some(&toml::Value::Boolean(true))
        );
        assert!(
            !harness.state().profile.settings.ident.enabled,
            "nothing changes until it is applied"
        );
        assert!(
            harness
                .state()
                .preferences
                .is_changed(&harness.state().profile.settings)
        );

        // A line of text, a number, a choice, a list: set as the widgets
        // would, then applied with the button.
        {
            let preferences = &mut harness.state_mut().preferences;
            preferences.set("ident", "user", toml::Value::String("someone".to_owned()));
            preferences.set("transfer", "retry_uploads", toml::Value::Integer(7));
            preferences.set(
                "interface",
                "theme",
                toml::Value::String("light".to_owned()),
            );
            preferences.set("general", "language", toml::Value::String("it".to_owned()));
            preferences.set(
                "filters",
                "ascii",
                toml::Value::Array(vec![
                    toml::Value::String("*.nfo".to_owned()),
                    toml::Value::String("*.sfv".to_owned()),
                ]),
            );
            preferences.set("site", "sftp_compression", toml::Value::Boolean(true));
        }
        harness.get_by_label("Apply").click();
        harness.run_steps(3);
        let app = harness.state();
        assert!(app.preferences.open, "Apply keeps the window open");
        let settings = &app.profile.settings;
        assert!(settings.ident.enabled);
        assert_eq!(settings.ident.user, "someone");
        assert_eq!(settings.transfer.retry_uploads, 7);
        assert_eq!(settings.interface.theme, ThemeChoice::Light);
        assert_eq!(settings.filters.ascii, ["*.nfo", "*.sfv"]);
        assert!(settings.site.sftp_compression);
        // The application follows at once.
        assert_eq!(app.i18n.language(), Language::Italian);
        assert_eq!(app.theme, Theme::Light);
        assert!(!app.preferences.is_changed(&app.profile.settings));
    }

    // Another run finds them.
    let app = app_at(data.path());
    let settings = &app.profile.settings;
    assert!(settings.ident.enabled && settings.ident.user == "someone");
    assert_eq!(settings.transfer.retry_uploads, 7);
    assert_eq!(settings.general.language, "it");
    assert!(settings.site.sftp_compression);
}

#[test]
fn what_would_not_be_a_valid_file_is_not_saved_and_cancel_changes_nothing() {
    let data = tempfile::tempdir().unwrap();
    let mut app = app_at(data.path());
    let before = app.profile.settings.clone();
    app.open_preferences();
    let mut harness = harness_for(app);

    harness
        .state_mut()
        .preferences
        .set("ident", "port", toml::Value::Integer(70_000));
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    let app = harness.state();
    assert!(app.preferences.open, "the window stays, to be corrected");
    assert!(app.preferences.message.is_some());
    assert_eq!(app.profile.settings, before);
    assert!(!data.path().join("settings.toml").exists());

    // Corrected, then given up on: still nothing changes.
    harness
        .state_mut()
        .preferences
        .set("ident", "port", toml::Value::Integer(1113));
    harness.get_by_label("Cancel").click();
    harness.run_steps(3);
    let app = harness.state();
    assert!(!app.preferences.open);
    assert_eq!(app.profile.settings, before);

    // Opened again it starts from the settings in use, not from what was typed.
    harness.state_mut().open_preferences();
    assert_eq!(
        harness.state().preferences.value("ident", "port"),
        Some(&toml::Value::Integer(i64::from(before.ident.port)))
    );

    // "Restore defaults" puts back the section shown, and only that one.
    {
        let preferences = &mut harness.state_mut().preferences;
        preferences.section = "ident".to_owned();
        preferences.set("ident", "enabled", toml::Value::Boolean(true));
        preferences.set("transfer", "retry_uploads", toml::Value::Integer(9));
    }
    harness.run_steps(2);
    harness.get_by_label("Restore defaults").click();
    harness.run_steps(2);
    let preferences = &harness.state().preferences;
    assert_eq!(
        preferences.value("ident", "enabled"),
        Some(&toml::Value::Boolean(false))
    );
    assert_eq!(
        preferences.value("transfer", "retry_uploads"),
        Some(&toml::Value::Integer(9))
    );
    harness.get_by_label("OK").click();
    harness.run_steps(3);
    let app = harness.state();
    assert!(!app.preferences.open, "OK saves and closes");
    assert_eq!(app.profile.settings.transfer.retry_uploads, 9);
    assert!(data.path().join("settings.toml").exists());
}

#[test]
fn proxies_are_added_edited_and_removed_and_their_passwords_go_to_the_vault() {
    let data = tempfile::tempdir().unwrap();
    let mut app = app_at(data.path());
    app.profile.kdf = lightfxp_config::vault::KdfParameters {
        memory_kib: 8192,
        passes: 1,
        lanes: 1,
    };
    app.open_preferences();
    app.preferences.section = "proxies".to_owned();
    let mut harness = harness_for(app);
    harness.run_steps(2);

    // A new profile starts as SOCKS 5 on the usual port.
    harness.get_by_label("Add a proxy").click();
    harness.run_steps(2);
    let profiles = |app: &App| {
        app.preferences
            .value("proxies", "profiles")
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap()
    };
    let added = profiles(harness.state());
    assert_eq!(added.len(), 1);
    assert_eq!(added[0]["kind"].as_integer(), Some(3));
    assert_eq!(added[0]["port"].as_integer(), Some(1080));
    // The window draws it in every language.
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);

    // Filled in as the fields would, with a password typed for it.
    {
        let preferences = &mut harness.state_mut().preferences;
        let mut profile = toml::Table::new();
        profile.insert("name".to_owned(), "office".into());
        profile.insert("kind".to_owned(), 4.into());
        profile.insert("host".to_owned(), "proxy.example.org".into());
        profile.insert("port".to_owned(), 8080.into());
        profile.insert("user".to_owned(), "me".into());
        profile.insert("prompt_for_password".to_owned(), false.into());
        preferences.set(
            "proxies",
            "profiles",
            toml::Value::Array(vec![toml::Value::Table(profile)]),
        );
        preferences.set("proxies", "default_profile", "office".into());
        preferences
            .proxy_passwords
            .insert("office".to_owned(), "proxy-secret".to_owned());
    }
    harness.run_steps(2);

    // Without an open vault the settings are saved and the password is not,
    // and that is said.
    harness.get_by_label("Apply").click();
    harness.run_steps(2);
    let app = harness.state();
    let saved = &app.profile.settings.proxies;
    assert_eq!(saved.default_profile, "office");
    assert_eq!(saved.profiles.len(), 1);
    assert_eq!(
        (
            saved.profiles[0].kind,
            saved.profiles[0].host.as_str(),
            saved.profiles[0].port
        ),
        (4, "proxy.example.org", 8080)
    );
    assert_eq!(app.profile.secret("proxy/office"), None);
    assert!(
        app.preferences
            .message
            .as_deref()
            .is_some_and(|message| message.contains("vault")),
        "{:?}",
        app.preferences.message
    );
    let on_disk = std::fs::read_to_string(data.path().join("settings.toml")).unwrap();
    assert!(on_disk.contains("proxy.example.org") && !on_disk.contains("proxy-secret"));

    // With the vault open the password is kept in it, under the profile's name.
    harness.state_mut().profile.create_vault("master").unwrap();
    harness
        .state_mut()
        .preferences
        .proxy_passwords
        .insert("office".to_owned(), "proxy-secret".to_owned());
    harness.get_by_label("Apply").click();
    harness.run_steps(2);
    let app = harness.state();
    assert_eq!(
        app.profile.secret("proxy/office").as_deref(),
        Some("proxy-secret")
    );
    assert!(
        app.preferences
            .proxy_passwords
            .values()
            .all(String::is_empty),
        "typed passwords are not kept around"
    );
    let on_disk = std::fs::read_to_string(data.path().join("settings.toml")).unwrap();
    assert!(
        !on_disk.contains("proxy-secret"),
        "never in the settings file"
    );
    // A blank password box leaves the stored one alone.
    harness.get_by_label("Apply").click();
    harness.run_steps(2);
    assert_eq!(
        harness.state().profile.secret("proxy/office").as_deref(),
        Some("proxy-secret")
    );

    // Removed with its button.
    harness.get_by_label("Delete").click();
    harness.run_steps(2);
    assert!(profiles(harness.state()).is_empty());
}

fn wait_until(harness: &mut Harness<'_, App>, what: &str, mut ready: impl FnMut(&App) -> bool) {
    let started = std::time::Instant::now();
    loop {
        harness.step();
        if ready(harness.state()) {
            return;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "timed out waiting for: {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
}

fn left_names(app: &App) -> Vec<String> {
    app.left.rows.iter().map(|row| row.name.clone()).collect()
}

#[test]
fn the_interface_follows_what_the_preferences_say_about_it() {
    use lightfxp_config::choices::{SizeFormat, SortColumn};
    use lightfxp_gui::model::Security;

    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("small.txt"), vec![b'x'; 1000]).unwrap();
    std::fs::write(local.path().join("big.bin"), vec![b'x'; 5000]).unwrap();
    std::fs::write(local.path().join("middle.dat"), vec![b'x'; 3000]).unwrap();
    std::fs::create_dir(local.path().join("zz-folder")).unwrap();

    // What a run starts with: the local pane in the default download
    // folder, and the Site Manager open if asked for.
    let data = tempfile::tempdir().unwrap();
    let mut settings = Settings::new();
    settings.general.default_download_folder = local.path().to_string_lossy().into_owned();
    settings.behaviour.open_site_manager_on_startup = true;
    Store::at(data.path()).save_settings(&settings).unwrap();
    let app = app_at(data.path());
    assert!(app.site_manager.open);
    let mut harness = harness_for(app);
    wait_until(&mut harness, "the local listing", |app| {
        app.left.rows.len() == 4
    });
    assert_eq!(harness.state().left.security, Security::Local);
    assert_eq!(
        harness.state().left.path,
        local.path().to_string_lossy(),
        "the default download folder"
    );
    harness.state_mut().site_manager.open = false;

    // Folders on top, by name: the order of a fresh installation.
    assert_eq!(
        left_names(harness.state()),
        ["zz-folder", "big.bin", "middle.dat", "small.txt"]
    );
    // By size, largest first, changed in the preferences: the list on
    // screen follows without being fetched again.
    {
        let app = harness.state_mut();
        app.profile.settings.file_browser.sort_local = SortColumn::Size;
        app.profile.settings.file_browser.sort_local_descending = true;
        app.settings_changed();
    }
    assert_eq!(
        left_names(harness.state()),
        ["zz-folder", "big.bin", "middle.dat", "small.txt"]
    );
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .sort_local_descending = false;
    harness.state_mut().settings_changed();
    assert_eq!(
        left_names(harness.state()),
        ["zz-folder", "small.txt", "middle.dat", "big.bin"]
    );
    harness
        .state_mut()
        .profile
        .settings
        .file_browser
        .folders_first = false;
    harness.state_mut().settings_changed();
    assert_eq!(
        left_names(harness.state()),
        ["zz-folder", "small.txt", "middle.dat", "big.bin"],
        "a folder has no size: it sorts before anything that has one"
    );
    // A listing that arrives later is put in the same order.
    harness
        .state_mut()
        .refresh(lightfxp_engine::service::PaneId::Left);
    harness.run_steps(5);
    wait_until(&mut harness, "the listing again", |app| {
        app.left.rows.len() == 4
    });
    assert_eq!(
        left_names(harness.state()),
        ["zz-folder", "small.txt", "middle.dat", "big.bin"]
    );

    // Sizes written as the preferences say.
    harness.run_steps(2);
    assert!(harness.query_all_by_label("4.88 KB").next().is_some());
    harness.state_mut().profile.settings.interface.size_format = SizeFormat::Bytes;
    harness.run_steps(2);
    assert!(harness.query_all_by_label("5 000").next().is_some());
    assert!(harness.query_all_by_label("4.88 KB").next().is_none());
    harness.state_mut().profile.settings.interface.size_format = SizeFormat::Kilobytes;
    harness.run_steps(2);
    assert!(harness.query_all_by_label("5 KB").next().is_some());

    // The queue and the status window can each be put away.
    // A column of the queue's table, and the heading of the log: texts
    // that appear nowhere else in the window.
    let (queue, status) = ("Route", "Status");
    assert!(harness.query_all_by_label(queue).next().is_some());
    assert!(harness.query_all_by_label(status).next().is_some());
    harness.state_mut().profile.settings.interface.show_queue = false;
    harness.run_steps(2);
    assert!(harness.query_all_by_label(queue).next().is_none());
    assert!(harness.query_all_by_label(status).next().is_some());
    harness.state_mut().profile.settings.interface.show_status = false;
    harness.run_steps(2);
    assert!(harness.query_all_by_label(status).next().is_none());
    harness.state_mut().profile.settings.interface.show_queue = true;
    harness.run_steps(2);
    assert!(harness.query_all_by_label(queue).next().is_some());
    assert!(harness.query_all_by_label(status).next().is_none());
}

#[test]
fn log_lines_carry_the_time_and_the_side_only_if_asked() {
    // Canned lines have no time: only the tags can be told apart.
    let mut harness = harness_for(offline(Language::English));
    harness.run_steps(2);
    assert!(harness.query_all_by_label("[R] SSCN ON").next().is_some());
    harness.state_mut().profile.settings.interface.log_side_tags = false;
    harness.run_steps(2);
    assert!(harness.query_all_by_label("[R] SSCN ON").next().is_none());
    assert!(harness.query_all_by_label("SSCN ON").next().is_some());

    // Lines from the engine are stamped as they arrive.
    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));
    {
        let app = harness.state_mut();
        app.active = lightfxp_engine::service::PaneId::Right;
        app.quick_connect = "ftp://nobody@127.0.0.1:1/".to_owned();
        app.connect();
    }
    wait_until(&mut harness, "something in the log", |app| {
        !app.log.is_empty()
    });
    let line = harness.state().log[0].clone();
    let digits: Vec<bool> = line.time.chars().map(|c| c.is_ascii_digit()).collect();
    assert_eq!(
        digits,
        [true, true, false, true, true, false, true, true],
        "{}",
        line.time
    );
    harness.run_steps(2);
    let plain = format!("[R] {}", line.text);
    let stamped = format!("{} [R] {}", line.time, line.text);
    assert!(harness.query_all_by_label(&plain).next().is_some());
    assert!(harness.query_all_by_label(&stamped).next().is_none());
    harness
        .state_mut()
        .profile
        .settings
        .interface
        .log_timestamps = true;
    harness.run_steps(2);
    assert!(harness.query_all_by_label(&stamped).next().is_some());
}

/// The roadmap's own measure for the file lists: a folder with a hundred
/// thousand entries is sorted and drawn without the interface stalling.
#[test]
fn a_folder_with_a_hundred_thousand_entries_stays_usable() {
    use lightfxp_config::choices::SortColumn;
    use lightfxp_gui::model::{FileKind, FileRow, Sorting, sort_rows};

    let rows: Vec<FileRow> = (0..100_000u32)
        .map(|index| {
            // Names in no particular order, a folder every fiftieth.
            let scrambled = index.wrapping_mul(2_654_435_761) % 1_000_003;
            let name = format!("Release.{scrambled:07}.part{:02}.rar", index % 37);
            FileRow {
                raw_name: name.clone().into_bytes(),
                name,
                kind: if index % 50 == 0 {
                    FileKind::Folder
                } else {
                    FileKind::File
                },
                size: Some(u64::from(scrambled) * 1000),
                modified: format!("2026-{:02}-{:02} 12:00", index % 12 + 1, index % 28 + 1),
                permissions: "-rw-r--r--".to_owned(),
                owner: format!("user{} group{}", index % 17, index % 5),
            }
        })
        .collect();

    // Sorting by every column, both ways.
    for column in SortColumn::ALL {
        for descending in [false, true] {
            let mut sorted = rows.clone();
            let started = std::time::Instant::now();
            sort_rows(
                &mut sorted,
                Sorting {
                    column: *column,
                    descending,
                    ..Sorting::default()
                },
            );
            let took = started.elapsed();
            assert!(
                took < std::time::Duration::from_secs(3),
                "{column:?} descending {descending}: sorting took {took:?}"
            );
            assert_eq!(sorted.len(), rows.len());
            assert_eq!(sorted[0].kind, FileKind::Folder, "folders stay on top");
        }
    }

    // Drawing: only the rows on screen cost anything.
    let mut app = offline(Language::English);
    app.left.rows = rows;
    app.left.selected.clear();
    let mut harness = harness_for(app);
    harness.run_steps(3);
    let started = std::time::Instant::now();
    harness.run_steps(20);
    let per_frame = started.elapsed() / 20;
    assert!(
        per_frame < std::time::Duration::from_millis(250),
        "a frame with 100 000 rows takes {per_frame:?}"
    );
}

#[test]
fn colours_and_highlights_come_from_the_preferences() {
    use eframe::egui::Color32;
    use lightfxp_config::rules::{Highlight, SkipCompare, SkipEntry};

    let mut app = offline(Language::English);
    let theme_own = app.theme.palette();
    assert_eq!(app.palette().command, theme_own.command);
    assert!(app.marks().highlights.is_empty());

    {
        let settings = &mut app.profile.settings;
        settings.colours.log_command = "#112233".to_owned();
        settings.colours.log_background = "#000000".to_owned();
        settings.colours.list_text = "#eeeeee".to_owned();
        settings.colours.list_background = "#101010".to_owned();
        settings.colours.list_background_offline = "#202020".to_owned();
        settings.colours.bar_active = "#ff00ff".to_owned();
        settings.colours.bar_normal = "#808080".to_owned();
        settings.colours.progress_new = "#00ff00".to_owned();
        settings.colours.log_error = "garbage".to_owned();
        settings.filters.highlights = vec![
            Highlight {
                mask: "*.nfo".to_owned(),
                colour: "#00ffff".to_owned(),
            },
            Highlight {
                mask: "*.broken".to_owned(),
                colour: "no colour".to_owned(),
            },
        ];
        settings.filters.skiplist = vec![SkipEntry {
            pattern: "*.r0?".to_owned(),
            compare: SkipCompare::Any,
        }];
    }
    let palette = app.palette();
    assert_eq!(palette.command, Color32::from_rgb(0x11, 0x22, 0x33));
    assert_eq!(
        palette.error, theme_own.error,
        "what cannot be read is the theme's"
    );
    assert_eq!(
        palette.chosen.bar_active,
        Some(Color32::from_rgb(255, 0, 255))
    );
    assert_eq!(palette.chosen.log_background, Some(Color32::BLACK));
    assert_eq!(
        palette.chosen.skipped,
        Some(Color32::from_rgb(255, 85, 85)),
        "the colour FlashFXP shows skipped items in"
    );
    let marks = app.marks();
    assert_eq!(
        marks.highlights,
        [("*.nfo".to_owned(), Color32::from_rgb(0, 255, 255))],
        "a highlight without a readable colour is left out"
    );
    assert_eq!(marks.skiplist.len(), 1);
    assert_eq!(
        marks.colour_of("x.r01", "/", false, &palette),
        palette.chosen.skipped
    );

    // Switched off, neither marks anything.
    app.profile.settings.filters.highlights_enabled = false;
    app.profile.settings.filters.skiplist_enabled = false;
    let marks = app.marks();
    assert!(marks.highlights.is_empty() && marks.skiplist.is_empty());
    app.profile.settings.filters.highlights_enabled = true;
    app.profile.settings.filters.skiplist_enabled = true;

    // Every part of the window draws with them, connected or not.
    let mut harness = harness_for(app);
    harness.run_steps(3);
    harness.state_mut().right.security = lightfxp_gui::model::Security::Offline;
    harness.run_steps(3);
}

#[test]
fn rules_skip_list_and_highlights_are_edited_row_by_row() {
    use lightfxp_config::rules::{DateTest, RuleAction, SizeTest, SkipCompare, TransferKind};

    let data = tempfile::tempdir().unwrap();
    let mut app = app_at(data.path());
    app.open_preferences();
    let mut harness = harness_for(app);
    let rows = |app: &App, section: &str, key: &str| {
        app.preferences
            .value(section, key)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap()
    };

    // Transfer rules: added with their button, each starting as "any, any,
    // every kind of transfer, ask".
    harness.state_mut().preferences.section = "rules".to_owned();
    harness.run_steps(2);
    harness.get_by_label("Add a rule").click();
    harness.run_steps(2);
    harness.get_by_label("Add a rule").click();
    harness.run_steps(2);
    let added = rows(harness.state(), "rules", "rules");
    assert_eq!(added.len(), 2);
    assert_eq!(added[0]["size"].as_str(), Some("any"));
    assert_eq!(added[0]["action"].as_str(), Some("ask"));
    assert!(
        added[0].get("transfer").is_none(),
        "no kind named: every kind"
    );
    // Draws in every language with rows in it.
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(2);

    // Filled in as the boxes would: a smaller file at the destination is
    // resumed on downloads; an older one is overwritten whatever the kind.
    {
        let rule = |size: &str, date: &str, transfer: Option<&str>, action: &str| {
            let mut row = toml::Table::new();
            row.insert("size".to_owned(), size.into());
            row.insert("date".to_owned(), date.into());
            if let Some(transfer) = transfer {
                row.insert("transfer".to_owned(), transfer.into());
            }
            row.insert("action".to_owned(), action.into());
            toml::Value::Table(row)
        };
        harness.state_mut().preferences.set(
            "rules",
            "rules",
            toml::Value::Array(vec![
                rule("smaller", "any", Some("download"), "resume"),
                rule("any", "older", None, "overwrite"),
            ]),
        );
    }
    harness.run_steps(2);
    // Order is what decides: the second row moved up comes first.
    // The row's buttons are at its far end: brought into view first.
    harness
        .query_all_by_label("Move up")
        .nth(1)
        .expect("the second row has the button")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .query_all_by_label("Move up")
        .nth(1)
        .expect("the second row has the button")
        .click();
    harness.run_steps(2);
    let moved = rows(harness.state(), "rules", "rules");
    assert_eq!(moved[0]["date"].as_str(), Some("older"));
    assert_eq!(moved[1]["size"].as_str(), Some("smaller"));

    // The skip list and the highlights, each with its own button.
    harness.state_mut().preferences.section = "filters".to_owned();
    harness.run_steps(2);
    for label in ["Add an entry", "Add a highlight"] {
        // The section is longer than the window: bring the button into
        // view first, as a person would by scrolling.
        harness.get_by_label(label).scroll_to_me();
        harness.run_steps(3);
        harness.get_by_label(label).click();
        harness.run_steps(3);
    }
    let skip = rows(harness.state(), "filters", "skiplist");
    assert_eq!(skip.len(), 1);
    assert_eq!(skip[0]["compare"].as_str(), Some("any"));
    let highlights = rows(harness.state(), "filters", "highlights");
    assert_eq!(highlights[0]["colour"].as_str(), Some("#ffc233"));
    {
        let mut entry = toml::Table::new();
        entry.insert("pattern".to_owned(), "*.bak".into());
        entry.insert("compare".to_owned(), "file-name".into());
        let mut highlight = toml::Table::new();
        highlight.insert("mask".to_owned(), "*.nfo".into());
        highlight.insert("colour".to_owned(), "#00ffff".into());
        let preferences = &mut harness.state_mut().preferences;
        preferences.set(
            "filters",
            "skiplist",
            toml::Value::Array(vec![entry.into()]),
        );
        preferences.set(
            "filters",
            "highlights",
            toml::Value::Array(vec![highlight.into()]),
        );
    }
    harness.run_steps(2);

    // Applied: the settings in use are what the rows say, in order.
    harness.get_by_label("Apply").click();
    harness.run_steps(3);
    let settings = &harness.state().profile.settings;
    assert_eq!(
        settings.rules.rules.len(),
        2,
        "{:?}",
        harness.state().preferences.message
    );
    let first = settings.rules.rules[0];
    assert_eq!(
        (first.size, first.date, first.transfer, first.action),
        (SizeTest::Any, DateTest::Older, None, RuleAction::Overwrite)
    );
    let second = settings.rules.rules[1];
    assert_eq!(
        (second.size, second.transfer, second.action),
        (
            SizeTest::Smaller,
            Some(TransferKind::Download),
            RuleAction::Resume
        )
    );
    assert_eq!(settings.filters.skiplist[0].pattern, "*.bak");
    assert_eq!(settings.filters.skiplist[0].compare, SkipCompare::FileName);
    assert_eq!(settings.filters.highlights[0].colour, "#00ffff");
    // And the file lists are marked accordingly at once.
    let marks = harness.state().marks();
    assert_eq!(marks.highlights.len(), 1);
    assert_eq!(marks.skiplist.len(), 1);

    // A row is taken out with its button.
    harness.state_mut().preferences.section = "rules".to_owned();
    harness.run_steps(2);
    harness
        .query_all_by_label("Delete")
        .next()
        .expect("the first row has the button")
        .scroll_to_me();
    harness.run_steps(3);
    harness
        .query_all_by_label("Delete")
        .next()
        .expect("the first row has the button")
        .click();
    harness.run_steps(2);
    let left = rows(harness.state(), "rules", "rules");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["size"].as_str(), Some("smaller"));
}

#[test]
fn every_option_and_every_topic_of_the_guide_is_explained_in_every_language() {
    use lightfxp_gui::ui::help::{TOPICS, help_key};

    let i18n = I18n::new(Language::English);
    let mut missing = Vec::new();
    let mut explained = 0;
    for language in Language::ALL {
        let mut check = |key: String| {
            explained += 1;
            if !i18n.has(language, &key) {
                missing.push(format!("{}: {key}", language.code()));
            }
        };
        for key in [
            "menu-help-guide",
            "help-title",
            "help-search",
            "help-nothing-found",
            "help-topics",
            "help-options",
            "help-site-options-note",
        ] {
            check(key.to_owned());
        }
        for topic in TOPICS {
            check(format!("help-topic-{topic}"));
            check(format!("help-topic-{topic}-p1"));
        }
        for section in Settings::sections() {
            check(format!("help-section-{}", section.id));
            for setting in &section.settings {
                check(help_key(section.id, setting.key));
            }
        }
    }
    assert!(missing.is_empty(), "no explanation for: {missing:#?}");
    assert!(explained > 1700, "{explained} explanations were checked");

    // An explanation is not the label said again, in any language.
    let mut i18n = i18n;
    for language in Language::ALL {
        i18n.set_language(language);
        for section in Settings::sections() {
            for setting in &section.settings {
                let label = i18n.t(&label_key(section.id, setting.key));
                let text = i18n.t(&help_key(section.id, setting.key));
                assert!(
                    text != label && text.chars().count() > 5,
                    "{}: {}.{}: {text:?}",
                    language.code(),
                    section.id,
                    setting.key
                );
            }
        }
    }
}

#[test]
fn the_guide_opens_from_the_help_menu_and_every_page_draws_in_every_language() {
    use lightfxp_gui::ui::help::{Page, TOPICS};

    let mut harness = harness_for(offline(Language::English));
    harness.run_steps(2);
    assert!(!harness.state().help.open);
    harness.get_by_label("Help").click();
    harness.run_steps(3);
    harness.get_by_label("Guide").click();
    harness.run_steps(3);
    assert!(harness.state().help.open);
    // It opens on the first topic.
    assert!(
        harness
            .query_by_label_contains("The window has two panes side by side")
            .is_some()
    );

    // A section: its options by the names the preferences give them, each
    // with what it does.
    harness.state_mut().help.page = Page::Section("transfer".to_owned());
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Check for free space before download")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("check that the disk has room for the file")
            .is_some()
    );
    // The options of sites come in their groups, with the note on "Global".
    harness.state_mut().help.page = Page::Section("site".to_owned());
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label_contains("a site that leaves an option at \"Global\"")
            .is_some()
    );
    assert!(harness.query_by_label("Keep alive").is_some());

    // The search looks in names and in explanations, across the sections.
    harness.state_mut().help.search = "NOOP".to_owned();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Send NOOP command during transfer (not recommended)")
            .is_some()
    );
    assert!(harness.query_by_label("Keep alive: command").is_some());
    assert!(
        harness
            .query_by_label("Check for free space before download")
            .is_none()
    );
    harness.state_mut().help.search = "no such thing anywhere".to_owned();
    harness.run_steps(3);
    assert!(
        harness
            .query_by_label("Nothing in the guide matches the search.")
            .is_some()
    );
    harness.state_mut().help.search.clear();

    // Every page in every language: nothing missing, nothing that cannot
    // be drawn.
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        for topic in TOPICS {
            harness.state_mut().help.page = Page::Topic(topic.to_owned());
            harness.run_steps(2);
        }
        for section in Settings::sections() {
            harness.state_mut().help.page = Page::Section(section.id.to_owned());
            harness.run_steps(2);
        }
        harness.state_mut().help.search = "FTP".to_owned();
        harness.run_steps(2);
        harness.state_mut().help.search.clear();
        harness.render().unwrap();
    }

    // F1 opens it as well.
    harness.state_mut().help.open = false;
    harness.run_steps(2);
    harness.key_press(egui::Key::F1);
    harness.run_steps(2);
    assert!(harness.state().help.open);
}
