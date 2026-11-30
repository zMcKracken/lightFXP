// SPDX-License-Identifier: GPL-3.0-or-later

//! Site-to-site transfers between the real servers of the Docker lab.
//!
//! Ignored by default because they need the containers. Run them with
//! `cargo xtask lab test`.
//!
//! The expectations are the matrix observed with an independent client and
//! recorded in `lab/NOTES.md`, section 4.4.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::indexing_slicing,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lightfxp_engine::fxp::{self, FxpError, FxpOptions, SecureMethod, Side, Unprotectable};
use lightfxp_ftp::{AuthMechanism, Security, Session, SessionOptions, Silent};
use lightfxp_net::{RustlsSession, TrustPolicy, certificates_from_pem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Server {
    name: &'static str,
    host: &'static str,
    port: u16,
    user: &'static str,
    password: &'static str,
}

const GL1: Server = Server {
    name: "gl1",
    host: "10.213.77.11",
    port: 1337,
    user: "tester",
    password: "tester",
};
const GL2: Server = Server {
    name: "gl2",
    host: "10.213.77.12",
    port: 1337,
    user: "tester",
    password: "tester",
};
const PROFTPD: Server = Server {
    name: "proftpd",
    host: "10.213.77.21",
    port: 21,
    user: "tester",
    password: "tester",
};
const PUREFTPD: Server = Server {
    name: "pureftpd",
    host: "10.213.77.22",
    port: 21,
    user: "tester",
    password: "tester",
};
const VSFTPD: Server = Server {
    name: "vsftpd",
    host: "10.213.77.23",
    port: 21,
    user: "tester",
    password: "tester",
};
const DRFTPD: Server = Server {
    name: "drftpd",
    host: "10.213.77.31",
    port: 2121,
    user: "drftpd",
    password: "drftpd",
};

const FIVE: [Server; 5] = [GL1, GL2, PROFTPD, PUREFTPD, VSFTPD];

fn lab_trust() -> TrustPolicy {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    TrustPolicy {
        system_roots: false,
        extra_roots: certificates_from_pem(&pem).unwrap(),
        ..TrustPolicy::default()
    }
}

async fn open(server: Server, secure: bool) -> Session {
    let security = if secure {
        let tls = Arc::new(RustlsSession::new(server.host, &lab_trust()).unwrap());
        Security::Explicit {
            tls,
            mechanism: AuthMechanism::Tls,
        }
    } else {
        Security::None
    };
    let mut attempt = 0;
    let mut session = loop {
        match Session::connect(
            server.host,
            server.port,
            security.clone(),
            SessionOptions::default(),
            Arc::new(Silent),
        )
        .await
        {
            Ok(session) => break session,
            Err(_) if attempt < 30 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(error) => panic!("{}: cannot connect: {error}. Is the lab up?", server.name),
        }
    };
    session
        .login(server.user, server.password, None)
        .await
        .unwrap();
    session.negotiate().await.unwrap();
    if server == DRFTPD {
        for _ in 0..40 {
            if session
                .raw("SITE SLAVES")
                .await
                .unwrap()
                .text_lossy()
                .to_ascii_uppercase()
                .contains("ONLINE")
            {
                break;
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }
    session
}

fn unique_name(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("{prefix}-{seconds}-{}-{serial}.bin", std::process::id())
}

fn payload(length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

/// What the lab matrix says about an encrypted transfer between two servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expected {
    /// Works, with this server as TLS client.
    Works(Side),
    /// Neither server can take the TLS-client role.
    Impossible,
    /// The only possible arrangement is known to truncate the file; the
    /// client must notice.
    Truncates,
}

fn expected(source: Server, destination: Server) -> Expected {
    let can_be_client = |server: Server| [GL1, GL2, PROFTPD, DRFTPD].contains(&server);
    if can_be_client(destination) {
        return Expected::Works(Side::Destination);
    }
    if !can_be_client(source) {
        return Expected::Impossible;
    }
    // The sender has to be the TLS client. Stock glftpd and ProFTPD truncate
    // against vsftpd; Pure-FTPd tolerates every sender.
    if destination == VSFTPD && (source == GL1 || source == PROFTPD) {
        Expected::Truncates
    } else {
        Expected::Works(Side::Source)
    }
}

/// One cell: seed a file on the source, transfer it, and check the bytes that
/// arrived by downloading them from the destination.
async fn cell(
    source: Server,
    destination: Server,
    secure: bool,
    options: &FxpOptions,
) -> Result<SecureMethod, String> {
    let mut from = open(source, secure).await;
    let mut to = open(destination, secure).await;
    let name = unique_name("fxp");
    let content = payload(300_000, u64::from(std::process::id()) + name.len() as u64);
    from.store(&name, 0, &mut content.as_slice())
        .await
        .map_err(|e| format!("seeding: {e}"))?;

    let outcome = fxp::transfer(
        &mut from,
        &mut to,
        name.as_bytes(),
        name.as_bytes(),
        options,
    )
    .await;
    let result = match outcome {
        Ok(outcome) => {
            let mut arrived = Vec::new();
            to.retrieve(&name, 0, &mut arrived)
                .await
                .map_err(|e| format!("reading back: {e}"))?;
            assert!(
                arrived == content,
                "{} -> {}: the transfer reported success but {} of {} bytes arrived intact",
                source.name,
                destination.name,
                arrived.len(),
                content.len()
            );
            assert_eq!(outcome.size, Some(300_000));
            Ok(outcome.method)
        }
        Err(error) => Err(error),
    };

    // Fresh sessions for the clean-up: a failed transfer may have left these out of step.
    drop((from, to));
    let mut from = open(source, secure).await;
    let _ = from.delete(&name).await;
    let mut to = open(destination, secure).await;
    let _ = to.delete(&name).await;

    match result {
        Ok(Some(method)) => Ok(method),
        // A clear transfer has no method; report it as a marker the caller ignores.
        Ok(None) => Ok(SecureMethod::Sscn(Side::Source)),
        Err(error) => Err(describe(&error)),
    }
}

fn describe(error: &FxpError) -> String {
    match error {
        FxpError::NoSecureMethod => "NoSecureMethod".to_owned(),
        FxpError::WrongSize { expected, actual } => format!("WrongSize {actual}/{expected}"),
        FxpError::Failed { side, reply } => format!("Failed {side:?} {}", reply.code()),
        FxpError::Refused { side, reply } => format!("Refused {side:?} {}", reply.code()),
        other => other.to_string(),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn clear_transfers_work_between_every_pair_both_ways_round() {
    let mut failures = Vec::new();
    for source in FIVE {
        for destination in FIVE {
            if source == destination {
                continue;
            }
            for passive in [Side::Source, Side::Destination] {
                let options = FxpOptions {
                    protect: false,
                    passive,
                    swap_on_refusal: false,
                    ..FxpOptions::default()
                };
                let result = cell(source, destination, false, &options).await;
                println!(
                    "CLEAR  {:>8} -> {:<8} passive={passive:?}: {result:?}",
                    source.name, destination.name
                );
                if let Err(error) = result {
                    failures.push(format!(
                        "{} -> {} passive={passive:?}: {error}",
                        source.name, destination.name
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "clear transfers that failed:\n{}",
        failures.join("\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn encrypted_transfers_match_the_observed_matrix() {
    let mut surprises = Vec::new();
    for source in FIVE {
        for destination in FIVE {
            if source == destination {
                continue;
            }
            for passive in [Side::Source, Side::Destination] {
                let options = FxpOptions {
                    protect: true,
                    passive,
                    swap_on_refusal: false,
                    ..FxpOptions::default()
                };
                let result = cell(source, destination, true, &options).await;
                let want = expected(source, destination);
                println!(
                    "SECURE {:>8} -> {:<8} passive={passive:?}: expected {want:?}, got {result:?}",
                    source.name, destination.name
                );
                let as_expected = match (want, &result) {
                    (Expected::Works(client), Ok(method)) => method.tls_client() == client,
                    (Expected::Impossible, Err(error)) => error == "NoSecureMethod",
                    // Detected one way or the other.
                    (Expected::Truncates, Err(error)) => {
                        error.starts_with("Failed") || error.starts_with("WrongSize")
                    }
                    // The truncation is a race between the two servers: now
                    // and then the file arrives whole, and `cell` has then
                    // compared it byte for byte. Nothing was there to notice.
                    (Expected::Truncates, Ok(_)) => true,
                    _ => false,
                };
                if !as_expected {
                    surprises.push(format!(
                        "{} -> {} passive={passive:?}: expected {want:?}, got {result:?}",
                        source.name, destination.name
                    ));
                }
            }
        }
    }
    assert!(
        surprises.is_empty(),
        "cells that differ from the lab matrix:\n{}",
        surprises.join("\n")
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn drftpd_with_glftpd() {
    for (source, destination) in [(GL2, DRFTPD), (DRFTPD, GL2)] {
        for (secure, passive) in [
            (false, Side::Source),
            (false, Side::Destination),
            (true, Side::Source),
            (true, Side::Destination),
        ] {
            let options = FxpOptions {
                protect: secure,
                passive,
                ..FxpOptions::default()
            };
            let result = cell(source, destination, secure, &options).await;
            println!(
                "DRFTPD {:>8} -> {:<8} secure={secure} passive={passive:?}: {result:?}",
                source.name, destination.name
            );
            assert!(
                result.is_ok(),
                "{} -> {} secure={secure} passive={passive:?}: {result:?}",
                source.name,
                destination.name
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn impossible_encryption_can_fall_back_to_clear_when_allowed() {
    let strict = FxpOptions {
        protect: true,
        ..FxpOptions::default()
    };
    assert_eq!(
        cell(PUREFTPD, VSFTPD, true, &strict).await,
        Err("NoSecureMethod".to_owned())
    );

    let lenient = FxpOptions {
        protect: true,
        when_unprotectable: Unprotectable::Clear,
        ..FxpOptions::default()
    };
    assert!(cell(PUREFTPD, VSFTPD, true, &lenient).await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn encryption_needs_encrypted_control_connections() {
    let mut from = open(GL1, false).await;
    let mut to = open(GL2, true).await;
    let result = fxp::transfer(
        &mut from,
        &mut to,
        b"whatever.bin",
        b"whatever.bin",
        &FxpOptions::default(),
    )
    .await;
    assert!(
        matches!(result, Err(FxpError::NotSecure(Side::Source))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_missing_source_file_is_refused_and_both_sessions_stay_usable() {
    let mut from = open(GL1, true).await;
    let mut to = open(GL2, true).await;
    let name = unique_name("missing");
    let result = fxp::transfer(
        &mut from,
        &mut to,
        name.as_bytes(),
        name.as_bytes(),
        &FxpOptions::default(),
    )
    .await;
    assert!(
        matches!(
            result,
            Err(FxpError::Refused {
                side: Side::Source,
                ..
            })
        ),
        "{result:?}"
    );
    assert!(
        from.noop().await.is_ok(),
        "the source session is out of step"
    );
    assert!(
        to.noop().await.is_ok(),
        "the destination session is out of step"
    );
    let _ = to.delete(&name).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn resumed_transfer() {
    // ProFTPD to Pure-FTPd, clear: the destination already has the first third.
    let mut from = open(PROFTPD, false).await;
    let mut to = open(PUREFTPD, false).await;
    let name = unique_name("resume");
    let content = payload(300_000, 7);
    from.store(&name, 0, &mut content.as_slice()).await.unwrap();
    to.store(&name, 0, &mut &content[..100_000]).await.unwrap();

    let options = FxpOptions {
        protect: false,
        offset: 100_000,
        ..FxpOptions::default()
    };
    let outcome = fxp::transfer(
        &mut from,
        &mut to,
        name.as_bytes(),
        name.as_bytes(),
        &options,
    )
    .await
    .unwrap();
    assert_eq!(outcome.size, Some(300_000));

    let mut arrived = Vec::new();
    to.retrieve(&name, 0, &mut arrived).await.unwrap();
    assert!(arrived == content, "the resumed file differs");
    from.delete(&name).await.unwrap();
    to.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn ninety_megabytes_between_two_glftpd_encrypted() {
    const SIZE: usize = 90 * 1024 * 1024;
    let mut from = open(GL1, true).await;
    let mut to = open(GL2, true).await;
    let name = unique_name("big");
    let content = payload(SIZE, 90);
    from.store(&name, 0, &mut content.as_slice()).await.unwrap();

    let started = std::time::Instant::now();
    let outcome = fxp::transfer(
        &mut from,
        &mut to,
        name.as_bytes(),
        name.as_bytes(),
        &FxpOptions::default(),
    )
    .await
    .unwrap();
    println!(
        "BIG 90 MiB gl1 -> gl2 encrypted in {:.1?} with {:?}",
        started.elapsed(),
        outcome.method
    );
    assert_eq!(outcome.size, Some(SIZE as u64));
    assert_eq!(
        outcome.method.map(SecureMethod::tls_client),
        Some(Side::Destination)
    );

    let mut arrived = Vec::with_capacity(SIZE);
    to.retrieve(&name, 0, &mut arrived).await.unwrap();
    assert!(
        arrived == content,
        "the 90 MiB file differs after the transfer"
    );
    from.delete(&name).await.unwrap();
    to.delete(&name).await.unwrap();
}

/// Two listeners of the same ProFTPD, the only server of the lab that can
/// compress: the ordinary one and the implicit-TLS one on port 990.
async fn open_proftpd_pair(secure_data: bool) -> (Session, Session) {
    let options = || SessionOptions {
        compress_on_local_network: true,
        ..SessionOptions::default()
    };
    let _ = secure_data;
    let explicit = Arc::new(RustlsSession::new(PROFTPD.host, &lab_trust()).unwrap());
    let implicit = Arc::new(RustlsSession::new(PROFTPD.host, &lab_trust()).unwrap());
    let mut source = Session::connect(
        PROFTPD.host,
        PROFTPD.port,
        Security::Explicit {
            tls: explicit,
            mechanism: AuthMechanism::Tls,
        },
        options(),
        Arc::new(Silent),
    )
    .await
    .expect("ProFTPD answers: is the lab up?");
    let mut destination = Session::connect(
        PROFTPD.host,
        990,
        Security::Implicit { tls: implicit },
        options(),
        Arc::new(Silent),
    )
    .await
    .unwrap();
    for session in [&mut source, &mut destination] {
        session
            .login(PROFTPD.user, PROFTPD.password, None)
            .await
            .unwrap();
        session.negotiate().await.unwrap();
    }
    (source, destination)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn site_to_site_transfers_are_compressed_when_both_servers_can() {
    // Without encryption between the servers: with it, two ProFTPD listeners
    // exchanging compressed data stall (see lab/NOTES.md, section 8).
    for protect in [false] {
        let (mut source, mut destination) = open_proftpd_pair(protect).await;
        let name = unique_name("fxp-z");
        let copy = unique_name("fxp-z-copy");
        // Compressible the way text is: every byte one of sixteen letters.
        // Not large: between two ProFTPD listeners compressed data moves at
        // well under 100 KB/s, however fast the network.
        let content: Vec<u8> = payload(300_000, 5)
            .into_iter()
            .map(|byte| b"etaoinshrdlucmfw"[usize::from(byte & 0x0f)])
            .collect();
        source
            .store(&name, 0, &mut content.as_slice())
            .await
            .unwrap();

        let options = FxpOptions {
            protect,
            compress: true,
            completion_timeout: Duration::from_secs(90),
            ..FxpOptions::default()
        };
        let outcome = fxp::transfer(
            &mut source,
            &mut destination,
            name.as_bytes(),
            copy.as_bytes(),
            &options,
        )
        .await
        .unwrap_or_else(|error| panic!("protect={protect}: {error}"));
        assert!(
            source.is_compressed() && destination.is_compressed(),
            "both were put in MODE Z"
        );
        assert_eq!(
            outcome.size,
            Some(content.len() as u64),
            "stored uncompressed"
        );
        assert_eq!(outcome.method.is_some(), protect);

        // Read back through this computer: the mode returns to plain by itself.
        let mut received = Vec::new();
        destination.retrieve(&copy, 0, &mut received).await.unwrap();
        assert!(!destination.is_compressed());
        assert!(
            received == content,
            "protect={protect}: what arrived is what was sent"
        );

        // Asked not to compress, both servers are told so again.
        let plain = FxpOptions {
            protect,
            compress: false,
            completion_timeout: Duration::from_secs(90),
            ..FxpOptions::default()
        };
        let again = unique_name("fxp-plain-copy");
        fxp::transfer(
            &mut source,
            &mut destination,
            name.as_bytes(),
            again.as_bytes(),
            &plain,
        )
        .await
        .unwrap();
        assert!(!source.is_compressed() && !destination.is_compressed());

        source.delete(&name).await.unwrap();
        destination.delete(&copy).await.unwrap();
        destination.delete(&again).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn compression_is_not_used_when_only_one_server_can() {
    let mut source = open(PROFTPD, false).await;
    let mut destination = open(GL1, false).await;
    let name = unique_name("fxp-z-one");
    let content = payload(200_000, 6);
    source
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap();
    let options = FxpOptions {
        protect: false,
        compress: true,
        ..FxpOptions::default()
    };
    fxp::transfer(
        &mut source,
        &mut destination,
        name.as_bytes(),
        name.as_bytes(),
        &options,
    )
    .await
    .unwrap();
    assert!(!source.is_compressed() && !destination.is_compressed());
    let mut received = Vec::new();
    destination.retrieve(&name, 0, &mut received).await.unwrap();
    assert!(
        received == content,
        "the file arrived as it is, not as compressed bytes"
    );
    source.delete(&name).await.unwrap();
    destination.delete(&name).await.unwrap();
}
