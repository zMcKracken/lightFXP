// SPDX-License-Identifier: GPL-3.0-or-later

//! The Site Manager with sites kept on disk and passwords in the vault,
//! against an FTP server running inside the test process.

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
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;
use egui_kittest::Harness;
use lightfxp_config::choices::{ConnectionType, DataMode, ListCommand, LoginType};
use lightfxp_config::keeper::{KeeperError, MasterPasswordKeeper, MemoryKeeper};
use lightfxp_config::vault::KdfParameters;
use lightfxp_config::{SiteOverrides, Store};
use lightfxp_engine::service::PaneId;
use lightfxp_gui::live::Live;
use lightfxp_gui::model::Security;
use lightfxp_gui::profile::{Profile, VaultState};
use lightfxp_gui::ui::site_manager::{Section, Selection};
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

fn profile_at(folder: &Path) -> Profile {
    let mut profile = Profile::load(Store::at(folder)).unwrap();
    profile.kdf = QUICK;
    profile
}

fn app_at(folder: &Path) -> App {
    App::with_profile(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
        profile_at(folder),
    )
}

/// An application that keeps nothing and talks to nothing.
fn offline() -> App {
    let mut app = App::demo(Language::English);
    app.profile = Profile::in_memory();
    app.profile.kdf = QUICK;
    app
}

/// Fills in the site being edited and saves it. Returns its identifier.
fn save_site(app: &mut App, name: &str, address: SocketAddr, password: &str) -> String {
    app.site_manager.new_site(&app.i18n);
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = name.to_owned();
        draft.entry.connection = ConnectionType::Ftp;
        draft.addresses = format!("127.0.0.1:{}", address.port());
        draft.entry.user = "tester".to_owned();
        draft.password = password.to_owned();
        draft.entry.options.retry_count = Some(0);
    }
    assert!(
        app.site_manager.save(&mut app.profile, &app.i18n),
        "{:?}",
        app.site_manager.message
    );
    match &app.site_manager.selection {
        Selection::Site(id) => id.clone(),
        other => panic!("a site should be selected, not {other:?}"),
    }
}

#[test]
fn a_site_is_created_saved_and_connected_to_and_survives_a_restart() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::create_dir(remote.path().join("incoming")).unwrap();
    std::fs::write(remote.path().join("incoming/file.bin"), b"data").unwrap();
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("mine.txt"), b"x").unwrap();
    let address = start_server(&runtime, remote.path().to_owned());
    let data = tempfile::tempdir().unwrap();

    let id = {
        let mut harness = harness_for(app_at(data.path()));
        let app = harness.state_mut();
        assert!(matches!(app.profile.vault, VaultState::Absent));
        app.profile.create_vault("master").unwrap();

        let id = save_site(app, "My site", address, "not-a-real-password");
        {
            // The site also names the folders to show on both sides.
            let draft = app.site_manager.draft.as_mut().unwrap();
            draft.entry.remote_path = "/incoming".to_owned();
            draft.entry.local_path = local.path().to_string_lossy().into_owned();
        }
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));

        app.connect_site(PaneId::Right, &id);
        assert!(!app.asks_for_password() && !app.asks_for_master_password());
        wait_until(&mut harness, "the site's listing", |app| {
            names(app, PaneId::Right) == ["file.bin"]
        });
        wait_until(&mut harness, "the local folder beside it", |app| {
            names(app, PaneId::Left) == ["mine.txt"]
        });
        let app = harness.state();
        assert_eq!(app.right.title, "My site");
        assert_eq!(app.right.path, "/incoming");
        assert_eq!(app.right.security, Security::Plain);
        assert!(
            app.log
                .iter()
                .all(|line| !line.text.contains("not-a-real-password"))
        );
        id
    };

    // On disk: the site in readable text without its password, and a vault.
    let sites = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(sites.contains("name = \"My site\""), "{sites}");
    assert!(!sites.contains("not-a-real-password"));
    let vault = std::fs::read(data.path().join("vault.bin")).unwrap();
    let needle = b"not-a-real-password";
    assert!(!vault.windows(needle.len()).any(|window| window == needle));

    // A new run: the site is there, its password only after unlocking.
    let mut harness = harness_for(app_at(data.path()));
    let app = harness.state_mut();
    assert!(matches!(app.profile.vault, VaultState::Locked));
    assert_eq!(app.profile.book.site(&id).unwrap().name, "My site");

    app.connect_site(PaneId::Right, &id);
    assert!(
        app.asks_for_master_password(),
        "the password is behind the vault"
    );
    app.answer_master_password(Some("wrong"));
    assert!(
        app.asks_for_master_password(),
        "a wrong master password asks again"
    );
    harness.step();
    harness.state_mut().answer_master_password(Some("master"));
    assert!(!harness.state().asks_for_master_password());
    wait_until(&mut harness, "the listing after unlocking", |app| {
        names(app, PaneId::Right) == ["file.bin"]
    });
}

#[test]
fn giving_up_on_the_master_password_still_lets_the_site_password_be_typed() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.txt"), b"x").unwrap();
    let address = start_server(&runtime, remote.path().to_owned());
    let data = tempfile::tempdir().unwrap();
    let id = {
        let mut app = app_at(data.path());
        app.profile.create_vault("master").unwrap();
        save_site(&mut app, "Site", address, "stored")
    };

    let mut harness = harness_for(app_at(data.path()));
    let app = harness.state_mut();
    app.connect_site(PaneId::Right, &id);
    assert!(app.asks_for_master_password());
    app.answer_master_password(None);
    assert!(!app.asks_for_master_password());
    assert!(
        app.asks_for_password(),
        "the site's own password is asked instead"
    );
    harness.step();
    harness
        .state_mut()
        .answer_password(Some((String::new(), "typed".to_owned())));
    wait_until(&mut harness, "the listing", |app| {
        names(app, PaneId::Right) == ["readme.txt"]
    });
}

#[test]
fn a_site_that_prompts_asks_once_per_run_and_stores_nothing() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.txt"), b"x").unwrap();
    let address = start_server(&runtime, remote.path().to_owned());
    let data = tempfile::tempdir().unwrap();

    let mut harness = harness_for(app_at(data.path()));
    let id = {
        let app = harness.state_mut();
        app.profile.create_vault("master").unwrap();
        let id = save_site(app, "Asks", address, "typed-in-the-editor");
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.login = LoginType::Prompt;
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));
        let entry = app.profile.book.site(&id).unwrap().clone();
        assert_eq!(
            app.profile.password_of(&entry),
            None,
            "a site that prompts keeps no password, even one typed before the change"
        );
        id
    };

    harness.state_mut().connect_site(PaneId::Right, &id);
    assert!(harness.state().asks_for_password());
    assert_eq!(
        harness.state().right.security,
        Security::Offline,
        "nothing sent yet"
    );
    harness.step();
    harness
        .state_mut()
        .answer_password(Some((String::new(), "secret".to_owned())));
    wait_until(&mut harness, "the listing", |app| {
        names(app, PaneId::Right) == ["readme.txt"]
    });

    // The second time in the same run it is not asked again.
    harness.state_mut().connect_site(PaneId::Left, &id);
    assert!(!harness.state().asks_for_password());
    wait_until(&mut harness, "the second listing", |app| {
        names(app, PaneId::Left) == ["readme.txt"]
    });

    // Giving up connects to nothing.
    let mut harness = harness_for(app_at(data.path()));
    harness.state_mut().profile.unlock("master").unwrap();
    harness.state_mut().connect_site(PaneId::Right, &id);
    assert!(harness.state().asks_for_password(), "a new run asks again");
    harness.state_mut().answer_password(None);
    for _ in 0..5 {
        harness.step();
    }
    assert_eq!(harness.state().right.security, Security::Offline);
}

#[test]
fn an_anonymous_site_and_a_site_without_a_user_name() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    std::fs::write(remote.path().join("readme.txt"), b"x").unwrap();
    let address = start_server(&runtime, remote.path().to_owned());

    let mut app = App::live(
        Language::English,
        Live::start(egui::Context::default()).unwrap(),
    );
    app.profile.kdf = QUICK;
    app.profile.settings.general.anonymous_email = "guest@example.org".to_owned();
    let anonymous = save_site(&mut app, "Anonymous", address, "");
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.login = LoginType::Anonymous;
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    }
    let nameless = save_site(&mut app, "No user", address, "");
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.user.clear();
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    }
    let mut harness = harness_for(app);

    harness.state_mut().connect_site(PaneId::Right, &anonymous);
    assert!(
        !harness.state().asks_for_password(),
        "anonymous logins need nothing"
    );
    wait_until(&mut harness, "the anonymous listing", |app| {
        names(app, PaneId::Right) == ["readme.txt"]
    });
    let log = &harness.state().log;
    assert!(log.iter().any(|line| line.text == "USER anonymous"));
    assert!(
        log.iter()
            .all(|line| !line.text.contains("guest@example.org")),
        "it is a password"
    );

    harness.state_mut().connect_site(PaneId::Left, &nameless);
    assert!(
        harness.state().asks_for_password(),
        "a blank user name is asked for"
    );
    harness.step();
    harness
        .state_mut()
        .answer_password(Some(("typed-user".to_owned(), "pw".to_owned())));
    wait_until(&mut harness, "the second listing", |app| {
        names(app, PaneId::Left) == ["readme.txt"]
    });
    assert!(
        harness
            .state()
            .log
            .iter()
            .any(|line| line.text == "USER typed-user")
    );
}

#[test]
fn quick_connections_join_the_history() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let address = start_server(&runtime, remote.path().to_owned());
    let data = tempfile::tempdir().unwrap();
    {
        let mut harness = harness_for(app_at(data.path()));
        let app = harness.state_mut();
        app.profile.settings.site.retry_count = 0;
        app.profile.create_vault("master").unwrap();
        app.quick_connect = format!(
            "ftp://tester:not-a-real-password@127.0.0.1:{}/",
            address.port()
        );
        app.connect();
        wait_until(&mut harness, "the connection", |app| {
            app.right.security == Security::Plain
        });
    }
    let mut profile = profile_at(data.path());
    assert_eq!(profile.book.quick_connect.len(), 1);
    let entry = profile.book.quick_connect[0].clone();
    assert_eq!(entry.user, "tester");
    profile.unlock("master").unwrap();
    assert_eq!(
        profile.password_of(&entry).as_deref(),
        Some("not-a-real-password")
    );
    let text = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(!text.contains("not-a-real-password"));

    // With the history turned off nothing is remembered.
    let other = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(other.path()));
    let app = harness.state_mut();
    app.profile.settings.general.quick_connect_history = 0;
    app.quick_connect = format!("ftp://tester@127.0.0.1:{}/", address.port());
    app.connect();
    assert!(app.profile.book.quick_connect.is_empty());
    assert!(!other.path().join("sites.toml").exists());
}

// ---- The Site Manager on its own, without a server -------------------------

#[test]
fn what_is_typed_is_checked_before_saving() {
    let mut app = offline();
    let manager = &mut app.site_manager;
    manager.new_site(&app.i18n);
    let draft = manager.draft.as_mut().unwrap();
    assert!(draft.is_new && draft.is_dirty());

    draft.entry.name = "  ".to_owned();
    assert!(!manager.save(&mut app.profile, &app.i18n));
    assert_eq!(manager.message.as_deref(), Some("A name is needed."));

    manager.draft.as_mut().unwrap().entry.name = "Site".to_owned();
    assert!(!manager.save(&mut app.profile, &app.i18n), "no address yet");
    assert!(manager.message.as_deref().unwrap().contains("address"));

    for bad in ["host:port", ":21", "ok.example.org\nhost:99999"] {
        manager.draft.as_mut().unwrap().addresses = bad.to_owned();
        assert!(!manager.save(&mut app.profile, &app.i18n), "{bad}");
    }
    manager.draft.as_mut().unwrap().addresses =
        "  one.example.org \n\n[2001:db8::1]:2121\n".to_owned();
    for bad in ["0", "70000", "ftp", "-1"] {
        manager.draft.as_mut().unwrap().port = bad.to_owned();
        assert!(!manager.save(&mut app.profile, &app.i18n), "{bad}");
        assert!(manager.message.as_deref().unwrap().contains("port"));
    }
    manager.draft.as_mut().unwrap().port = " 1337 ".to_owned();
    assert!(
        manager.save(&mut app.profile, &app.i18n),
        "{:?}",
        manager.message
    );
    assert_eq!(manager.message.as_deref(), Some("Saved."));
    assert!(
        app.profile.book.sites.len() == 1,
        "nothing was added by the failed attempts"
    );

    let site = &app.profile.book.sites[0];
    assert_eq!(site.addresses, ["one.example.org", "[2001:db8::1]:2121"]);
    assert_eq!(site.port, 1337);
    assert_eq!(
        site.endpoints(),
        [
            ("one.example.org".to_owned(), 1337),
            ("2001:db8::1".to_owned(), 2121)
        ]
    );
    let draft = manager.draft.as_ref().unwrap();
    assert!(!draft.is_new && !draft.is_dirty());

    // A second site of the same name in the same place is refused.
    manager.new_site(&app.i18n);
    let draft = manager.draft.as_mut().unwrap();
    draft.entry.name = "Site".to_owned();
    draft.addresses = "h".to_owned();
    assert!(!manager.save(&mut app.profile, &app.i18n));
    assert!(manager.message.as_deref().unwrap().contains("already"));
    assert_eq!(app.profile.book.sites.len(), 1);
}

#[test]
fn unsaved_changes_are_asked_about_or_saved_as_the_preferences_say() {
    let mut app = offline();
    let add = |app: &mut App, name: &str| {
        app.site_manager.new_site(&app.i18n);
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = name.to_owned();
        draft.addresses = "host.example.org".to_owned();
        assert!(app.site_manager.save(&mut app.profile, &app.i18n));
        match &app.site_manager.selection {
            Selection::Site(id) => id.clone(),
            other => panic!("{other:?}"),
        }
    };
    let (first, second) = (add(&mut app, "first"), add(&mut app, "second"));

    // Nothing changed: moving on is immediate.
    app.site_manager
        .go_to(&mut app.profile, &app.i18n, Selection::Site(first.clone()));
    assert_eq!(app.site_manager.selection, Selection::Site(first.clone()));

    // Changed, and FlashFXP's "Saves site changes" prompt is on: it waits.
    assert!(app.profile.settings.confirmations.save_site_changes);
    app.site_manager.draft.as_mut().unwrap().entry.notes = "edited".to_owned();
    app.site_manager
        .go_to(&mut app.profile, &app.i18n, Selection::Site(second.clone()));
    assert_eq!(
        app.site_manager.selection,
        Selection::Site(first.clone()),
        "still here"
    );
    assert_eq!(
        app.site_manager.pending,
        Some(Selection::Site(second.clone()))
    );
    assert_eq!(
        app.profile.book.site(&first).unwrap().notes,
        "",
        "not saved behind the user's back"
    );

    // Discarding goes on without saving.
    app.site_manager
        .select(&app.profile, Selection::Site(second.clone()));
    assert_eq!(app.profile.book.site(&first).unwrap().notes, "");
    assert_eq!(app.site_manager.pending, None);

    // With the prompt off, changes are saved on the way out.
    app.profile.settings.confirmations.save_site_changes = false;
    app.site_manager.draft.as_mut().unwrap().entry.notes = "kept".to_owned();
    app.site_manager
        .go_to(&mut app.profile, &app.i18n, Selection::Site(first.clone()));
    assert_eq!(app.site_manager.selection, Selection::Site(first));
    assert_eq!(app.profile.book.site(&second).unwrap().notes, "kept");
}

#[test]
fn duplicating_and_deleting_carry_the_password_along() {
    let mut app = offline();
    app.profile.create_vault("master").unwrap();
    app.site_manager.new_site(&app.i18n);
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = "original".to_owned();
        draft.addresses = "host.example.org".to_owned();
        draft.password = "hunter2".to_owned();
    }
    assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    let original = app.profile.book.sites[0].clone();
    assert_eq!(
        app.site_manager.draft.as_ref().unwrap().password,
        "hunter2",
        "the editor shows the stored password"
    );

    app.site_manager.duplicate(&mut app.profile, &app.i18n);
    assert_eq!(app.profile.book.sites.len(), 2);
    let copy = app.profile.book.sites[1].clone();
    assert_eq!(copy.name, "original (2)");
    assert_eq!(app.profile.password_of(&copy).as_deref(), Some("hunter2"));
    assert_eq!(app.site_manager.selection, Selection::Site(copy.id.clone()));

    app.site_manager.delete(&mut app.profile, &app.i18n);
    assert_eq!(app.profile.book.sites.len(), 1);
    assert_eq!(
        app.profile.password_of(&copy),
        None,
        "the secret went with the site"
    );
    assert_eq!(
        app.profile.password_of(&original).as_deref(),
        Some("hunter2")
    );
    assert_eq!(app.site_manager.selection, Selection::Nothing);

    // Emptying the password field forgets the stored one.
    app.site_manager
        .select(&app.profile, Selection::Site(original.id.clone()));
    app.site_manager.draft.as_mut().unwrap().password.clear();
    assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    assert_eq!(app.profile.password_of(&original), None);
}

#[test]
fn groups_are_created_renamed_given_options_and_deleted_with_their_sites() {
    let mut app = offline();
    app.site_manager.new_group(&mut app.profile, &app.i18n);
    app.site_manager.select(&app.profile, Selection::Nothing);
    app.site_manager.new_group(&mut app.profile, &app.i18n);
    assert_eq!(
        app.profile.book.groups_in(&[]),
        ["New Group", "New Group (2)"]
    );

    // A site created while a group is selected lands in it.
    let group = vec!["New Group".to_owned()];
    app.site_manager
        .select(&app.profile, Selection::Group(group.clone()));
    app.site_manager.new_site(&app.i18n);
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        assert_eq!(draft.entry.group, group);
        draft.entry.name = "inside".to_owned();
        draft.addresses = "host.example.org".to_owned();
    }
    assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    let id = app.profile.book.sites[0].id.clone();

    // Rename the group and give it options: the site follows and inherits.
    app.site_manager
        .select(&app.profile, Selection::Group(group));
    {
        let draft = app.site_manager.group.as_mut().unwrap();
        draft.name = "Scene".to_owned();
        draft.options = SiteOverrides {
            data_mode: Some(DataMode::Active),
            list_command: Some(ListCommand::StatL),
            ..SiteOverrides::default()
        };
    }
    assert!(
        app.site_manager.save(&mut app.profile, &app.i18n),
        "{:?}",
        app.site_manager.message
    );
    let scene = vec!["Scene".to_owned()];
    assert_eq!(app.site_manager.selection, Selection::Group(scene.clone()));
    let site = app.profile.book.site(&id).unwrap();
    assert_eq!(site.group, scene);
    let options = app
        .profile
        .book
        .options_for(&app.profile.settings.site, site);
    assert_eq!(
        (options.data_mode, options.list_command),
        (DataMode::Active, ListCommand::StatL)
    );

    // A name already taken is refused.
    app.site_manager.group.as_mut().unwrap().name = "New Group (2)".to_owned();
    assert!(!app.site_manager.save(&mut app.profile, &app.i18n));
    app.site_manager
        .select(&app.profile, Selection::Group(scene));

    app.site_manager.delete(&mut app.profile, &app.i18n);
    assert_eq!(app.profile.book.groups_in(&[]), ["New Group (2)"]);
    assert!(
        app.profile.book.sites.is_empty(),
        "the sites inside went too"
    );
}

#[test]
fn a_certificate_approved_for_a_stored_site_is_kept_with_the_site() {
    // The approval itself needs a TLS server and is covered in the lab; here,
    // what "Reset" in the editor does to the stored approvals.
    let mut app = offline();
    app.site_manager.new_site(&app.i18n);
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = "tls".to_owned();
        draft.addresses = "host.example.org".to_owned();
        draft.entry.trusted_certificates = vec!["AA:BB".to_owned()];
    }
    assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    assert_eq!(app.profile.book.sites[0].trusted_certificates, ["AA:BB"]);
    app.site_manager
        .draft
        .as_mut()
        .unwrap()
        .entry
        .trusted_certificates
        .clear();
    assert!(app.site_manager.save(&mut app.profile, &app.i18n));
    assert!(app.profile.book.sites[0].trusted_certificates.is_empty());
}

#[test]
fn every_part_of_the_window_draws_in_every_language() {
    for language in Language::ALL {
        let mut app = App::demo(language);
        app.profile.kdf = QUICK;
        app.site_manager.open = true;
        let mut harness = harness_for(app);
        for section in [
            Section::General,
            Section::Ftp,
            Section::Tls,
            Section::Transfer,
            Section::Connection,
        ] {
            harness.state_mut().site_manager.section = section;
            harness.run_steps(3);
        }
        // A search shows every section at once.
        harness.state_mut().site_manager.option_search = "a".to_owned();
        harness.run_steps(3);
        harness.state_mut().site_manager.option_search.clear();

        // A group, a new site, the question about unsaved changes.
        {
            let app = harness.state_mut();
            app.site_manager
                .select(&app.profile, Selection::Group(vec!["Lab".to_owned()]));
        }
        harness.run_steps(3);
        {
            let app = harness.state_mut();
            app.site_manager.new_site(&app.i18n);
            let first = app.profile.book.sites[0].id.clone();
            app.site_manager
                .go_to(&mut app.profile, &app.i18n, Selection::Site(first));
            assert!(app.site_manager.pending.is_some());
        }
        harness.run_steps(3);

        // The two password questions.
        {
            let app = harness.state_mut();
            let first = app.profile.book.sites[0].id.clone();
            app.connect_site(PaneId::Right, &first);
            assert!(app.asks_for_password());
        }
        harness.run_steps(3);
        harness.state_mut().answer_password(None);
        harness.run_steps(2);
    }
}

/// A keeper the test can look into after handing it to the application.
struct Shared(std::sync::Arc<MemoryKeeper>);

impl MasterPasswordKeeper for Shared {
    fn fetch(&self) -> Result<Option<String>, KeeperError> {
        self.0.fetch()
    }
    fn keep(&self, password: &str) -> Result<(), KeeperError> {
        self.0.keep(password)
    }
    fn forget(&self) -> Result<(), KeeperError> {
        self.0.forget()
    }
}

#[test]
fn ticking_remember_makes_the_next_run_unlock_by_itself() {
    let data = tempfile::tempdir().unwrap();
    let keeper = std::sync::Arc::new(MemoryKeeper::default());
    let run = |keeper: &std::sync::Arc<MemoryKeeper>| {
        let mut profile = profile_at(data.path()).with_keeper(Box::new(Shared(keeper.clone())));
        // What the application does when it starts.
        profile.unlock_from_keeper();
        let mut app = App::demo(Language::English);
        app.profile = profile;
        app
    };

    // First run: the vault is created without the box ticked. Nothing is kept.
    let mut app = run(&keeper);
    app.open_vault_prompt();
    app.answer_master_password(Some("master"));
    assert!(app.profile.vault_is_open());
    assert_eq!(keeper.fetch().unwrap(), None);

    // Second run: it asks; this time the box is ticked.
    let mut app = run(&keeper);
    assert!(!app.profile.vault_is_open());
    app.open_vault_prompt();
    app.set_remember_master_password(true);
    app.answer_master_password(Some("wrong"));
    assert_eq!(
        keeper.fetch().unwrap(),
        None,
        "a wrong password is never kept"
    );
    app.set_remember_master_password(true);
    app.answer_master_password(Some("master"));
    assert!(app.profile.vault_is_open());
    assert_eq!(keeper.fetch().unwrap().as_deref(), Some("master"));

    // Third run: no question.
    let mut app = run(&keeper);
    assert!(app.profile.vault_is_open());
    // Unticking the box takes the password back.
    app.open_vault_prompt();
    app.set_remember_master_password(false);
    app.answer_master_password(Some("master"));
    assert_eq!(keeper.fetch().unwrap(), None);

    // Fourth run: it asks again.
    assert!(!run(&keeper).profile.vault_is_open());
}

#[test]
fn a_system_that_cannot_remember_still_unlocks_and_says_why() {
    let data = tempfile::tempdir().unwrap();
    let mut app = App::demo(Language::English);
    app.profile =
        profile_at(data.path()).with_keeper(Box::new(MemoryKeeper::broken("no session bus")));
    app.open_vault_prompt();
    app.set_remember_master_password(true);
    app.answer_master_password(Some("master"));
    assert!(
        app.profile.vault_is_open(),
        "the vault was created all the same"
    );
    assert!(!app.profile.settings.general.unlock_from_keyring);
    let mut harness = harness_for(app);
    harness.run_steps(2);
}

#[test]
fn an_sftp_site_shows_its_private_key_and_its_host_keys_and_can_forget_them() {
    use egui_kittest::kittest::Queryable;

    for language in Language::ALL {
        let mut app = App::demo(language);
        app.profile = Profile::in_memory();
        app.profile.kdf = QUICK;
        app.site_manager.open = true;
        app.site_manager.new_site(&app.i18n);
        {
            let draft = app.site_manager.draft.as_mut().unwrap();
            draft.entry.name = "box".to_owned();
            draft.entry.connection = ConnectionType::Sftp;
            draft.addresses = "ssh.example.org".to_owned();
            draft.entry.user = "me".to_owned();
            draft.entry.login = LoginType::Key;
            draft.entry.private_key = "work".to_owned();
            draft.entry.trusted_host_keys = vec![
                "ssh-ed25519 SHA256:one".to_owned(),
                "ssh-rsa SHA256:two".to_owned(),
            ];
        }
        let private_key = app.i18n.t("sites-field-private-key");
        let host_keys = app.i18n.t("sites-field-host-keys");
        let certificates = app.i18n.t("sites-field-certificates");
        let mut harness = harness_for(app);

        // The key is asked for only by the login type that uses one.
        harness.state_mut().site_manager.section = Section::General;
        harness.run_steps(3);
        assert!(
            harness.query_by_label(&private_key).is_some(),
            "{language:?}"
        );
        harness
            .state_mut()
            .site_manager
            .draft
            .as_mut()
            .unwrap()
            .entry
            .login = LoginType::Normal;
        harness.run_steps(3);
        assert!(
            harness.query_by_label(&private_key).is_none(),
            "{language:?}"
        );

        // Where an FTP site has its certificate, an SFTP site has its host keys.
        harness.state_mut().site_manager.section = Section::Tls;
        harness.run_steps(3);
        assert!(harness.query_by_label(&host_keys).is_some(), "{language:?}");
        assert!(
            harness.query_by_label(&certificates).is_none(),
            "{language:?}"
        );
        // The button is named after its row: "Host key", saying "Forget".
        harness.get_by_label(&host_keys).click();
        harness.run_steps(3);
        let draft = harness.state().site_manager.draft.as_ref().unwrap();
        assert!(
            draft.entry.trusted_host_keys.is_empty(),
            "{language:?}: forgetting is how a site whose key changed is reached again"
        );

        harness
            .state_mut()
            .site_manager
            .draft
            .as_mut()
            .unwrap()
            .entry
            .connection = ConnectionType::FtpExplicitTls;
        harness.run_steps(3);
        assert!(harness.query_by_label(&host_keys).is_none(), "{language:?}");
        assert!(
            harness.query_by_label(&certificates).is_some(),
            "{language:?}"
        );
    }
}

#[test]
fn every_per_site_option_can_be_reached_and_set_in_the_site_manager() {
    use egui_kittest::kittest::Queryable;
    use lightfxp_config::SiteOptions;
    use lightfxp_gui::ui::site_manager::WRITTEN_OUT;

    let mut app = App::demo(Language::English);
    app.profile = Profile::in_memory();
    app.profile.kdf = QUICK;
    app.site_manager.open = true;
    app.site_manager.new_site(&app.i18n);
    {
        let draft = app.site_manager.draft.as_mut().unwrap();
        draft.entry.name = "everything".to_owned();
        draft.addresses = "host.example.org".to_owned();
    }
    let mut harness = harness_for(app);

    // The options with a row written for them have one; all the others
    // are found by the label the Preferences give them.
    for written in WRITTEN_OUT {
        assert!(SiteOptions::KEYS.contains(&written), "{written} exists");
    }
    let mut drawn = 0;
    for key in SiteOptions::KEYS {
        if WRITTEN_OUT.contains(key) {
            continue;
        }
        let label = harness.state().i18n.t(&format!("opt-site-{key}"));
        harness.state_mut().site_manager.option_search = label.clone();
        harness.run_steps(2);
        assert!(
            harness.query_all_by_label(&label).next().is_some(),
            "`{label}` ({key}) is not in the Site Manager"
        );
        drawn += 1;
    }
    assert_eq!(drawn, SiteOptions::KEYS.len() - WRITTEN_OUT.len());
    assert!(
        drawn > 30,
        "{drawn} options are drawn from their description"
    );

    // Each tab draws, the SFTP one included.
    harness.state_mut().site_manager.option_search.clear();
    for section in Section::ALL {
        harness.state_mut().site_manager.section = section;
        harness.run_steps(2);
    }

    // One of them set through its widgets: "Custom" takes the inherited
    // value as a start, and the site then has a value of its own.
    let own = |app: &App| {
        app.site_manager
            .draft
            .as_ref()
            .unwrap()
            .entry
            .options
            .clone()
    };
    assert_eq!(own(harness.state()).cache_expiry_minutes, None);
    let label = harness.state().i18n.t("opt-site-cache_expiry_minutes");
    harness.state_mut().site_manager.option_search = label.clone();
    harness.run_steps(2);
    harness
        .query_all_by_label(&label)
        .next()
        .expect("the switch comes first")
        .click();
    harness.run_steps(2);
    assert_eq!(own(harness.state()).cache_expiry_minutes, Some(30));

    // A yes-or-no option left to the group or the preferences, then set.
    assert_eq!(own(harness.state()).sftp_compression, None);
    {
        let draft = harness.state_mut().site_manager.draft.as_mut().unwrap();
        draft.entry.options.sftp_compression = Some(true);
        draft.entry.options.sftp_ciphers = Some(vec!["aes256-ctr".to_owned()]);
    }
    harness.state_mut().site_manager.section = Section::Sftp;
    harness.state_mut().site_manager.option_search.clear();
    harness.run_steps(3);
    let options = own(harness.state());
    assert_eq!(
        options.sftp_compression,
        Some(true),
        "drawing changes nothing"
    );
    assert_eq!(options.sftp_ciphers, Some(vec!["aes256-ctr".to_owned()]));
    assert_eq!(options.cache_expiry_minutes, Some(30));
}

#[test]
fn a_flashfxp_folder_is_imported_from_the_sites_menu() {
    use lightfxp_import::password;

    let from = tempfile::tempdir().unwrap();
    let pass = password::encode("imported-secret", 0x21);
    std::fs::write(
        from.path().join("Sites.dat"),
        format!(
            "[Scene\u{3}one]\r\nIP=one.example.org\r\nport=1337\r\nuser=tester\r\npass={pass}\r\nSSL=1\r\n\
             [Open]\r\nIP=open.example.org\r\nport=21\r\nuser=anonymous\r\n"
        ),
    )
    .unwrap();
    std::fs::write(
        from.path().join("night.fqf"),
        [
            "0",
            "0",
            "-",
            "\u{2}Scene\u{3}one",
            "C:\\up\\a.bin",
            "/in/a.bin",
            "5",
        ]
        .join("\u{1}"),
    )
    .unwrap();
    let folder = from.path().to_str().unwrap().to_owned();
    let data = tempfile::tempdir().unwrap();

    let mut harness = harness_for(app_at(data.path()));
    harness.state_mut().open_import();
    harness.run_steps(2);

    // A folder that is not FlashFXP's is said to be so.
    harness
        .state_mut()
        .import_look(data.path().to_str().unwrap());
    assert!(
        harness.state().import_report()[0].contains("no FlashFXP data"),
        "{:?}",
        harness.state().import_report()
    );
    harness.state_mut().import_apply();
    assert!(
        harness.state().profile.book.sites.is_empty(),
        "nothing to import"
    );

    // Looking says what is there, and what is not understood, and writes nothing.
    harness.state_mut().import_look(&folder);
    let report = harness.state().import_report().to_vec();
    assert_eq!(report[0], "Found: 2 sites, 0 quick connections, 1 queues.");
    assert!(
        report[1].contains("Sites.dat") && report[1].contains("SSL"),
        "{report:?}"
    );
    assert!(harness.state().profile.book.sites.is_empty());
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);

    // Without a vault the sites come over and the password stays behind.
    harness.state_mut().import_apply();
    harness.run_steps(2);
    let app = harness.state();
    let report = app.import_report().to_vec();
    assert!(
        report
            .iter()
            .any(|line| line.starts_with("Imported 2 sites.")),
        "{report:?}"
    );
    assert!(
        report
            .iter()
            .any(|line| line.contains("1 passwords were not imported")),
        "{report:?}"
    );
    assert!(!report.iter().any(|line| line.contains("imported-secret")));
    let one = app
        .profile
        .book
        .sites
        .iter()
        .find(|site| site.name == "one")
        .unwrap();
    assert_eq!(one.group, ["Scene"]);
    assert!(app.profile.password_of(one).is_none());
    assert!(data.path().join("queues/night.queue.toml").exists());
    let on_disk = std::fs::read_to_string(data.path().join("sites.toml")).unwrap();
    assert!(on_disk.contains("one.example.org") && !on_disk.contains("imported-secret"));

    // With the vault open, in a fresh profile, the password is kept in it.
    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));
    let app = harness.state_mut();
    app.profile.create_vault("master").unwrap();
    app.open_import();
    app.import_look(&folder);
    app.import_apply();
    harness.run_steps(2);
    let app = harness.state();
    let one = app
        .profile
        .book
        .sites
        .iter()
        .find(|site| site.name == "one")
        .unwrap();
    assert_eq!(
        app.profile.password_of(one).as_deref(),
        Some("imported-secret")
    );
    assert!(
        app.import_report()
            .iter()
            .any(|line| line == "Imported 2 sites. 1 passwords are now in the vault."),
        "{:?}",
        app.import_report()
    );

    // Importing the same folder again replaces nothing.
    harness.state_mut().import_look(&folder);
    harness.state_mut().import_apply();
    let app = harness.state();
    assert_eq!(app.profile.book.sites.len(), 2);
    assert!(
        app.import_report()
            .iter()
            .any(|line| line.starts_with("Left out: Scene / one")),
        "{:?}",
        app.import_report()
    );
}

#[test]
fn a_proxy_that_asks_for_its_password_is_asked_once_per_run() {
    use lightfxp_config::choices::ProxyChoice;
    use lightfxp_config::settings::Proxy;

    let data = tempfile::tempdir().unwrap();
    let mut app = app_at(data.path());
    app.profile.settings.proxies.profiles = vec![Proxy {
        name: "gate".to_owned(),
        kind: 3,
        // Nothing listens here: the connection fails at once, which is
        // all this test needs after the question.
        host: "127.0.0.1".to_owned(),
        port: 1,
        user: "me".to_owned(),
        prompt_for_password: true,
    }];
    app.profile.create_vault("master").unwrap();
    let id = save_site(&mut app, "behind", "127.0.0.1:1".parse().unwrap(), "pw");
    {
        let site = app.profile.book.site_mut(&id).unwrap();
        site.proxy = ProxyChoice::Named("gate".to_owned());
    }
    let mut harness = harness_for(app);

    harness.state_mut().connect_site(PaneId::Right, &id);
    assert!(harness.state().asks_for_proxy_password());
    assert!(
        !harness.state().asks_for_password(),
        "the site's own is known"
    );
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);

    // Giving up asks nothing more and remembers nothing.
    harness.state_mut().answer_proxy_password(None);
    assert!(!harness.state().asks_for_proxy_password());
    harness.state_mut().connect_site(PaneId::Right, &id);
    assert!(harness.state().asks_for_proxy_password());

    // Answered: the connection is attempted, and the next one does not ask.
    harness
        .state_mut()
        .answer_proxy_password(Some("gate-secret"));
    assert!(!harness.state().asks_for_proxy_password());
    wait_until(
        &mut harness,
        "the attempt through the proxy to fail",
        |app| app.log.iter().any(|line| line.text.contains("127.0.0.1:1")),
    );
    harness.state_mut().connect_site(PaneId::Right, &id);
    assert!(
        !harness.state().asks_for_proxy_password(),
        "remembered until the application closes"
    );
    // It is nowhere on disk.
    for file in ["settings.toml", "sites.toml"] {
        let text = std::fs::read_to_string(data.path().join(file)).unwrap_or_default();
        assert!(!text.contains("gate-secret"), "{file}");
    }
    assert_eq!(harness.state().profile.secret("proxy/gate"), None);
}

#[test]
fn keys_are_made_imported_shown_and_deleted_in_the_key_manager() {
    use egui_kittest::kittest::Queryable;
    use lightfxp_sftp::keys::{self, KeyKind};

    let data = tempfile::tempdir().unwrap();
    let mut harness = harness_for(app_at(data.path()));

    // Keys live in the vault: without one the window says so, and nothing
    // can be made.
    harness.state_mut().open_key_manager();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label("Keys are kept in the vault: unlock it, or create it, to manage them.")
            .is_some()
    );
    assert!(!harness.state_mut().generate_key("early", KeyKind::Ed25519));
    assert!(harness.state().profile.key_names().is_empty());

    harness.state_mut().profile.create_vault("master").unwrap();
    for language in Language::ALL {
        harness.state_mut().i18n.set_language(language);
        harness.run_steps(2);
    }
    harness.state_mut().i18n.set_language(Language::English);
    harness.run_steps(2);
    assert!(harness.query_by_label("No keys yet.").is_some());

    // A new key, of the kind recommended.
    assert!(harness.state_mut().generate_key(" work ", KeyKind::Ed25519));
    assert_eq!(harness.state().profile.key_names(), ["work"]);
    assert_eq!(
        harness.state().key_manager_message(),
        Some("Key work is in the vault.")
    );
    let public = harness.state().public_key("work").unwrap();
    assert!(
        public.starts_with("ssh-ed25519 ") && public.ends_with(" work"),
        "{public}"
    );

    // A name is needed, and a name that is taken is not given to another key.
    assert!(!harness.state_mut().generate_key("  ", KeyKind::Ed25519));
    assert_eq!(
        harness.state().key_manager_message(),
        Some("The key needs a name.")
    );
    assert!(!harness.state_mut().generate_key("work", KeyKind::EcdsaP256));
    assert_eq!(
        harness.state().key_manager_message(),
        Some("There is already a key with this name.")
    );
    assert_eq!(
        harness.state().public_key("work").unwrap(),
        public,
        "untouched"
    );

    // A key file from elsewhere, locked with a passphrase.
    let file = data.path().join("id_from_elsewhere");
    let private = keys::generate(KeyKind::EcdsaP256, "elsewhere").unwrap();
    std::fs::write(&file, &private).unwrap();
    let path = file.to_str().unwrap();
    assert!(harness.state_mut().import_key("laptop", path, ""));
    assert_eq!(harness.state().profile.key_names(), ["laptop", "work"]);
    assert_eq!(
        harness.state().public_key("laptop").unwrap(),
        keys::describe(&private).unwrap().public
    );
    // Not a key, and a file that is not there: said, and nothing is kept.
    std::fs::write(&file, "nothing like a key").unwrap();
    assert!(!harness.state_mut().import_key("junk", path, ""));
    assert!(
        !harness
            .state_mut()
            .import_key("gone", "/no/such/key/file", "")
    );
    assert!(
        harness
            .state()
            .key_manager_message()
            .is_some_and(|message| message.contains("/no/such/key/file"))
    );
    assert_eq!(harness.state().profile.key_names(), ["laptop", "work"]);

    // The window lists them, shows a public half on request, and deletes.
    harness.run_steps(2);
    assert!(harness.query_by_label("laptop").is_some());
    harness
        .query_all_by_label("Show public key")
        .next()
        .unwrap()
        .click();
    harness.run_steps(2);
    assert!(
        harness
            .query_by_label(
                "laptop: Public key: copy this line into the authorized keys of the site"
            )
            .is_some()
    );
    harness.state_mut().delete_key("laptop");
    harness.run_steps(2);
    assert_eq!(harness.state().profile.key_names(), ["work"]);
    assert_eq!(harness.state().public_key("laptop"), None);

    // A site that names the key logs in with it: the key is found by name.
    let private_of_work = harness.state().profile.secret("key/work").unwrap();
    assert!(private_of_work.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"));
    let on_disk = std::fs::read(data.path().join("vault.bin")).unwrap();
    assert!(on_disk.len() > 100);
    assert!(
        !on_disk
            .windows(b"OPENSSH PRIVATE KEY".len())
            .any(|window| window == b"OPENSSH PRIVATE KEY"),
        "the key is in the vault encrypted, not as text"
    );

    // Another run finds the key once the vault is unlocked.
    drop(harness);
    let mut app = app_at(data.path());
    assert!(
        app.profile.key_names().is_empty(),
        "locked: nothing is listed"
    );
    app.profile.unlock("master").unwrap();
    assert_eq!(app.profile.key_names(), ["work"]);
    assert_eq!(app.public_key("work").unwrap(), public);
}
