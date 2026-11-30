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
