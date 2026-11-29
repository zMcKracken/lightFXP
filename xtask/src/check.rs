// SPDX-License-Identifier: GPL-3.0-or-later

//! The local gate: everything a commit must pass, run on the developer's
//! machine. The project has no hosted pipeline, so this is the pipeline.

use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// Runs every check in order and stops at the first failure.
pub(crate) fn run(workspace: &Path) -> Result<(), String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let steps: [(&str, &[&str]); 4] = [
        ("format", &["fmt", "--all", "--check"]),
        (
            "clippy",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
        ),
        ("tests", &["test", "--workspace", "--locked"]),
        ("licences and advisories", &["deny", "check"]),
    ];

    let started = Instant::now();
    for (name, args) in steps {
        step(name, Command::new(&cargo).args(args).current_dir(workspace))?;
    }
    println!("==> translations");
    crate::i18n::check(&workspace.join("locales"))?;
    println!("==> all checks passed in {:.0?}", started.elapsed());
    Ok(())
}

fn step(name: &str, command: &mut Command) -> Result<(), String> {
    println!("==> {name}");
    let status = command
        .status()
        .map_err(|e| format!("{name}: cannot run cargo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} failed"))
    }
}
