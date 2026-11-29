// SPDX-License-Identifier: GPL-3.0-or-later

//! `lightfxp queue run`, run as a program against an FTP server inside the
//! test process.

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
use std::process::{Command, Output};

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

/// Runs the program with a data folder of its own, so that nothing of the
/// person running the tests is read or written.
fn lightfxp(data: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lightfxp"))
        .args(arguments)
        .env("LIGHTFXP_HOME", data)
        .env_remove("LIGHTFXP_MASTER_PASSWORD")
        .output()
        .expect("the program runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

struct Bench {
    _runtime: tokio::runtime::Runtime,
    local: tempfile::TempDir,
    remote: tempfile::TempDir,
    data: tempfile::TempDir,
    site: String,
}

fn bench() -> Bench {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let remote = tempfile::tempdir().unwrap();
    let address = start_server(&runtime, remote.path().to_owned());
    Bench {
        _runtime: runtime,
        local: tempfile::tempdir().unwrap(),
        remote,
        data: tempfile::tempdir().unwrap(),
        site: format!("lab=ftp://tester:secret@127.0.0.1:{}/", address.port()),
    }
}

impl Bench {
    fn queue(&self, items: &str) -> PathBuf {
        let path = self.data.path().join("test.queue.toml");
        let local = self.local.path().display().to_string();
        std::fs::write(&path, items.replace("LOCAL", &local)).unwrap();
        path
    }
}

const SITE: &str = r#"{ site = { key = "lab", name = "The lab" } }"#;

#[test]
fn a_queue_file_is_worked_through_and_reported() {
    let bench = bench();
    std::fs::write(bench.remote.path().join("down.bin"), vec![3u8; 70_000]).unwrap();
    std::fs::create_dir(bench.remote.path().join("old")).unwrap();
    std::fs::write(bench.remote.path().join("old/x"), b"x").unwrap();
    std::fs::create_dir(bench.local.path().join("Up")).unwrap();
    std::fs::write(bench.local.path().join("Up/a.sfv"), b"sfv").unwrap();
    std::fs::write(bench.local.path().join("Up/a.r00"), vec![4u8; 30_000]).unwrap();

    let file = bench.queue(&format!(
        r#"
        [[items]]
        kind = "transfer"
        source = {{ place = {SITE}, path = "/down.bin" }}
        target = {{ place = "local", path = "LOCAL/down.bin" }}

        [[items]]
        kind = "transfer"
        folder = true
        source = {{ place = "local", path = "LOCAL/Up" }}
        target = {{ place = {SITE}, path = "/Up" }}

        [[items]]
        kind = "delete"
        folder = true
        at = {{ place = {SITE}, path = "/old" }}

        [[items]]
        kind = "command"
        place = {SITE}
        line = "NOOP"
        "#
    ));
    let output = lightfxp(
        bench.data.path(),
        &[
            "queue",
            "run",
            file.to_str().unwrap(),
            "--site",
            &bench.site,
        ],
    );
    let (out, err) = (text(&output.stdout), text(&output.stderr));
    assert!(output.status.success(), "stdout:\n{out}\nstderr:\n{err}");
    assert!(out.contains("done     down.bin"), "{out}");
    assert!(
        out.contains("done     a.sfv") && out.contains("done     a.r00"),
        "{out}"
    );
    assert!(out.contains("done     NOOP"), "{out}");
    assert!(
        out.trim_end().ends_with("5 done, 0 failed, 0 skipped"),
        "{out}"
    );
    assert!(
        !out.contains("secret") && !err.contains("secret"),
        "the password is not printed"
    );

    assert_eq!(
        std::fs::read(bench.local.path().join("down.bin")).unwrap(),
        vec![3u8; 70_000]
    );
    assert_eq!(
        std::fs::read(bench.remote.path().join("Up/a.r00")).unwrap(),
        vec![4u8; 30_000]
    );
    assert!(!bench.remote.path().join("old").exists());
}

#[test]
fn a_failed_item_makes_the_program_fail() {
    let bench = bench();
    std::fs::write(bench.remote.path().join("there.bin"), b"data").unwrap();
    let file = bench.queue(&format!(
        r#"
        [[items]]
        kind = "transfer"
        source = {{ place = {SITE}, path = "/missing.bin" }}
        target = {{ place = "local", path = "LOCAL/missing.bin" }}

        [[items]]
        kind = "transfer"
        source = {{ place = {SITE}, path = "/there.bin" }}
        target = {{ place = "local", path = "LOCAL/there.bin" }}
        "#
    ));
    let output = lightfxp(
        bench.data.path(),
        &[
            "queue",
            "run",
            file.to_str().unwrap(),
            "--site",
            &bench.site,
        ],
    );
    let (out, err) = (text(&output.stdout), text(&output.stderr));
    assert!(!output.status.success(), "{out}");
    assert!(out.contains("1 done, 1 failed, 0 skipped"), "{out}");
    assert!(out.contains("failed   missing.bin"), "{out}");
    assert!(err.contains("1 items failed"), "{err}");
    assert_eq!(
        std::fs::read(bench.local.path().join("there.bin")).unwrap(),
        b"data",
        "the rest was still done"
    );
}

#[test]
fn files_that_exist_are_handled_as_told() {
    for (flag, expected_size, summary) in [
        ("skip", 3, "0 done, 0 failed, 1 skipped"),
        ("overwrite", 50_000, "1 done, 0 failed, 0 skipped"),
        ("resume", 50_000, "1 done, 0 failed, 0 skipped"),
    ] {
        let bench = bench();
        std::fs::write(bench.remote.path().join("f.bin"), vec![9u8; 50_000]).unwrap();
        std::fs::write(bench.local.path().join("f.bin"), vec![9u8; 3]).unwrap();
        let file = bench.queue(&format!(
            r#"
            [[items]]
            kind = "transfer"
            source = {{ place = {SITE}, path = "/f.bin" }}
            target = {{ place = "local", path = "LOCAL/f.bin" }}
            size = 50000
            "#
        ));
        let output = lightfxp(
            bench.data.path(),
            &[
                "queue",
                "run",
                file.to_str().unwrap(),
                "--site",
                &bench.site,
                "--when-asked",
                flag,
            ],
        );
        let out = text(&output.stdout);
        assert!(
            output.status.success(),
            "{flag}: {out}\n{}",
            text(&output.stderr)
        );
        assert!(out.contains(summary), "{flag}: {out}");
        let size = std::fs::metadata(bench.local.path().join("f.bin"))
            .unwrap()
            .len();
        assert_eq!(size, expected_size, "{flag}");
    }
}

#[test]
fn problems_with_the_file_or_the_sites_are_explained() {
    let bench = bench();
    let run = |arguments: &[&str]| {
        let output = lightfxp(bench.data.path(), arguments);
        assert!(!output.status.success());
        text(&output.stderr)
    };

    let missing = bench.data.path().join("nowhere.toml");
    assert!(run(&["queue", "run", missing.to_str().unwrap()]).contains("nowhere.toml"));

    let broken = bench.data.path().join("broken.toml");
    std::fs::write(&broken, "items = 3").unwrap();
    assert!(run(&["queue", "run", broken.to_str().unwrap()]).contains("not a queue file"));

    // A site the queue names and nobody says where it is.
    let file = bench.queue(&format!(
        r#"
        [[items]]
        kind = "command"
        place = {SITE}
        line = "NOOP"
        "#
    ));
    let error = run(&["queue", "run", file.to_str().unwrap()]);
    assert!(error.contains("--site lab=ADDRESS"), "{error}");
    assert!(
        run(&["queue", "run", file.to_str().unwrap(), "--site", "lab"]).contains("KEY=ADDRESS")
    );
    assert!(
        run(&[
            "queue",
            "run",
            file.to_str().unwrap(),
            "--site",
            "lab=gopher://x"
        ])
        .contains("ftp://")
    );
    // Nobody answers on that port. The preferences in the data folder say
    // not to keep trying, and the program follows them.
    std::fs::write(
        bench.data.path().join("settings.toml"),
        "[site]\nretry_count = 0\n",
    )
    .unwrap();
    let started = std::time::Instant::now();
    let error = run(&[
        "queue",
        "run",
        file.to_str().unwrap(),
        "--site",
        "lab=ftp://127.0.0.1:1/",
    ]);
    assert!(error.contains("error:"), "{error}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(8),
        "it gave up at once, as the preferences say"
    );

    // More than two sites cannot be connected at once.
    let three = bench.data.path().join("three.toml");
    let command = |key: &str| {
        format!(
            "[[items]]\nkind = \"command\"\nplace = {{ site = {{ key = \"{key}\", name = \"{key}\" }} }}\nline = \"NOOP\"\n"
        )
    };
    std::fs::write(&three, [command("a"), command("b"), command("c")].concat()).unwrap();
    assert!(run(&["queue", "run", three.to_str().unwrap()]).contains("two can be connected"));

    // An empty queue is not an error.
    let empty = bench.data.path().join("empty.toml");
    std::fs::write(&empty, "").unwrap();
    let output = lightfxp(
        bench.data.path(),
        &["queue", "run", empty.to_str().unwrap()],
    );
    assert!(output.status.success());
    assert!(text(&output.stdout).contains("empty"));
}
