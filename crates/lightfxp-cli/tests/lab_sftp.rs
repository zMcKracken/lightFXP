// SPDX-License-Identifier: GPL-3.0-or-later

//! `lightfxp queue run` with an SFTP site, against the OpenSSH server of
//! the Docker lab.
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

const SFTP: &str = "10.213.77.61";
const HOST_KEY: &str = "ssh-ed25519 SHA256:SFRTL3Jq2+19s2qDUmMaInj8aGeERQYsraLCD/VTFbQ";
const SITE: &str = r#"{ site = { key = "box", name = "The box" } }"#;

/// Runs the program with a data folder of its own, so that nothing of the
/// person running the tests is read or written.
fn lightfxp(data: &Path, arguments: &[&str], passphrase: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_lightfxp"));
    command
        .args(arguments)
        .env("LIGHTFXP_HOME", data)
        .env_remove("LIGHTFXP_MASTER_PASSWORD")
        .env_remove("LIGHTFXP_KEY_PASSPHRASE")
        .env_remove("SSH_AUTH_SOCK");
    if let Some(passphrase) = passphrase {
        command.env("LIGHTFXP_KEY_PASSPHRASE", passphrase);
    }
    command.output().expect("the program runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
fn a_queue_runs_against_an_sftp_site_once_its_host_key_is_accepted() {
    let data = tempfile::tempdir().unwrap();
    let local = tempfile::tempdir().unwrap();
    // No retries: a refusal is the answer.
    std::fs::write(
        data.path().join("settings.toml"),
        "[site]\nretry_count = 0\n",
    )
    .unwrap();
    let name = format!("cli-{}.bin", std::process::id());
    let content: Vec<u8> = (0..300_000u32).map(|index| (index % 251) as u8).collect();
    std::fs::write(local.path().join(&name), &content).unwrap();
    let here = local.path().display().to_string();

    let queue = data.path().join("up-and-down.queue.toml");
    std::fs::write(
        &queue,
        format!(
            r#"
            [[items]]
            kind = "transfer"
            source = {{ place = "local", path = "{here}/{name}" }}
            target = {{ place = {SITE}, path = "/upload/{name}" }}

            [[items]]
            kind = "transfer"
            source = {{ place = {SITE}, path = "/upload/{name}" }}
            target = {{ place = "local", path = "{here}/back-{name}" }}

            [[items]]
            kind = "delete"
            at = {{ place = {SITE}, path = "/upload/{name}" }}
            "#
        ),
    )
    .unwrap();
    let queue = queue.to_str().unwrap();
    let with_password = format!("box=sftp://tester:tester@{SFTP}/upload/");

    // A key nobody accepted: nothing is done, and the way to accept it is said.
    let output = lightfxp(
        data.path(),
        &["queue", "run", queue, "--site", &with_password],
        None,
    );
    assert!(!output.status.success());
    let said = text(&output.stderr);
    assert!(
        said.contains(&format!("--host-key \"{HOST_KEY}\"")),
        "{said}"
    );
    assert!(!local.path().join(format!("back-{name}")).exists());

    // Accepted on the command line.
    let output = lightfxp(
        data.path(),
        &[
            "queue",
            "run",
            queue,
            "--site",
            &with_password,
            "--host-key",
            HOST_KEY,
        ],
        None,
    );
    assert!(
        output.status.success(),
        "{}\n{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(text(&output.stdout).contains("3 done, 0 failed, 0 skipped"));
    assert!(
        std::fs::read(local.path().join(format!("back-{name}"))).unwrap() == content,
        "what came back is what went up"
    );
    std::fs::remove_file(local.path().join(format!("back-{name}"))).unwrap();

    // Another key than the one presented was accepted in the past: refused,
    // loudly, whatever else is on the command line.
    let output = lightfxp(
        data.path(),
        &[
            "queue",
            "run",
            queue,
            "--site",
            &with_password,
            "--host-key",
            "ssh-ed25519 SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        ],
        None,
    );
    assert!(!output.status.success());
    assert!(
        text(&output.stderr).contains("HOST KEY HAS CHANGED"),
        "{}",
        text(&output.stderr)
    );
    assert!(!local.path().join(format!("back-{name}")).exists());

    // A private key in place of a password.
    let key = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../lab/certs/ssh/client_ed25519"
    );
    let without_password = format!("box=sftp://tester@{SFTP}/upload/");
    let output = lightfxp(
        data.path(),
        &[
            "queue",
            "run",
            queue,
            "--site",
            &without_password,
            "--host-key",
            HOST_KEY,
            "--key",
            key,
        ],
        None,
    );
    assert!(
        output.status.success(),
        "{}\n{}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(std::fs::read(local.path().join(format!("back-{name}"))).unwrap() == content);

    // Without the key and without a password there is no way in.
    let output = lightfxp(
        data.path(),
        &[
            "queue",
            "run",
            queue,
            "--site",
            &without_password,
            "--host-key",
            HOST_KEY,
        ],
        None,
    );
    assert!(!output.status.success());
    assert!(
        text(&output.stderr).contains("refused the login"),
        "{}",
        text(&output.stderr)
    );

    // A key file that is not there is said as such.
    let output = lightfxp(
        data.path(),
        &[
            "queue",
            "run",
            queue,
            "--site",
            &without_password,
            "--host-key",
            HOST_KEY,
            "--key",
            "/no/such/key",
        ],
        None,
    );
    assert!(!output.status.success());
    assert!(
        text(&output.stderr).contains("/no/such/key"),
        "{}",
        text(&output.stderr)
    );
}
