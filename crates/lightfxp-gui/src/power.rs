// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "On Transfer Complete": the endings that are the system's to
//! carry out. Turning the computer off, logging the person off, putting
//! it to sleep. Each is a command of the system; nothing here is run
//! unless the application was told it may (see `App::allow_power_actions`).

use std::process::{Command, Stdio};

use lightfxp_config::choices::OnComplete;

/// The command that carries out an ending on this system. `None` for the
/// endings that are not the system's (idle, disconnect, quit).
#[must_use]
pub fn command_for(action: OnComplete) -> Option<(&'static str, Vec<&'static str>)> {
    if cfg!(target_os = "windows") {
        match action {
            OnComplete::ShutDown => Some(("shutdown", vec!["/s", "/t", "0"])),
            OnComplete::LogOff => Some(("shutdown", vec!["/l"])),
            OnComplete::Hibernate => Some(("shutdown", vec!["/h"])),
            OnComplete::Sleep => Some((
                "rundll32.exe",
                vec!["powrprof.dll,SetSuspendState", "0,1,0"],
            )),
            OnComplete::Idle | OnComplete::Disconnect | OnComplete::Quit => None,
        }
    } else if cfg!(target_os = "macos") {
        let tell = |what: &'static str| Some(("osascript", vec!["-e", what]));
        match action {
            OnComplete::ShutDown => tell("tell application \"System Events\" to shut down"),
            OnComplete::LogOff => tell("tell application \"System Events\" to log out"),
            // A Mac decides by itself between sleep and hibernation.
            OnComplete::Hibernate | OnComplete::Sleep => Some(("pmset", vec!["sleepnow"])),
            OnComplete::Idle | OnComplete::Disconnect | OnComplete::Quit => None,
        }
    } else {
        match action {
            OnComplete::ShutDown => Some(("systemctl", vec!["poweroff"])),
            OnComplete::LogOff => Some(("loginctl", vec!["terminate-session", "self"])),
            OnComplete::Hibernate => Some(("systemctl", vec!["hibernate"])),
            OnComplete::Sleep => Some(("systemctl", vec!["suspend"])),
            OnComplete::Idle | OnComplete::Disconnect | OnComplete::Quit => None,
        }
    }
}

/// Carries out an ending that is the system's. The error names the
/// command and says why it did not start.
pub fn run(action: OnComplete) -> Result<(), String> {
    let Some((program, arguments)) = command_for(action) else {
        return Ok(());
    };
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| format!("{program}: {error}"))
}

/// What the application does until it is told it may act on the system:
/// nothing, and it says so. The tests never get past this.
pub fn refuse(action: OnComplete) -> Result<(), String> {
    match command_for(action) {
        Some((program, _)) => Err(format!("{program}: not allowed in this run")),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_endings_that_are_the_systems_have_a_command() {
        for (action, expected) in [
            (OnComplete::Idle, false),
            (OnComplete::Disconnect, false),
            (OnComplete::Quit, false),
            (OnComplete::ShutDown, true),
            (OnComplete::LogOff, true),
            (OnComplete::Hibernate, true),
            (OnComplete::Sleep, true),
        ] {
            let command = command_for(action);
            assert_eq!(command.is_some(), expected, "{action:?}");
            if let Some((program, arguments)) = command {
                assert!(!program.is_empty() && !arguments.is_empty(), "{action:?}");
            }
        }
        // Turning off and sleeping are never the same command.
        assert_ne!(
            command_for(OnComplete::ShutDown),
            command_for(OnComplete::Sleep)
        );
        assert_ne!(
            command_for(OnComplete::ShutDown),
            command_for(OnComplete::LogOff)
        );
    }

    #[test]
    fn nothing_is_done_to_the_system_until_it_is_allowed() {
        assert!(refuse(OnComplete::ShutDown).is_err());
        assert!(refuse(OnComplete::Sleep).is_err());
        assert_eq!(refuse(OnComplete::Quit), Ok(()));
        assert_eq!(refuse(OnComplete::Idle), Ok(()));
        // What needs no command runs none.
        assert_eq!(run(OnComplete::Idle), Ok(()));
        assert_eq!(run(OnComplete::Disconnect), Ok(()));
    }
}
