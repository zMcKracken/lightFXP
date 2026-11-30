// SPDX-License-Identifier: GPL-3.0-or-later

//! A site with only outdated encryption in the application, against the
//! deliberately old server of the Docker lab: the question that offers the
//! legacy backend in place of a bare "handshake failed".
//!
//! Ignored by default because it needs the containers. Run it with
//! `cargo xtask lab test`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use lightfxp_config::Store;
use lightfxp_config::choices::{ConnectionType, TlsFloor};
use lightfxp_config::vault::KdfParameters;
use lightfxp_engine::LEGACY_TLS_AVAILABLE;
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::Security;
use lightfxp_gui::profile::Profile;
use lightfxp_gui::ui::site_manager::Selection;
use lightfxp_gui::{App, Language};

/// TLS 1.2, but only with cipher suites the default backend does not have:
/// what a DrFTPD on an old Java looks like from outside.
const OLD_CIPHERS: &str = "10.213.77.51:2121";
const QUICK: KdfParameters = KdfParameters {
    memory_kib: 8192,
    passes: 1,
    lanes: 1,
};

fn harness_for(app: App) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(1360.0, 840.0))
        .build_ui_state(|ui, app: &mut App| app.show(ui), app)
}

fn wait_until(harness: &mut Harness<'_, App>, what: &str, mut ready: impl FnMut(&App) -> bool) {
    let started = Instant::now();
    loop {
        harness.step();
        if ready(harness.state()) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "timed out waiting for: {what}"
        );
        std::thread::sleep(Duration::from_millis(15));
    }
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

fn floor(app: &App, id: &str) -> Option<TlsFloor> {
    app.profile
        .book
        .site(id)
        .unwrap()
        .options
        .tls_minimum_version
}

/// Goes on from the question about the encryption to an open pane. The
/// lab's certificate is not one the system trusts, so it is asked about
/// next, as the expired certificate of a real old site would be.
fn accept_and_connect(harness: &mut Harness<'_, App>, pane: PaneId) {
    harness.state_mut().answer_encryption(true);
    wait_until(harness, "the question about the certificate", |app| {
        assert!(app.pending_encryption().is_none(), "asked twice");
        app.pending_certificate().is_some()
    });
    harness.state_mut().answer_certificate(true);
    wait_until(harness, "the connection", |app| {
        let shown = match pane {
            PaneId::Left => &app.left,
            PaneId::Right => &app.right,
        };
        shown.security == Security::Encrypted("TLS 1.2".to_owned())
    });
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn a_site_with_only_old_encryption_is_asked_about_and_the_answer_is_kept_with_it() {
    if !LEGACY_TLS_AVAILABLE {
        eprintln!("built without legacy-tls: nothing to offer");
        return;
    }
    let data = tempfile::tempdir().unwrap();

    let id = {
        let mut harness = harness_for(app_at(data.path()));
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        app.site_manager.new_site(&app.i18n);
        {
            let draft = app.site_manager.draft.as_mut().unwrap();
            draft.entry.name = "Old box".to_owned();
            draft.entry.connection = ConnectionType::FtpExplicitTls;
            draft.addresses = OLD_CIPHERS.to_owned();
            draft.entry.user = "tester".to_owned();
            draft.password = "tester".to_owned();
            // Tried again three times if it were an ordinary failure: the
            // question must come at once instead.
            draft.entry.options.retry_count = Some(3);
        }
        assert!(
            app.site_manager.save(&mut app.profile, &app.i18n),
            "{:?}",
            app.site_manager.message
        );
        let Selection::Site(id) = app.site_manager.selection.clone() else {
            panic!("a site should be selected");
        };
        assert_eq!(floor(app, &id), None);

        app.connect_site(PaneId::Right, &id);
        wait_until(&mut harness, "the question about the encryption", |app| {
            app.pending_encryption().is_some()
        });
        assert_eq!(harness.state().pending_encryption(), Some("10.213.77.51"));
        assert_eq!(harness.state().right.security, Security::Offline);
        // The question is on screen in every language without falling over.
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.step();
        }
        harness.state_mut().i18n.set_language(Language::English);
        harness.render().unwrap();

        // Declined: nothing is kept, nothing is connected.
        harness.state_mut().answer_encryption(false);
        harness.step();
        assert!(harness.state().pending_encryption().is_none());
        assert_eq!(floor(harness.state(), &id), None);
        assert_eq!(harness.state().right.security, Security::Offline);

        // Asked again, and accepted: kept with the site, and connected.
        harness.state_mut().connect_site(PaneId::Right, &id);
        wait_until(&mut harness, "the question again", |app| {
            app.pending_encryption().is_some()
        });
        accept_and_connect(&mut harness, PaneId::Right);
        assert_eq!(floor(harness.state(), &id), Some(TlsFloor::Tls10));
        id
    };

    // Another run: the answer is on disk with the site, where the Site
    // Manager shows it, and the encryption is not asked about again.
    let on_disk = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(on_disk.contains("tls_minimum_version"), "{on_disk}");
    {
        let mut harness = harness_for(app_at(data.path()));
        harness.state_mut().profile.unlock("master").unwrap();
        harness.state_mut().connect_site(PaneId::Left, &id);
        wait_until(&mut harness, "the connection without a question", |app| {
            assert!(app.pending_encryption().is_none());
            app.left.security == Security::Encrypted("TLS 1.2".to_owned())
        });
    }
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn an_address_typed_in_gets_the_same_question_for_that_connection_only() {
    if !LEGACY_TLS_AVAILABLE {
        eprintln!("built without legacy-tls: nothing to offer");
        return;
    }
    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));
    {
        let app = harness.state_mut();
        app.profile.settings.behaviour.quick_connect_in_history = false;
        app.active = PaneId::Right;
        app.quick_connect = format!("ftpes://tester:tester@{OLD_CIPHERS}");
        app.connect();
    }
    wait_until(&mut harness, "the question about the encryption", |app| {
        app.pending_encryption().is_some()
    });
    harness.render().unwrap();
    accept_and_connect(&mut harness, PaneId::Right);
    // Nothing was stored: there is no site to keep the answer with.
    assert!(harness.state().profile.book.sites.is_empty());
}
