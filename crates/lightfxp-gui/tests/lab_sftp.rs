// SPDX-License-Identifier: GPL-3.0-or-later

//! An SFTP site in the application, against the OpenSSH server of the
//! Docker lab: the question about a host key never seen, and the refusal
//! of one that changed.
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
use lightfxp_config::choices::{ConnectionType, LoginType};
use lightfxp_config::vault::KdfParameters;
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::Security;
use lightfxp_gui::profile::Profile;
use lightfxp_gui::ui::site_manager::Selection;
use lightfxp_gui::{App, Language};

const SFTP: &str = "10.213.77.61";
const HOST_KEY: &str = "ssh-ed25519 SHA256:SFRTL3Jq2+19s2qDUmMaInj8aGeERQYsraLCD/VTFbQ";
const STALE: &str = "ssh-ed25519 SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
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

fn trusted(app: &App, id: &str) -> Vec<String> {
    app.profile.book.site(id).unwrap().trusted_host_keys.clone()
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn a_host_key_is_asked_about_once_kept_with_the_site_and_never_replaced_silently() {
    let data = tempfile::tempdir().unwrap();
    let key_file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../lab/certs/ssh/client_ed25519"
    );

    let id = {
        let mut harness = harness_for(app_at(data.path()));
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        app.site_manager.new_site(&app.i18n);
        {
            let draft = app.site_manager.draft.as_mut().unwrap();
            draft.entry.name = "The box".to_owned();
            draft.entry.connection = ConnectionType::Sftp;
            draft.addresses = SFTP.to_owned();
            draft.entry.user = "tester".to_owned();
            draft.entry.remote_path = "/upload".to_owned();
            draft.password = "tester".to_owned();
            draft.entry.options.retry_count = Some(0);
        }
        assert!(
            app.site_manager.save(&mut app.profile, &app.i18n),
            "{:?}",
            app.site_manager.message
        );
        let Selection::Site(id) = app.site_manager.selection.clone() else {
            panic!("a site should be selected");
        };
        assert!(trusted(app, &id).is_empty());

        // Never seen: asked about, with the key to compare.
        app.connect_site(PaneId::Right, &id);
        wait_until(&mut harness, "the question about the key", |app| {
            app.pending_host_key().is_some()
        });
        assert_eq!(
            harness.state().pending_host_key(),
            Some((HOST_KEY.to_owned(), false))
        );
        assert_eq!(harness.state().right.security, Security::Offline);
        // The question is on screen in every language without falling over.
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.step();
        }
        harness.state_mut().i18n.set_language(Language::English);

        // Declined: nothing is kept, nothing is connected.
        harness.state_mut().answer_host_key(false);
        harness.step();
        assert!(harness.state().pending_host_key().is_none());
        assert!(trusted(harness.state(), &id).is_empty());
        assert_eq!(harness.state().right.security, Security::Offline);

        // Asked again, and accepted: kept with the site, and connected.
        harness.state_mut().connect_site(PaneId::Right, &id);
        wait_until(&mut harness, "the question again", |app| {
            app.pending_host_key().is_some()
        });
        harness.state_mut().answer_host_key(true);
        wait_until(&mut harness, "the connection", |app| {
            app.right.security == Security::Encrypted("SSH".to_owned())
        });
        assert_eq!(harness.state().right.path, "/upload");
        assert_eq!(trusted(harness.state(), &id), [HOST_KEY]);
        id
    };

    // Another run: the key is on disk with the site, and nothing is asked.
    let on_disk = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(on_disk.contains(HOST_KEY), "{on_disk}");
    {
        let mut harness = harness_for(app_at(data.path()));
        harness.state_mut().profile.unlock("master").unwrap();
        harness.state_mut().connect_site(PaneId::Left, &id);
        wait_until(&mut harness, "the connection without a question", |app| {
            assert!(app.pending_host_key().is_none());
            app.left.security == Security::Encrypted("SSH".to_owned())
        });

        // The same site logging in with a key file and no stored password.
        let app = harness.state_mut();
        {
            let site = app.profile.book.site_mut(&id).unwrap();
            site.login = LoginType::Key;
            site.private_key = key_file.to_owned();
        }
        app.profile.save_sites().unwrap();
        let site = app.profile.book.site(&id).unwrap().clone();
        app.profile.forget_secrets(&site).unwrap();
        assert!(app.profile.password_of(&site).is_none());
        app.connect_site(PaneId::Right, &id);
        assert!(
            !app.asks_for_password(),
            "a key is enough: no password is asked for"
        );
        wait_until(&mut harness, "the connection with the key", |app| {
            app.right.security == Security::Encrypted("SSH".to_owned())
        });
    }

    // The site presents another key than the one accepted: said, not asked.
    {
        let mut harness = harness_for(app_at(data.path()));
        let app = harness.state_mut();
        app.profile.unlock("master").unwrap();
        app.profile.book.site_mut(&id).unwrap().trusted_host_keys = vec![STALE.to_owned()];
        app.connect_site(PaneId::Right, &id);
        wait_until(&mut harness, "the warning", |app| {
            app.pending_host_key().is_some()
        });
        assert_eq!(
            harness.state().pending_host_key(),
            Some((HOST_KEY.to_owned(), true))
        );
        for language in Language::ALL {
            harness.state_mut().i18n.set_language(language);
            harness.step();
        }
        // Even "yes" does not accept it from here.
        harness.state_mut().answer_host_key(true);
        for _ in 0..40 {
            harness.step();
            std::thread::sleep(Duration::from_millis(15));
        }
        let app = harness.state();
        assert!(app.pending_host_key().is_none());
        assert_eq!(app.right.security, Security::Offline);
        assert_eq!(trusted(app, &id), [STALE], "the old key is still the one");
        assert!(
            app.log.iter().any(|line| line.text.contains("HAS CHANGED")),
            "it is in the log too"
        );
    }
}
