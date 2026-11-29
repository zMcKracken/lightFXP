// SPDX-License-Identifier: GPL-3.0-or-later

//! Errors of an FTP session.

use std::time::Duration;

use lightfxp_net::TlsError;
use lightfxp_proto::{DataAddrError, LineError, Reply, ReplyError};

/// What went wrong in an FTP session.
#[derive(Debug, thiserror::Error)]
pub enum FtpError {
    /// The network failed.
    #[error("network error: {0}")]
    Io(#[from] std::io::Error),

    /// Nothing arrived in time.
    #[error("timed out after {after:?} while {doing}")]
    Timeout {
        /// What the session was waiting for.
        doing: &'static str,
        /// How long it waited.
        after: Duration,
    },

    /// The server closed the control connection.
    #[error("the server closed the connection")]
    Closed,

    /// The server sent something that is not valid FTP.
    #[error("the server sent an invalid reply: {0}")]
    InvalidReply(String),

    /// The server answered a command with a reply that means failure, or with
    /// one the command does not allow.
    #[error("{command}: {code} {text}")]
    Rejected {
        /// The command as shown in the log (secrets masked).
        command: String,
        /// The reply code.
        code: u16,
        /// The reply text.
        text: String,
    },

    /// A path or argument cannot be sent because it would break the command
    /// line (it contains a line break or a NUL byte).
    #[error("the argument of {verb} contains a line break or a NUL byte")]
    InvalidArgument {
        /// The command it was meant for.
        verb: String,
    },

    /// The reply to `PASV` or `EPSV` could not be used.
    #[error("unusable passive mode reply: {0}")]
    DataAddress(#[from] DataAddrError),

    /// In active mode, something other than the server connected to the data port.
    #[error("the data connection came from {actual}, not from the server at {expected}")]
    UnexpectedDataPeer {
        /// The server's address.
        expected: std::net::IpAddr,
        /// Where the connection came from.
        actual: std::net::IpAddr,
    },

    /// A connection could not be secured with TLS.
    #[error(transparent)]
    Tls(#[from] TlsError),

    /// The proxy did not give us the connection.
    #[error(transparent)]
    Proxy(#[from] lightfxp_net::ProxyError),

    /// Unencrypted bytes were waiting behind the reply that starts TLS. A
    /// well-behaved server sends nothing there; someone on the path may be
    /// injecting commands.
    #[error("unexpected data received before the TLS handshake")]
    DataBeforeTls,
}

impl FtpError {
    /// The error for a reply that the command did not expect.
    #[must_use]
    pub fn rejected(command: &str, reply: &Reply) -> Self {
        Self::Rejected {
            command: command.to_owned(),
            code: reply.code().get(),
            text: reply.text_lossy(),
        }
    }

    /// The reply code, when the error is a server refusal.
    #[must_use]
    pub fn code(&self) -> Option<u16> {
        match self {
            Self::Rejected { code, .. } => Some(*code),
            _ => None,
        }
    }
}

impl From<ReplyError> for FtpError {
    fn from(error: ReplyError) -> Self {
        Self::InvalidReply(error.to_string())
    }
}

impl From<LineError> for FtpError {
    fn from(error: LineError) -> Self {
        Self::InvalidReply(error.to_string())
    }
}
