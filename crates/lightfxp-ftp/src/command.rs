// SPDX-License-Identifier: GPL-3.0-or-later

//! Commands sent on the control connection.

use crate::error::FtpError;

/// One command line.
///
/// Arguments are raw bytes, because file names are. Building a command checks
/// that the argument cannot break out of its line: a file name containing a
/// line break would otherwise let a hostile directory listing make the client
/// send commands of the server's choosing.
#[derive(Clone, PartialEq, Eq)]
pub struct Command {
    verb: String,
    argument: Option<Vec<u8>>,
    secret: bool,
}

impl Command {
    /// A command without an argument, such as `PASV`.
    #[must_use]
    pub fn new(verb: &str) -> Self {
        Self {
            verb: verb.to_owned(),
            argument: None,
            secret: false,
        }
    }

    /// A command with an argument, such as `CWD /pub`.
    pub fn with_argument(verb: &str, argument: impl AsRef<[u8]>) -> Result<Self, FtpError> {
        let argument = argument.as_ref();
        if !is_safe(verb.as_bytes()) || !is_safe(argument) {
            return Err(FtpError::InvalidArgument {
                verb: verb.to_owned(),
            });
        }
        Ok(Self {
            verb: verb.to_owned(),
            argument: Some(argument.to_vec()),
            secret: false,
        })
    }

    /// A command whose argument must not appear in logs, such as `PASS`.
    pub fn secret(verb: &str, argument: impl AsRef<[u8]>) -> Result<Self, FtpError> {
        let mut command = Self::with_argument(verb, argument)?;
        command.secret = true;
        Ok(command)
    }

    /// A whole line typed by the user, sent as it is.
    pub fn raw(line: impl AsRef<[u8]>) -> Result<Self, FtpError> {
        let line = line.as_ref();
        let (verb, argument) = match line.iter().position(|&byte| byte == b' ') {
            Some(space) => (line.get(..space).unwrap_or(line), line.get(space + 1..)),
            None => (line, None),
        };
        let verb = String::from_utf8_lossy(verb).into_owned();
        if verb.is_empty() || !is_safe(line) {
            return Err(FtpError::InvalidArgument { verb });
        }
        // A typed password is masked like one sent by the session.
        let secret = verb.eq_ignore_ascii_case("PASS");
        Ok(Self {
            verb,
            argument: argument.map(<[u8]>::to_vec),
            secret,
        })
    }

    /// The command name.
    #[must_use]
    pub fn verb(&self) -> &str {
        &self.verb
    }

    /// The bytes to write to the socket, line terminator included.
    #[must_use]
    pub fn to_wire(&self) -> Vec<u8> {
        let mut wire = self.verb.clone().into_bytes();
        if let Some(argument) = &self.argument {
            wire.push(b' ');
            wire.extend_from_slice(argument);
        }
        wire.extend_from_slice(b"\r\n");
        wire
    }

    /// The command as it may be shown to the user and written to logs.
    #[must_use]
    pub fn display(&self) -> String {
        match &self.argument {
            None => self.verb.clone(),
            Some(_) if self.secret => format!("{} ****", self.verb),
            Some(argument) => format!("{} {}", self.verb, String::from_utf8_lossy(argument)),
        }
    }
}

// A derived `Debug` would print the password.
impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Command({:?})", self.display())
    }
}

/// Whether bytes can be placed on a command line without ending it.
fn is_safe(bytes: &[u8]) -> bool {
    !bytes.iter().any(|byte| matches!(byte, b'\r' | b'\n' | 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_format() {
        assert_eq!(Command::new("PASV").to_wire(), b"PASV\r\n");
        assert_eq!(
            Command::with_argument("CWD", "/pub/my dir")
                .unwrap()
                .to_wire(),
            b"CWD /pub/my dir\r\n"
        );
        assert_eq!(
            Command::with_argument("TYPE", "I").unwrap().display(),
            "TYPE I"
        );
    }

    #[test]
    fn non_utf8_arguments_are_sent_byte_for_byte() {
        let command = Command::with_argument("RETR", b"\xcf\xf0\xe8.txt").unwrap();
        assert_eq!(command.to_wire(), b"RETR \xcf\xf0\xe8.txt\r\n");
    }

    #[test]
    fn secrets_are_masked_everywhere_but_on_the_wire() {
        let command = Command::secret("PASS", "hunter2").unwrap();
        assert_eq!(command.to_wire(), b"PASS hunter2\r\n");
        assert_eq!(command.display(), "PASS ****");
        assert!(!format!("{command:?}").contains("hunter2"));
    }

    #[test]
    fn line_breaks_and_nul_are_rejected() {
        for argument in ["a\r\nDELE b", "a\nb", "a\rb", "a\0b"] {
            assert!(
                Command::with_argument("RETR", argument).is_err(),
                "{argument:?}"
            );
            assert!(Command::secret("PASS", argument).is_err(), "{argument:?}");
            assert!(
                Command::raw(format!("SITE {argument}")).is_err(),
                "{argument:?}"
            );
        }
        assert!(Command::with_argument("RE\nTR", "x").is_err());
    }

    #[test]
    fn raw_commands() {
        let command = Command::raw("SITE WHO").unwrap();
        assert_eq!(command.verb(), "SITE");
        assert_eq!(command.to_wire(), b"SITE WHO\r\n");
        assert_eq!(Command::raw("NOOP").unwrap().to_wire(), b"NOOP\r\n");
        assert!(Command::raw("").is_err());
    }

    #[test]
    fn a_typed_password_is_masked() {
        assert_eq!(Command::raw("PASS hunter2").unwrap().display(), "PASS ****");
        assert_eq!(Command::raw("pass hunter2").unwrap().display(), "pass ****");
    }
}
