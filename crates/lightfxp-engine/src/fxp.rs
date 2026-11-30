// SPDX-License-Identifier: GPL-3.0-or-later

//! Site-to-site (FXP) transfers: one server sends a file straight to another
//! while the client only steers the two control connections.
//!
//! The rules here come from what was observed against real servers (see
//! `lab/NOTES.md`):
//!
//! - With `PROT P` on both servers exactly one of them must take the
//!   TLS-client role on the data connection, through `SSCN ON` or `CPSV`.
//! - That role goes to the **receiving** server whenever it can take it. A
//!   sending server in TLS-client role may leave the receiver with a
//!   truncated file while itself reporting success.
//! - A transfer has succeeded when the **receiver** says so and the size on
//!   the receiver is right. The sender's `226` proves nothing.

use std::time::Duration;

use lightfxp_ftp::{Command, FtpError, Session, TransferType};
use lightfxp_proto::Reply;

/// One of the two servers of a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// The server the file is read from (`RETR`).
    Source,
    /// The server the file is written to (`STOR`).
    Destination,
}

impl Side {
    /// The other server.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Source => Self::Destination,
            Self::Destination => Self::Source,
        }
    }
}

/// How the data connection between the servers is encrypted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecureMethod {
    /// `SSCN ON` sent to this server: it acts as the TLS client.
    Sscn(Side),
    /// `CPSV` instead of `PASV` on this server, which must be the listening
    /// one: it acts as the TLS client.
    Cpsv(Side),
}

impl SecureMethod {
    /// The server that takes the TLS-client role.
    #[must_use]
    pub const fn tls_client(self) -> Side {
        match self {
            Self::Sscn(side) | Self::Cpsv(side) => side,
        }
    }
}

/// What to do when encryption is asked for but neither server can take the
/// TLS-client role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unprotectable {
    /// Refuse the transfer.
    Fail,
    /// Transfer with the data connection in the clear.
    Clear,
}

/// Settings of one site-to-site transfer.
#[derive(Debug, Clone)]
pub struct FxpOptions {
    /// Encrypt the data connection between the servers.
    pub protect: bool,
    /// Fallback when `protect` cannot be honoured.
    pub when_unprotectable: Unprotectable,
    /// The server that listens (`PASV`); the other is told to connect (`PORT`).
    pub passive: Side,
    /// When the chosen arrangement is refused before the transfer starts,
    /// try once more with the roles swapped.
    pub swap_on_refusal: bool,
    /// Resume from this offset on both servers.
    pub offset: u64,
    /// Compress the data between the servers (`MODE Z`) when both can.
    pub compress: bool,
    /// Compare the size on the destination with the size on the source afterwards.
    pub verify_size: bool,
    /// Time allowed for each server to accept the transfer command.
    pub start_timeout: Duration,
    /// Time allowed for the transfer itself. Nothing passes through the
    /// client, so there is no progress to watch: this is the only limit.
    pub completion_timeout: Duration,
}

impl Default for FxpOptions {
    fn default() -> Self {
        Self {
            protect: true,
            when_unprotectable: Unprotectable::Fail,
            // FlashFXP's default: the source listens.
            passive: Side::Source,
            swap_on_refusal: true,
            offset: 0,
            compress: false,
            verify_size: true,
            start_timeout: Duration::from_secs(30),
            completion_timeout: Duration::from_hours(6),
        }
    }
}

/// A completed transfer.
#[derive(Debug, Clone)]
pub struct FxpOutcome {
    /// How the data connection was encrypted, if it was.
    pub method: Option<SecureMethod>,
    /// The server that listened.
    pub passive: Side,
    /// The source's final reply.
    pub source_reply: Reply,
    /// The destination's final reply.
    pub destination_reply: Reply,
    /// The size found on the destination, when it was checked.
    pub size: Option<u64>,
}

/// Why a site-to-site transfer failed.
#[derive(Debug, thiserror::Error)]
pub enum FxpError {
    /// Talking to one of the servers failed, or it refused a command.
    #[error("{side:?} server, while {stage}: {error}")]
    Server {
        /// The server concerned.
        side: Side,
        /// What was being done.
        stage: &'static str,
        /// What went wrong.
        #[source]
        error: FtpError,
    },
    /// Encryption was required, both servers have TLS, but neither announces
    /// `SSCN` or `CPSV` in a position where it can be used.
    #[error("neither server can act as TLS client for an encrypted site-to-site transfer")]
    NoSecureMethod,
    /// Encryption was required but one of the control connections is not encrypted.
    #[error("the {0:?} server's connection is not encrypted, so the transfer cannot be")]
    NotSecure(Side),
    /// A server refused to start the transfer.
    #[error("the {side:?} server refused the transfer: {} {}", reply.code(), reply.text_lossy())]
    Refused {
        /// The server that refused.
        side: Side,
        /// Its reply. A `553` from glftpd may carry `X-DUPE` lines.
        reply: Reply,
    },
    /// The transfer started and a server reported failure at the end.
    #[error("the {side:?} server reported a failed transfer: {} {}", reply.code(), reply.text_lossy())]
    Failed {
        /// The server that reported failure.
        side: Side,
        /// Its final reply.
        reply: Reply,
    },
    /// Both servers reported success but the file on the destination has the wrong size.
    #[error("the file on the destination is {actual} bytes, expected {expected}")]
    WrongSize {
        /// Size on the source.
        expected: u64,
        /// Size found on the destination.
        actual: u64,
    },
}

/// What a server can do for an encrypted site-to-site transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// Accepts `SSCN ON`.
    pub sscn: bool,
    /// Accepts `CPSV`.
    pub cpsv: bool,
}

impl Capabilities {
    /// Reads what a session's server announced.
    #[must_use]
    pub fn of(session: &Session) -> Self {
        Self {
            sscn: session.features().sscn(),
            cpsv: session.features().cpsv(),
        }
    }
}

/// Picks who acts as TLS client, preferring the receiving server.
///
/// `CPSV` replaces `PASV`, so it is only available on the listening server.
#[must_use]
pub fn choose_method(
    source: Capabilities,
    destination: Capabilities,
    passive: Side,
) -> Option<SecureMethod> {
    if destination.sscn {
        Some(SecureMethod::Sscn(Side::Destination))
    } else if destination.cpsv && passive == Side::Destination {
        Some(SecureMethod::Cpsv(Side::Destination))
    } else if source.sscn {
        Some(SecureMethod::Sscn(Side::Source))
    } else if source.cpsv && passive == Side::Source {
        Some(SecureMethod::Cpsv(Side::Source))
    } else {
        None
    }
}

/// Transfers a file from `source` to `destination` without it passing through the client.
///
/// Both sessions must be logged in and negotiated. Paths are relative to each
/// session's current directory, or absolute.
pub async fn transfer(
    source: &mut Session,
    destination: &mut Session,
    source_path: &[u8],
    destination_path: &[u8],
    options: &FxpOptions,
) -> Result<FxpOutcome, FxpError> {
    let first = attempt(
        source,
        destination,
        source_path,
        destination_path,
        options,
        options.passive,
    )
    .await;
    match first {
        Err(Attempt::Refused(_)) if options.swap_on_refusal => {
            // The same transfer with the other server listening.
            let swapped = options.passive.other();
            attempt(
                source,
                destination,
                source_path,
                destination_path,
                options,
                swapped,
            )
            .await
            .map_err(Attempt::into_error)
        }
        other => other.map_err(Attempt::into_error),
    }
}

/// How one attempt ended, when it did not succeed.
enum Attempt {
    /// Refused while arranging the data connection: worth trying the other way round.
    Refused(FxpError),
    /// Failed in a way that swapping roles cannot fix.
    Fatal(FxpError),
}

impl Attempt {
    fn into_error(self) -> FxpError {
        match self {
            Self::Refused(error) | Self::Fatal(error) => error,
        }
    }
}

/// Wraps a session error with the server and the step it happened in.
fn at(side: Side, stage: &'static str) -> impl FnOnce(FtpError) -> FxpError {
    move |error| FxpError::Server { side, stage, error }
}

#[expect(
    clippy::too_many_lines,
    reason = "one protocol sequence, clearer in order than split up"
)]
async fn attempt(
    source: &mut Session,
    destination: &mut Session,
    source_path: &[u8],
    destination_path: &[u8],
    options: &FxpOptions,
    passive: Side,
) -> Result<FxpOutcome, Attempt> {
    use Side::{Destination, Source};
    let fatal = |side, stage| move |error| Attempt::Fatal(at(side, stage)(error));

    let retrieve =
        Command::with_argument("RETR", source_path).map_err(fatal(Source, "building RETR"))?;
    let store = Command::with_argument("STOR", destination_path)
        .map_err(fatal(Destination, "building STOR"))?;

    // The size to expect, where the source can tell. A refusal here is not an error.
    let expected = if options.verify_size {
        source.size(source_path).await.ok()
    } else {
        None
    };

    source
        .set_type(TransferType::Binary)
        .await
        .map_err(fatal(Source, "setting the transfer type"))?;
    destination
        .set_type(TransferType::Binary)
        .await
        .map_err(fatal(Destination, "setting the transfer type"))?;

    // Between the servers the data is compressed only when both can: if one
    // compressed and the other did not, the compressed bytes would be stored
    // as the file. A transfer through this computer may have left either
    // server in the other mode, so both are always told.
    let both_can = options.compress && source.can_compress() && destination.can_compress();
    let on_source = source
        .set_compression(both_can)
        .await
        .map_err(fatal(Source, "setting the transfer mode"))?;
    let on_destination = destination
        .set_compression(both_can)
        .await
        .map_err(fatal(Destination, "setting the transfer mode"))?;
    if on_source != on_destination {
        // One of them refused after all: plain on both.
        source
            .set_compression(false)
            .await
            .map_err(fatal(Source, "setting the transfer mode"))?;
        destination
            .set_compression(false)
            .await
            .map_err(fatal(Destination, "setting the transfer mode"))?;
    }

    // Decide how the data connection is protected.
    let method = if options.protect {
        if !source.is_secure() {
            return Err(Attempt::Fatal(FxpError::NotSecure(Source)));
        }
        if !destination.is_secure() {
            return Err(Attempt::Fatal(FxpError::NotSecure(Destination)));
        }
        match choose_method(
            Capabilities::of(source),
            Capabilities::of(destination),
            passive,
        ) {
            Some(method) => Some(method),
            None if options.when_unprotectable == Unprotectable::Clear => None,
            None => return Err(Attempt::Fatal(FxpError::NoSecureMethod)),
        }
    } else {
        None
    };

    // `PROT` first, then `SSCN`: some servers refuse `SSCN` before `PROT P`.
    let private = method.is_some();
    source
        .set_protection(private)
        .await
        .map_err(fatal(Source, "setting the protection level"))?;
    destination
        .set_protection(private)
        .await
        .map_err(fatal(Destination, "setting the protection level"))?;
    // A role left over from an earlier transfer is cleared on the server that must not have it.
    let sscn_on = |side| method == Some(SecureMethod::Sscn(side));
    source
        .set_sscn(sscn_on(Source))
        .await
        .map_err(fatal(Source, "setting the TLS role"))?;
    destination
        .set_sscn(sscn_on(Destination))
        .await
        .map_err(fatal(Destination, "setting the TLS role"))?;

    // One server listens, the other is told where to connect.
    let cpsv = method == Some(SecureMethod::Cpsv(passive));
    let refused = |side, stage| move |error| Attempt::Refused(at(side, stage)(error));
    let (listener, listener_command, connector) = match passive {
        Source => (&mut *source, &retrieve, &mut *destination),
        Destination => (&mut *destination, &store, &mut *source),
    };
    let address = listener
        .listen_for_peer(listener_command, cpsv)
        .await
        .map_err(refused(passive, "asking it to listen"))?;
    connector
        .connect_to_peer(address)
        .await
        .map_err(refused(passive.other(), "telling it where to connect"))?;

    source
        .restart_from(options.offset)
        .await
        .map_err(fatal(Source, "setting the restart offset"))?;
    destination
        .restart_from(options.offset)
        .await
        .map_err(fatal(Destination, "setting the restart offset"))?;

    // Start both sides, the listening one first.
    let (first, second) = match passive {
        Source => ((Source, &retrieve), (Destination, &store)),
        Destination => ((Destination, &store), (Source, &retrieve)),
    };
    for (side, command) in [first, second] {
        let session = if side == Source {
            &mut *source
        } else {
            &mut *destination
        };
        session
            .send_transfer_command(command)
            .await
            .map_err(fatal(side, "starting the transfer"))?;
    }
    let (source_start, destination_start) = tokio::join!(
        source.next_reply(options.start_timeout),
        destination.next_reply(options.start_timeout)
    );
    let source_start = source_start.map_err(fatal(Source, "waiting for the transfer to start"))?;
    let destination_start =
        destination_start.map_err(fatal(Destination, "waiting for the transfer to start"))?;

    // If one server refused, the other may be waiting for a connection that
    // will never come: tell it to give up.
    let source_started = source_start.is_positive_preliminary();
    let destination_started = destination_start.is_positive_preliminary();
    if !destination_started {
        if source_started {
            let _ = source.abort().await;
        }
        return Err(Attempt::Fatal(FxpError::Refused {
            side: Destination,
            reply: destination_start,
        }));
    }
    if !source_started {
        let _ = destination.abort().await;
        return Err(Attempt::Fatal(FxpError::Refused {
            side: Source,
            reply: source_start,
        }));
    }

    // The data now flows between the servers. Wait for both verdicts.
    let (source_reply, destination_reply) = tokio::join!(
        source.transfer_verdict(options.completion_timeout),
        destination.transfer_verdict(options.completion_timeout)
    );
    let source_reply = source_reply.map_err(fatal(Source, "waiting for the transfer to finish"))?;
    let destination_reply =
        destination_reply.map_err(fatal(Destination, "waiting for the transfer to finish"))?;

    // The receiver's verdict is the one that counts.
    if !destination_reply.is_positive_completion() {
        return Err(Attempt::Fatal(FxpError::Failed {
            side: Destination,
            reply: destination_reply,
        }));
    }
    if !source_reply.is_positive_completion() {
        return Err(Attempt::Fatal(FxpError::Failed {
            side: Source,
            reply: source_reply,
        }));
    }

    let mut size = None;
    if let Some(expected) = expected {
        let actual = destination
            .size(destination_path)
            .await
            .map_err(fatal(Destination, "checking the size of the result"))?;
        if actual != expected {
            return Err(Attempt::Fatal(FxpError::WrongSize { expected, actual }));
        }
        size = Some(actual);
    }

    Ok(FxpOutcome {
        method,
        passive,
        source_reply,
        destination_reply,
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Capabilities = Capabilities {
        sscn: false,
        cpsv: false,
    };
    const SSCN: Capabilities = Capabilities {
        sscn: true,
        cpsv: false,
    };
    const CPSV: Capabilities = Capabilities {
        sscn: false,
        cpsv: true,
    };
    const BOTH: Capabilities = Capabilities {
        sscn: true,
        cpsv: true,
    };
    const ALL: [Capabilities; 4] = [NONE, SSCN, CPSV, BOTH];

    fn capabilities(of: Side, source: Capabilities, destination: Capabilities) -> Capabilities {
        if of == Side::Source {
            source
        } else {
            destination
        }
    }

    #[test]
    fn every_combination_obeys_the_rules() {
        for source in ALL {
            for destination in ALL {
                for passive in [Side::Source, Side::Destination] {
                    let chosen = choose_method(source, destination, passive);
                    let context = format!(
                        "source {source:?}, destination {destination:?}, passive {passive:?}"
                    );

                    match chosen {
                        // The chosen server really offers the command, and CPSV is only used where PASV would be.
                        Some(SecureMethod::Sscn(side)) => {
                            assert!(capabilities(side, source, destination).sscn, "{context}");
                        }
                        Some(SecureMethod::Cpsv(side)) => {
                            assert!(capabilities(side, source, destination).cpsv, "{context}");
                            assert_eq!(side, passive, "{context}");
                        }
                        // Nothing is chosen only when nothing is usable.
                        None => {
                            assert!(!source.sscn && !destination.sscn, "{context}");
                            assert!(!(source.cpsv && passive == Side::Source), "{context}");
                            assert!(
                                !(destination.cpsv && passive == Side::Destination),
                                "{context}"
                            );
                        }
                    }

                    // The receiver gets the TLS-client role whenever it can take it.
                    let receiver_can =
                        destination.sscn || (destination.cpsv && passive == Side::Destination);
                    if receiver_can {
                        assert_eq!(
                            chosen.map(SecureMethod::tls_client),
                            Some(Side::Destination),
                            "{context}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn pairs_seen_in_the_lab() {
        // glftpd and DrFTPD offer both commands, ProFTPD only SSCN, Pure-FTPd and vsftpd neither.
        let (glftpd, proftpd, pureftpd) = (BOTH, SSCN, NONE);
        for passive in [Side::Source, Side::Destination] {
            assert_eq!(
                choose_method(glftpd, glftpd, passive),
                Some(SecureMethod::Sscn(Side::Destination))
            );
            assert_eq!(
                choose_method(glftpd, proftpd, passive),
                Some(SecureMethod::Sscn(Side::Destination))
            );
            assert_eq!(
                choose_method(pureftpd, glftpd, passive),
                Some(SecureMethod::Sscn(Side::Destination))
            );
            // Only the sender can take the role: accepted, and the size check becomes essential.
            assert_eq!(
                choose_method(glftpd, pureftpd, passive),
                Some(SecureMethod::Sscn(Side::Source))
            );
            assert_eq!(
                choose_method(proftpd, pureftpd, passive),
                Some(SecureMethod::Sscn(Side::Source))
            );
            // Pure-FTPd with vsftpd: no encrypted site-to-site transfer exists.
            assert_eq!(choose_method(pureftpd, pureftpd, passive), None);
        }
    }

    #[test]
    fn cpsv_only_servers_depend_on_who_listens() {
        assert_eq!(
            choose_method(NONE, CPSV, Side::Destination),
            Some(SecureMethod::Cpsv(Side::Destination))
        );
        assert_eq!(choose_method(NONE, CPSV, Side::Source), None);
        assert_eq!(
            choose_method(CPSV, NONE, Side::Source),
            Some(SecureMethod::Cpsv(Side::Source))
        );
        assert_eq!(choose_method(CPSV, NONE, Side::Destination), None);
        // A receiver that can only do CPSV while the source listens: the sender's SSCN is used instead.
        assert_eq!(
            choose_method(SSCN, CPSV, Side::Source),
            Some(SecureMethod::Sscn(Side::Source))
        );
    }

    #[test]
    fn sides() {
        assert_eq!(Side::Source.other(), Side::Destination);
        assert_eq!(Side::Destination.other(), Side::Source);
        assert_eq!(SecureMethod::Cpsv(Side::Source).tls_client(), Side::Source);
    }

    #[test]
    fn defaults_follow_flashfxp_and_stay_strict() {
        let options = FxpOptions::default();
        assert_eq!(
            options.passive,
            Side::Source,
            "FlashFXP makes the source listen by default"
        );
        assert!(options.protect && options.verify_size && options.swap_on_refusal);
        assert_eq!(options.when_unprotectable, Unprotectable::Fail);
    }
}
