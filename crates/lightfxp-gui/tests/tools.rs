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
