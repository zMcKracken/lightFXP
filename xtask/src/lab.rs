// SPDX-License-Identifier: GPL-3.0-or-later

//! The Docker test lab under `lab/`: thin wrappers over `docker compose` so
//! the commands are the same on every machine and in CI.

use std::path::Path;
use std::process::Command;

/// Help text for `cargo xtask lab`.
pub(crate) const USAGE: &str = "\
Usage: cargo xtask lab <command>

Commands:
  certs               Generate the test CA, server certificates and SSH keys (kept if present)
  build               Build the server images
  up [service..]      Generate certificates if missing, then start the named services (all of them
                      when none is named) and wait until they are healthy
  down                Stop and remove the servers and their network
  status              Show the state of the services
  smoke [server..]    Log in, upload, download and list on every FTP(S) endpoint
  fxp SRC DST [MODE] [PASSIVE]
                      One site-to-site transfer with the reference client, printing the transcript.
                      MODE: plain, ctrl, none, sscn-act, sscn-pasv, cpsv. PASSIVE: dst or src.
  matrix [servers]    Run the whole site-to-site matrix (slow); results go to lab/results/
  test [filter]       Start the servers, run LightFXP's own lab tests (optionally only those whose
                      name contains the filter), and shut the lab down again whatever happens

Services: gl1 gl2 proftpd pureftpd vsftpd drftpd drftpd-slave legacy sftp
";

/// Runs a `lab` subcommand.
pub(crate) fn run(lab_dir: &Path, args: &[String]) -> Result<(), String> {
    let (command, rest) = match args.split_first() {
        Some((command, rest)) => (command.as_str(), rest),
        None => ("help", &[][..]),
    };
    match command {
        "certs" => generate_certificates(lab_dir),
        "build" => compose(lab_dir, &["build"], rest),
        "up" => {
            generate_certificates(lab_dir)?;
            compose(lab_dir, &["up", "--detach", "--wait"], rest)
        }
        "down" => compose(lab_dir, &["down"], &[]),
        "status" => compose(lab_dir, &["ps", "--all"], &[]),
        "smoke" => client(lab_dir, &["python3", "/lab/tools/smoke.py"], rest),
        "fxp" if rest.len() >= 2 => client(lab_dir, &["python3", "/lab/tools/fxp.py"], rest),
        "fxp" => Err(format!(
            "`lab fxp` needs a source and a destination server\n\n{USAGE}"
        )),
        "matrix" => client(lab_dir, &["/lab/tools/run-matrix.sh"], rest),
        "test" => test(lab_dir, rest),
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown lab command `{other}`\n\n{USAGE}")),
    }
}

/// The services LightFXP's lab tests talk to.
const TEST_SERVICES: [&str; 10] = [
    "gl1",
    "gl2",
    "proftpd",
    "pureftpd",
    "vsftpd",
    "drftpd",
    "drftpd-slave",
    "proxy",
    "legacy",
    "sftp",
];

/// The test binaries that need the lab: package and test name.
/// Package, test binary, and the features it is built with.
const LAB_TESTS: [(&str, &str, &str); 11] = [
    ("lightfxp-ftp", "lab", ""),
    ("lightfxp-engine", "lab_fxp", ""),
    ("lightfxp-engine", "lab_queue", "legacy-tls"),
    ("lightfxp-ftp", "lab_proxy", ""),
    ("lightfxp-sftp", "lab", ""),
    ("lightfxp-engine", "lab_sftp", ""),
    ("lightfxp-cli", "lab_sftp", ""),
    ("lightfxp-cli", "lab_legacy", ""),
    ("lightfxp-gui", "lab_sftp", ""),
    ("lightfxp-gui", "lab_legacy", ""),
    ("lightfxp-legacy-tls", "lab_legacy", ""),
];

/// Brings the lab up, runs the ignored lab tests, and always brings it down.
fn test(lab_dir: &Path, filter: &[String]) -> Result<(), String> {
    generate_certificates(lab_dir)?;
    let mut up = vec!["up", "--detach", "--wait"];
    up.extend(TEST_SERVICES);
    let outcome = compose(lab_dir, &up, &[]).and_then(|()| {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
        // Every binary runs even if an earlier one failed, so one run shows everything.
        let mut result = Ok(());
        for (package, test, features) in LAB_TESTS {
            let mut command = Command::new(&cargo);
            command.args(["test", "--package", package, "--test", test]);
            if !features.is_empty() {
                command.args(["--features", features]);
            }
            command.arg("--");
            command.args(filter).args(["--ignored", "--test-threads=1"]);
            result = result.and(execute(&mut command, "the lab tests"));
        }
        result
    });
    // The containers are stopped even when the tests fail.
    let down = compose(lab_dir, &["down"], &[]);
    outcome.and(down)
}

fn generate_certificates(lab_dir: &Path) -> Result<(), String> {
    execute(
        Command::new(lab_dir.join("gen-certs.sh")).current_dir(lab_dir),
        "gen-certs.sh",
    )
}

/// Runs one of the lab tools in the `client` service, inside the lab network.
fn client(lab_dir: &Path, tool: &[&str], args: &[String]) -> Result<(), String> {
    std::fs::create_dir_all(lab_dir.join("results"))
        .map_err(|e| format!("cannot create lab/results: {e}"))?;
    let mut run = vec!["run", "--rm", "client"];
    run.extend_from_slice(tool);
    compose(lab_dir, &run, args)
}

fn compose(lab_dir: &Path, fixed: &[&str], extra: &[String]) -> Result<(), String> {
    let mut command = Command::new("docker");
    command
        .arg("compose")
        .args(fixed)
        .args(extra)
        .current_dir(lab_dir);
    execute(&mut command, "docker compose")
}

fn execute(command: &mut Command, what: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|e| format!("cannot run {what}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed with {status}"))
    }
}
