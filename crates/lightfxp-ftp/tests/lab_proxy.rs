// SPDX-License-Identifier: GPL-3.0-or-later

//! The session through the real proxies of the Docker lab: OpenSSH's
//! dynamic forwarding (SOCKS 4, 4a, 5), microsocks (SOCKS 5 with a
//! password), tinyproxy (HTTP CONNECT, with and without Basic
//! authentication) and proxy-suite's ftp-proxy.
//!
//! Ignored by default because they need the containers. Run them with
//! `cargo xtask lab test`.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lightfxp_ftp::{
    AuthMechanism, Destination, FtpError, FtpProxy, FtpProxyKind, Observer, Security, Session,
    SessionOptions,
};
use lightfxp_net::{
    ProxyError, RustlsSession, TrustPolicy, Tunnel, TunnelKind, certificates_from_pem,
};
use lightfxp_proto::Reply;

const PROXY: &str = "10.213.77.71";
/// The servers by the names the lab's own DNS gives them: only a proxy
/// inside the lab can resolve these.
const PROFTPD_NAME: &str = "proftpd";
const PROFTPD: &str = "10.213.77.21";
const GL1: &str = "10.213.77.11";

#[derive(Default)]
struct Transcript(Mutex<Vec<String>>);

impl Observer for Transcript {
    fn command(&self, text: &str) {
        self.0.lock().unwrap().push(format!("> {text}"));
    }
    fn reply(&self, reply: &Reply) {
        self.0
            .lock()
            .unwrap()
            .push(format!("< {} {}", reply.code(), reply.text_lossy()));
    }
    fn note(&self, text: &str) {
        self.0.lock().unwrap().push(format!("# {text}"));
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
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

fn tunnel(kind: TunnelKind, port: u16, user: &str, password: &str) -> SessionOptions {
    SessionOptions {
        proxy: Some(Tunnel {
            kind,
            host: PROXY.to_owned(),
            port,
            user: user.to_owned(),
            password: password.to_owned(),
        }),
        ..SessionOptions::default()
    }
}

fn lab_tls(host: &str) -> Security {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    let trust = TrustPolicy {
        system_roots: false,
        extra_roots: certificates_from_pem(&pem).unwrap(),
        ..TrustPolicy::default()
    };
    Security::Explicit {
        tls: Arc::new(RustlsSession::new(host, &trust).unwrap()),
        mechanism: AuthMechanism::Tls,
    }
}

/// Connects, waiting for the lab if it is still starting.
async fn connect(
    host: &str,
    port: u16,
    security: Security,
    options: SessionOptions,
) -> Result<(Session, Arc<Transcript>), FtpError> {
    let transcript = Arc::new(Transcript::default());
    let mut attempt = 0;
    loop {
        match Session::connect(
            host,
            port,
            security.clone(),
            options.clone(),
            transcript.clone(),
        )
        .await
        {
            Ok(session) => return Ok((session, transcript)),
            // A refusal by the proxy is an answer, not a server still starting.
            Err(error @ FtpError::Proxy(ProxyError::Authentication)) => return Err(error),
            Err(_) if attempt < 15 => {
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(error) => return Err(error),
        }
    }
}

async fn log_in(
    host: &str,
    port: u16,
    security: Security,
    options: SessionOptions,
) -> (Session, Arc<Transcript>) {
    let (mut session, transcript) = connect(host, port, security, options)
        .await
        .unwrap_or_else(|error| panic!("{host}:{port} through the proxy: {error}. Is the lab up?"));
    session.login("tester", "tester", None).await.unwrap();
    session.negotiate().await.unwrap();
    (session, transcript)
}

/// Uploads, lists, downloads and deletes: three data connections.
async fn exercise(session: &mut Session, transcript: &Transcript) {
    let name = unique("proxy");
    let content = payload(400_000);
    let fail = |what: &str, error: &FtpError| -> ! {
        panic!(
            "{what}: {error}\n{}",
            transcript.0.lock().unwrap().join("\n")
        )
    };
    if let Err(error) = session.store(&name, 0, &mut &content[..]).await {
        fail("upload", &error);
    }
    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|error| fail("listing", &error));
    assert!(
        listing
            .entries
            .iter()
            .any(|entry| entry.name == name.as_bytes()),
        "{name} is listed"
    );
    let mut back = Vec::new();
    if let Err(error) = session.retrieve(&name, 0, &mut back).await {
        fail("download", &error);
    }
    assert!(
        back == content,
        "what came back through the proxy is what went out"
    );
    session.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn socks4_through_openssh() {
    let (mut session, transcript) = log_in(
        PROFTPD,
        21,
        Security::None,
        tunnel(TunnelKind::Socks4, 1080, "", ""),
    )
    .await;
    exercise(&mut session, &transcript).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn socks4a_lets_the_proxy_resolve_the_name() {
    // "proftpd" means nothing outside the lab: only the proxy can find it.
    assert!(
        tokio::net::lookup_host((PROFTPD_NAME, 21))
            .await
            .map_or(true, |mut found| found.next().is_none()),
        "this computer must not be able to resolve the lab's names for the test to mean anything"
    );
    let (mut session, transcript) = log_in(
        PROFTPD_NAME,
        21,
        Security::None,
        tunnel(TunnelKind::Socks4a, 1080, "", ""),
    )
    .await;
    exercise(&mut session, &transcript).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn socks5_through_openssh_by_name_and_by_address() {
    for host in [PROFTPD_NAME, PROFTPD] {
        let (mut session, transcript) = log_in(
            host,
            21,
            Security::None,
            tunnel(TunnelKind::Socks5, 1080, "", ""),
        )
        .await;
        exercise(&mut session, &transcript).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn socks5_with_a_password_through_microsocks() {
    let (mut session, transcript) = log_in(
        PROFTPD_NAME,
        21,
        Security::None,
        tunnel(TunnelKind::Socks5, 1081, "tester", "tester"),
    )
    .await;
    exercise(&mut session, &transcript).await;

    for (user, password) in [("tester", "wrong"), ("", "")] {
        let refused = connect(
            PROFTPD,
            21,
            Security::None,
            tunnel(TunnelKind::Socks5, 1081, user, password),
        )
        .await;
        assert!(
            matches!(refused, Err(FtpError::Proxy(ProxyError::Authentication))),
            "{user:?}/{password:?}: {:?}",
            refused.map(|_| ())
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn http_connect_through_tinyproxy() {
    for host in [PROFTPD_NAME, PROFTPD] {
        let (mut session, transcript) = log_in(
            host,
            21,
            Security::None,
            tunnel(TunnelKind::Http, 8888, "", ""),
        )
        .await;
        exercise(&mut session, &transcript).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn http_connect_with_basic_authentication() {
    let (mut session, transcript) = log_in(
        PROFTPD,
        21,
        Security::None,
        tunnel(TunnelKind::Http, 8889, "tester", "tester"),
    )
    .await;
    exercise(&mut session, &transcript).await;

    for (user, password) in [("tester", "wrong"), ("", "")] {
        let refused = connect(
            PROFTPD,
            21,
            Security::None,
            tunnel(TunnelKind::Http, 8889, user, password),
        )
        .await;
        assert!(
            matches!(refused, Err(FtpError::Proxy(ProxyError::Authentication))),
            "{user:?}/{password:?}: {:?}",
            refused.map(|_| ())
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_runs_inside_every_kind_of_tunnel() {
    for (kind, port, user, password) in [
        (TunnelKind::Socks4, 1080, "", ""),
        (TunnelKind::Socks5, 1080, "", ""),
        (TunnelKind::Socks5, 1081, "tester", "tester"),
        (TunnelKind::Http, 8888, "", ""),
    ] {
        // glftpd by address: its certificate names the address.
        let (mut session, transcript) =
            log_in(GL1, 1337, lab_tls(GL1), tunnel(kind, port, user, password)).await;
        assert!(session.control_tls().is_some(), "{kind:?}");
        exercise(&mut session, &transcript).await;
        assert!(
            session.last_data_tls().is_some(),
            "{kind:?}: the data connection was encrypted too"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_proxy_that_cannot_reach_the_server_says_so() {
    for (kind, port) in [
        (TunnelKind::Socks4, 1080),
        (TunnelKind::Socks5, 1080),
        (TunnelKind::Http, 8888),
    ] {
        // Port 9 on the proxy's own machine: nothing listens there.
        let options = tunnel(kind, port, "", "");
        let refused = Session::connect(
            "127.0.0.1",
            9,
            Security::None,
            options,
            Arc::new(Transcript::default()),
        )
        .await;
        assert!(
            matches!(refused, Err(FtpError::Proxy(ProxyError::Refused(_)))),
            "{kind:?}: {:?}",
            refused.map(|_| ())
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_ftp_proxy_is_told_where_to_go_in_the_user_name() {
    for kind in [FtpProxyKind::UserHostColonPort] {
        let proxy = FtpProxy {
            kind,
            host: PROXY.to_owned(),
            port: 2121,
            user: String::new(),
            password: String::new(),
        };
        let (mut session, transcript) =
            connect(PROXY, 2121, Security::None, SessionOptions::default())
                .await
                .unwrap_or_else(|error| panic!("the FTP proxy: {error}. Is the lab up?"));
        let site = Destination {
            host: PROFTPD,
            port: 21,
            user: "tester",
            password: "tester",
        };
        let reply = session
            .login_through(&proxy, site, None)
            .await
            .unwrap_or_else(|error| {
                panic!(
                    "{kind:?}: {error}\n{}",
                    transcript.0.lock().unwrap().join("\n")
                )
            });
        assert_eq!(reply.code(), 230);
        session.negotiate().await.unwrap();
        // Data connections go to the proxy, which relays them.
        exercise(&mut session, &transcript).await;
        let log = transcript.0.lock().unwrap().join("\n");
        assert!(
            log.contains(&format!("> USER tester@{PROFTPD}:21")),
            "{log}"
        );
        assert!(
            !log.contains("PASS tester"),
            "the password is masked in the log"
        );
    }
}
