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
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown lab command `{other}`\n\n{USAGE}")),
    }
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
