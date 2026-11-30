// SPDX-License-Identifier: GPL-3.0-or-later

//! A site with only outdated encryption from the command line, against the
//! deliberately old server of the Docker lab: the refusal says how to go
//! on, and `--legacy-tls` goes on.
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
use std::process::{Command, Output};

/// TLS 1.2, but only with cipher suites the default backend does not have.
const OLD_CIPHERS: &str = "ftpes://tester:tester@10.213.77.51:2121";
const CA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
const SITE: &str = r#"{ site = { key = "old", name = "Old box" } }"#;

/// Runs the program with a data folder of its own, so that nothing of the
/// person running the tests is read or written.
fn lightfxp(data: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lightfxp"))
        .args(["--ca", CA])
        .args(arguments)
        .env("LIGHTFXP_HOME", data)
        .env_remove("LIGHTFXP_MASTER_PASSWORD")
        .output()
        .expect("the program runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn a_listing_is_refused_with_the_way_to_go_on_and_then_goes_on() {
    if !cfg!(feature = "legacy-tls") {
        eprintln!("built without legacy-tls: nothing to offer");
        return;
    }
    let data = tempfile::tempdir().unwrap();
    let address = format!("{OLD_CIPHERS}/");

    let output = lightfxp(data.path(), &["ls", &address]);
    assert!(!output.status.success());
    let said = text(&output.stderr);
    assert!(said.contains("no longer considered secure"), "{said}");
    assert!(said.contains("--legacy-tls"), "{said}");

    let output = lightfxp(data.path(), &["--legacy-tls", "ls", &address]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains("welcome.msg"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn a_queue_is_refused_with_the_way_to_go_on_and_then_runs() {
    if !cfg!(feature = "legacy-tls") {
        eprintln!("built without legacy-tls: nothing to offer");
        return;
    }
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    // Tried again three times if it were an ordinary failure.
    std::fs::write(
        data.path().join("settings.toml"),
        "[site]\nretry_count = 3\nretry_delay_seconds = 30\n",
    )
    .unwrap();
    let here = local.path().display().to_string();
    let queue = data.path().join("down.queue.toml");
    std::fs::write(
        &queue,
        format!(
            r#"
            [[items]]
            kind = "transfer"
            source = {{ place = {SITE}, path = "/welcome.msg" }}
            target = {{ place = "local", path = "{here}/welcome.msg" }}
            "#
        ),
    )
    .unwrap();
    let queue = queue.to_str().unwrap();
    let site = format!("old={OLD_CIPHERS}/");

    let started = std::time::Instant::now();
    let output = lightfxp(data.path(), &["queue", "run", queue, "--site", &site]);
    assert!(!output.status.success());
    let said = text(&output.stderr);
    assert!(said.contains("--legacy-tls"), "{said}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "a refusal of this kind is not tried again"
    );
    assert!(!local.path().join("welcome.msg").exists());

    let output = lightfxp(
        data.path(),
        &["--legacy-tls", "queue", "run", queue, "--site", &site],
    );
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(
        std::fs::metadata(local.path().join("welcome.msg"))
            .unwrap()
            .len(),
        170
    );
}
