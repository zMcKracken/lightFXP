// SPDX-License-Identifier: GPL-3.0-or-later

//! The legacy backend against the lab's deliberately old FTPS server: three
//! listeners, each old in its own way.
//!
//! | Port | What it offers |
//! |------|----------------|
//! | 21   | explicit TLS, versions 1.0 and 1.1 only, no `FEAT` |
//! | 990  | implicit TLS 1.0, RSA key exchange only |
//! | 2121 | explicit TLS 1.2, but only suites the default backend refuses |
//!
//! Ignored by default because they need the container. Run them with
//! `cargo xtask lab test`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lightfxp_ftp::{AuthMechanism, FtpError, Security, Session, SessionOptions, Silent};
use lightfxp_legacy_tls::{LegacyOptions, OldestVersion, OpenSslSession};
use lightfxp_net::{RustlsSession, TlsError, TlsSession, TrustPolicy, certificates_from_pem};

const LEGACY: &str = "10.213.77.51";

fn lab_trust() -> TrustPolicy {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    TrustPolicy {
        system_roots: false,
        extra_roots: certificates_from_pem(&pem).unwrap(),
        ..TrustPolicy::default()
    }
}

fn unique(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("{prefix}-{seconds}-{}-{serial}.bin", std::process::id())
}

fn payload(length: usize) -> Vec<u8> {
    let mut state = 0x1234_5678_9abc_def1_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

fn security(port: u16, tls: Arc<dyn TlsSession>) -> Security {
    if port == 990 {
        Security::Implicit { tls }
    } else {
        Security::Explicit {
            tls,
            mechanism: AuthMechanism::Tls,
        }
    }
}

/// Connects, waiting for the lab if it is still starting.
async fn connect(port: u16, tls: Arc<dyn TlsSession>) -> Result<Session, FtpError> {
    let mut attempt = 0;
    loop {
        match Session::connect(
            LEGACY,
            port,
            security(port, tls.clone()),
            SessionOptions::default(),
            Arc::new(Silent),
        )
        .await
        {
            Err(FtpError::Io(_)) if attempt < 15 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            other => return other,
        }
    }
}

fn legacy(oldest: OldestVersion) -> Arc<dyn TlsSession> {
    let options = LegacyOptions {
        oldest,
        ciphers: String::new(),
    };
    Arc::new(OpenSslSession::new(LEGACY, &lab_trust(), &options).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn each_legacy_listener_is_reached_and_transfers_work() {
    for (port, protocols) in [
        (21, &["TLS 1.0", "TLS 1.1"][..]),
        (990, &["TLS 1.0"][..]),
        (2121, &["TLS 1.2"][..]),
    ] {
        let mut session = connect(port, legacy(OldestVersion::Tls10))
            .await
            .unwrap_or_else(|error| panic!("port {port}: {error}. Is the lab up?"));
        let control = session.control_tls().cloned().unwrap();
        assert!(
            protocols.contains(&control.protocol.as_str()),
            "port {port}: {control:?}"
        );
        session.login("tester", "tester", None).await.unwrap();
        session.negotiate().await.unwrap();

        let name = unique("legacy");
        let content = payload(300_000);
        session
            .store(&name, 0, &mut content.as_slice())
            .await
            .unwrap_or_else(|error| panic!("port {port}: upload: {error}"));
        let upload = session
            .last_data_tls()
            .cloned()
            .unwrap_or_else(|| panic!("port {port}: the upload was encrypted"));
        let listing = session
            .list(None)
            .await
            .unwrap_or_else(|error| panic!("port {port}: listing: {error}"));
        assert!(
            listing
                .entries
                .iter()
                .any(|entry| entry.name == name.as_bytes()),
            "port {port}"
        );
        let mut received = Vec::new();
        session
            .retrieve(&name, 0, &mut received)
            .await
            .unwrap_or_else(|error| panic!("port {port}: download: {error}"));
        assert!(
            received == content,
            "port {port}: what came back is what went out"
        );
        let download = session.last_data_tls().cloned().unwrap();
        // Not just the first few: a long run of data connections, each ending
        // the way downloads do, keeps resuming.
        for round in 0..6 {
            let mut again = Vec::new();
            session.retrieve(&name, 0, &mut again).await.unwrap();
            session.list(None).await.unwrap();
            assert!(
                session.last_data_tls().is_some_and(|info| info.resumed),
                "port {port}: data connection {round} of the long run did not resume"
            );
        }

        assert_eq!(
            upload.protocol, control.protocol,
            "port {port}: the data connection speaks the same version"
        );
        assert!(
            upload.resumed && download.resumed,
            "port {port}: data connections resume the control connection's session: {upload:?} {download:?}"
        );
        println!(
            "LEGACY port {port}: {} {}, data resumed",
            control.protocol, control.cipher
        );
        session.delete(&name).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_default_backend_refuses_every_legacy_listener_with_a_clear_error() {
    for port in [21, 990, 2121] {
        let modern: Arc<dyn TlsSession> =
            Arc::new(RustlsSession::new(LEGACY, &lab_trust()).unwrap());
        let refused = connect(port, modern).await;
        match refused {
            // Told apart from other failures: this is what the offer of
            // the legacy backend hangs on.
            Err(FtpError::Tls(TlsError::Outdated(reason))) => {
                println!("MODERN port {port}: refused, {reason}");
                assert!(!reason.is_empty());
            }
            // An implicit listener that drops the connection mid-handshake.
            Err(FtpError::Io(_) | FtpError::Closed) if port == 990 => {}
            other => panic!(
                "port {port}: the default backend should not get through: {:?}",
                other.map(|_| ())
            ),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_certificate_is_checked_as_strictly_as_ever() {
    // Nothing trusted: the certificate is refused, and shown.
    let nothing = TrustPolicy {
        system_roots: false,
        ..TrustPolicy::default()
    };
    let strict: Arc<dyn TlsSession> =
        Arc::new(OpenSslSession::new(LEGACY, &nothing, &LegacyOptions::default()).unwrap());
    let refused = connect(21, strict).await;
    let Err(FtpError::Tls(TlsError::UntrustedCertificate {
        fingerprint,
        certificate,
        reason,
    })) = refused
    else {
        panic!(
            "an unknown certificate must be refused: {:?}",
            refused.map(|_| ())
        );
    };
    assert!(!certificate.is_empty() && !reason.is_empty(), "{reason}");

    // Approved by its fingerprint, as the interface does after asking.
    let pinned = TrustPolicy {
        pinned: vec![fingerprint],
        ..nothing.clone()
    };
    let approved: Arc<dyn TlsSession> =
        Arc::new(OpenSslSession::new(LEGACY, &pinned, &LegacyOptions::default()).unwrap());
    let mut session = connect(21, approved.clone()).await.unwrap();
    assert_eq!(
        lightfxp_net::Fingerprint::of(&approved.control_certificate().unwrap()),
        fingerprint
    );
    session.login("tester", "tester", None).await.unwrap();
    session.list(None).await.unwrap();
    assert!(
        session.last_data_tls().is_some(),
        "the data connection's certificate is the approved one"
    );

    // Another fingerprint approves nothing.
    let other = TrustPolicy {
        pinned: vec![lightfxp_net::Fingerprint::of(b"some other certificate")],
        ..nothing
    };
    let wrong: Arc<dyn TlsSession> =
        Arc::new(OpenSslSession::new(LEGACY, &other, &LegacyOptions::default()).unwrap());
    assert!(matches!(
        connect(21, wrong).await,
        Err(FtpError::Tls(TlsError::UntrustedCertificate { .. }))
    ));

    // A certificate for another name is refused even from a trusted authority.
    let options = LegacyOptions::default();
    let misnamed: Arc<dyn TlsSession> = Arc::new(
        OpenSslSession::new("not-the-server.example.org", &lab_trust(), &options).unwrap(),
    );
    let refused = Session::connect(
        LEGACY,
        21,
        security(21, misnamed),
        SessionOptions::default(),
        Arc::new(Silent),
    )
    .await;
    let Err(FtpError::Tls(TlsError::UntrustedCertificate { reason, .. })) = refused else {
        panic!(
            "a certificate for another name must be refused: {:?}",
            refused.map(|_| ())
        );
    };
    println!("MISNAMED: {reason}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_oldest_version_allowed_is_respected() {
    // The listener on 21 has nothing newer than TLS 1.1.
    let refused = connect(21, legacy(OldestVersion::Tls12)).await;
    assert!(
        matches!(refused, Err(FtpError::Tls(TlsError::Handshake(_)))),
        "{:?}",
        refused.map(|_| ())
    );
    // TLS 1.1 as the floor: 1.1 is what is negotiated there.
    let session = connect(21, legacy(OldestVersion::Tls11)).await.unwrap();
    assert_eq!(session.control_tls().unwrap().protocol, "TLS 1.1");
    // And the implicit listener, which has only 1.0, is out of reach with that floor.
    let refused = connect(990, legacy(OldestVersion::Tls11)).await;
    assert!(refused.is_err());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_cipher_list_of_ones_own_is_what_gets_used() {
    let options = LegacyOptions {
        oldest: OldestVersion::Tls10,
        ciphers: "AES128-SHA".to_owned(),
    };
    let tls: Arc<dyn TlsSession> =
        Arc::new(OpenSslSession::new(LEGACY, &lab_trust(), &options).unwrap());
    let session = connect(21, tls).await.unwrap();
    assert_eq!(session.control_tls().unwrap().cipher, "AES128-SHA");

    // A suite the server does not have: no connection.
    let options = LegacyOptions {
        oldest: OldestVersion::Tls10,
        ciphers: "CAMELLIA256-SHA".to_owned(),
    };
    let tls: Arc<dyn TlsSession> =
        Arc::new(OpenSslSession::new(LEGACY, &lab_trust(), &options).unwrap());
    assert!(matches!(
        connect(21, tls).await,
        Err(FtpError::Tls(TlsError::Handshake(_)))
    ));
}
