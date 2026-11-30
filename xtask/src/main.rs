// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer tasks for the LightFXP workspace. Run with `cargo xtask <command>`.

mod check;
mod i18n;
mod lab;
mod package;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: cargo xtask <command>

Commands:
  check         Run every check a commit must pass: fmt, clippy, tests, translations, cargo-deny
  i18n-check    Verify that every locale defines exactly the message ids of the source locale
  lab <command> Manage the Docker test lab (run `cargo xtask lab help`)
  package <os>  Make an installable package: `windows` (setup .exe) or `mac` (.dmg), unsigned
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("check") => check::run(&workspace_root()),
        Some("i18n-check") => i18n::check(&workspace_root().join("locales")),
        Some("lab") => lab::run(&workspace_root().join("lab"), &args.collect::<Vec<_>>()),
        Some("package") => package::run(&workspace_root(), &args.collect::<Vec<_>>()),
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The workspace root is the parent of this crate's manifest directory.
fn workspace_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.parent().unwrap_or(manifest_dir).to_path_buf()
}
