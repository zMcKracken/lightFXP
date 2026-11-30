// SPDX-License-Identifier: GPL-3.0-or-later

//! The session against the real servers of the Docker lab (`lab/`).
//!
//! Ignored by default because they need the containers. Run them with
//! `cargo xtask lab test`, which starts the servers, runs these tests and
//! shuts the lab down again.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::indexing_slicing,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lightfxp_ftp::{
    AuthMechanism, FtpError, ListMethod, Observer, Security, Session, SessionOptions,
};
use lightfxp_net::{
    Fingerprint, RustlsSession, TlsError, TlsVersion, TrustPolicy, certificates_from_pem,
};
use lightfxp_proto::{EntryKind, Reply, ServerKind};

/// One server of the lab, as described in `lab/README.md`.
struct Server {
    name: &'static str,
    host: &'static str,
    port: u16,
    user: &'static str,
    password: &'static str,
    kind: ServerKind,
    /// The listing method `ListMethod::Auto` must pick.
    auto_listing: ListMethod,
    /// Whether the server has `MLSD`.
    mlsd: bool,
    /// The host data connections go to, when it is not the control host.
    data_host: Option<&'static str>,
    /// The port for implicit TLS, where the server offers it.
    implicit_port: Option<u16>,
}

const GL1: Server = Server {
    implicit_port: Some(990),
    name: "gl1",
    host: "10.213.77.11",
    port: 1337,
    user: "tester",
    password: "tester",
    kind: ServerKind::Glftpd,
    auto_listing: ListMethod::StatL,
    mlsd: false,
    data_host: None,
};
const PROFTPD: Server = Server {
    implicit_port: Some(990),
    name: "proftpd",
    host: "10.213.77.21",
    port: 21,
    user: "tester",
    password: "tester",
    kind: ServerKind::ProFtpd,
    auto_listing: ListMethod::Mlsd,
    mlsd: true,
    data_host: None,
};
const PUREFTPD: Server = Server {
    implicit_port: None,
    name: "pureftpd",
    host: "10.213.77.22",
    port: 21,
    user: "tester",
    password: "tester",
    kind: ServerKind::PureFtpd,
    auto_listing: ListMethod::Mlsd,
    mlsd: true,
    data_host: None,
};
const VSFTPD: Server = Server {
    implicit_port: Some(990),
    name: "vsftpd",
    host: "10.213.77.23",
    port: 21,
    user: "tester",
    password: "tester",
    kind: ServerKind::Vsftpd,
    auto_listing: ListMethod::List,
    mlsd: false,
    data_host: None,
};
const DRFTPD: Server = Server {
    implicit_port: None,
    name: "drftpd",
    host: "10.213.77.31",
    port: 2121,
    user: "drftpd",
    password: "drftpd",
    kind: ServerKind::Drftpd,
    auto_listing: ListMethod::Mlsd,
    mlsd: true,
    data_host: Some("10.213.77.32"),
};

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

impl Transcript {
    fn text(&self) -> String {
        self.0.lock().unwrap().join("\n")
    }
}

async fn open(server: &Server, options: SessionOptions) -> (Session, Arc<Transcript>) {
    let transcript = Arc::new(Transcript::default());
    // A container can report healthy a little before it accepts connections
    // from outside (the Java servers especially), so a refusal is retried.
    let mut attempt = 0;
    let mut session = loop {
        match Session::connect(
            server.host,
            server.port,
            Security::None,
            options.clone(),
            transcript.clone(),
        )
        .await
        {
            Ok(session) => break session,
            Err(FtpError::Io(_) | FtpError::Closed) if attempt < 30 => {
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
    (session, transcript)
}

/// A file name no earlier test used: glftpd refuses to store a name twice.
fn unique_name(prefix: &str) -> String {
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

/// `DrFTPD` accepts uploads only once its slave has registered, which takes a
/// while after the containers start.
async fn wait_until_ready(server: &Server, session: &mut Session) {
    if server.kind != ServerKind::Drftpd {
        return;
    }
    for _ in 0..40 {
        let reply = session.raw("SITE SLAVES").await.unwrap();
        if reply.text_lossy().to_ascii_uppercase().contains("ONLINE") {
            return;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    panic!("the DrFTPD slave never came online");
}

/// Everything the session can do without TLS, against one server.
async fn exercise(server: &Server) {
    let (mut session, transcript) = open(server, SessionOptions::default()).await;
    let context = |what: &str| format!("{}: {what}\n{}", server.name, transcript.text());

    // Detection.
    assert_eq!(
        session.server_kind(),
        server.kind,
        "{}",
        context("server kind")
    );
    assert!(
        !session.pwd().await.unwrap().is_empty(),
        "{}",
        context("PWD")
    );
    wait_until_ready(server, &mut session).await;

    // Upload, then check the size the server reports.
    let name = unique_name("lfxp");
    let content = payload(300_000);
    let sent = session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert_eq!(sent, 300_000);
    assert_eq!(
        session.size(&name).await.unwrap(),
        300_000,
        "{}",
        context("SIZE")
    );

    // Automatic listing picks the method that suits the server and finds the file.
    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert_eq!(
        listing.method,
        server.auto_listing,
        "{}",
        context("automatic listing method")
    );
    assert!(
        listing.unrecognised.is_empty(),
        "{}: unreadable lines {:?}",
        server.name,
        listing.unrecognised
    );
    let entry = listing
        .entries
        .iter()
        .find(|entry| entry.name == name.as_bytes());
    let entry =
        entry.unwrap_or_else(|| panic!("{}", context("the uploaded file is not in the listing")));
    assert_eq!(
        (entry.kind, entry.size),
        (EntryKind::File, Some(300_000)),
        "{}",
        context("listing entry")
    );

    // Whole download, then a resumed one.
    let mut received = Vec::new();
    assert_eq!(
        session.retrieve(&name, 0, &mut received).await.unwrap(),
        300_000,
        "{}",
        context("RETR")
    );
    assert_eq!(
        received, content,
        "{}: downloaded bytes differ",
        server.name
    );

    let mut partial = content[..123_456].to_vec();
    let rest = session
        .retrieve(&name, 123_456, &mut partial)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert_eq!(rest, 300_000 - 123_456, "{}", context("resumed RETR"));
    assert_eq!(
        partial, content,
        "{}: resumed download differs",
        server.name
    );

    // The modification time is readable and recent.
    let modified = session
        .modification_time(&name)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert!(
        modified.utc && modified.year.is_some_and(|year| year >= 2026),
        "{}",
        context("MDTM")
    );

    // Refusals leave the session usable.
    let mut sink = Vec::new();
    let missing = session.retrieve("no-such-file.bin", 0, &mut sink).await;
    assert!(
        matches!(missing, Err(FtpError::Rejected { .. })),
        "{}",
        context("RETR of a missing file")
    );
    assert!(
        session.noop().await.is_ok(),
        "{}",
        context("NOOP after a refusal")
    );

    if let Some(data_host) = server.data_host {
        assert!(
            transcript.text().contains(&data_host.replace('.', ",")),
            "{}",
            context("the data connection should have gone to the slave")
        );
    }

    session
        .delete(&name)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    session.quit().await.unwrap();
}

/// Every listing method, forced, against one server.
async fn listing_methods(server: &Server) {
    // A file to look for.
    let (mut session, _) = open(server, SessionOptions::default()).await;
    wait_until_ready(server, &mut session).await;
    let name = unique_name("list");
    session
        .store(&name, 0, &mut &b"listing probe"[..])
        .await
        .unwrap();
    session.quit().await.unwrap();

    for method in [ListMethod::StatL, ListMethod::List, ListMethod::Mlsd] {
        let options = SessionOptions {
            list_method: method,
            ..SessionOptions::default()
        };
        let (mut session, transcript) = open(server, options).await;
        let result = session.list(None).await;
        let context = format!("{} {method:?}\n{}", server.name, transcript.text());

        if method == ListMethod::Mlsd && !server.mlsd {
            // No fallback happens behind the user's back: a forced method that
            // the server lacks is an error.
            assert!(
                matches!(result, Err(FtpError::Rejected { .. })),
                "{context}"
            );
        } else {
            let listing = result.unwrap_or_else(|error| panic!("{error}\n{context}"));
            assert_eq!(listing.method, method, "{context}");
            assert!(
                listing.unrecognised.is_empty(),
                "unreadable lines {:?}\n{context}",
                listing.unrecognised
            );
            let entry = listing
                .entries
                .iter()
                .find(|entry| entry.name == name.as_bytes());
            let entry = entry.unwrap_or_else(|| panic!("file not listed\n{context}"));
            assert_eq!(entry.kind, EntryKind::File, "{context}");
            assert_eq!(entry.size, Some(13), "{context}");
        }
        // The session is still in step whatever happened.
        assert!(session.noop().await.is_ok(), "{context}");
    }

    let (mut session, _) = open(server, SessionOptions::default()).await;
    session.delete(&name).await.unwrap();
}

/// FlashFXP "Send NOOP command during transfer": whatever a server does
/// with a command that arrives while a file moves, the file arrives whole
/// and the control connection stays in step.
async fn noop_during_transfer(server: &Server) {
    const LENGTH: usize = 30_000_000;
    let options = SessionOptions {
        noop_during_transfer: Some(Duration::from_secs(1)),
        ..SessionOptions::default()
    };
    let (mut session, transcript) = open(server, options).await;
    let context = |what: &str| format!("{}: {what}\n{}", server.name, transcript.text());
    wait_until_ready(server, &mut session).await;

    let name = unique_name("noop");
    let content = payload(LENGTH);
    let sent = session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert_eq!(sent, LENGTH as u64);
    let during_upload = count(&transcript, "> NOOP");

    // Downloaded into something that takes its time, so that the transfer
    // lasts a few seconds and several NOOPs go out while it runs.
    let (mut sink, mut drain) = tokio::io::duplex(256 * 1024);
    let slowly = tokio::spawn(async move {
        use tokio::io::AsyncReadExt as _;
        let mut received = Vec::with_capacity(LENGTH);
        let mut buffer = vec![0u8; 256 * 1024];
        loop {
            let read = drain.read(&mut buffer).await.unwrap();
            if read == 0 {
                return received;
            }
            received.extend_from_slice(&buffer[..read]);
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    });
    let received = session
        .retrieve(&name, 0, &mut sink)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    drop(sink);
    assert_eq!(received, LENGTH as u64, "{}", context("the download"));
    assert!(slowly.await.unwrap() == content, "{}", context("the bytes"));
    let during_download = count(&transcript, "> NOOP") - during_upload;
    assert!(
        during_download >= 2,
        "{}",
        context(&format!("{during_download} NOOPs during the download"))
    );

    // In step: each of these hears its own answer.
    assert!(!session.is_out_of_step(), "{}", context("replies owed"));
    assert!(
        !session.pwd().await.unwrap().is_empty(),
        "{}",
        context("PWD")
    );
    assert_eq!(
        session.size(&name).await.unwrap(),
        LENGTH as u64,
        "{}",
        context("SIZE")
    );
    // What this server did with them, for whoever reads the output.
    let said: Vec<String> = transcript
        .text()
        .lines()
        .skip_while(|line| !line.starts_with("> RETR"))
        .take_while(|line| !line.starts_with("> PWD"))
        .map(str::to_owned)
        .collect();
    eprintln!(
        "{}: {during_upload} NOOPs during the upload, {during_download} during the download\n  {}",
        server.name,
        said.join("\n  ")
    );
    session.delete(&name).await.unwrap();
}

macro_rules! lab_tests {
    ($($module:ident => $server:expr),+ $(,)?) => {$(
        mod $module {
            use super::*;

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn session() {
                exercise(&$server).await;
            }

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn listings() {
                listing_methods(&$server).await;
            }

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn noops_during_a_transfer() {
                noop_during_transfer(&$server).await;
            }
        }
    )+};
}

lab_tests! {
    glftpd => GL1,
    proftpd => PROFTPD,
    pureftpd => PUREFTPD,
    vsftpd => VSFTPD,
    drftpd => DRFTPD,
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn glftpd_xdupe_is_available_though_unannounced() {
    let (mut session, _) = open(&GL1, SessionOptions::default()).await;
    assert!(
        !session.features().xdupe(),
        "glftpd does not list XDUPE in FEAT"
    );
    assert!(session.server_kind().xdupe_unannounced());
    let reply = session.raw("SITE XDUPE 3").await.unwrap();
    assert_eq!(reply.code(), 200, "{}", reply.text_lossy());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn glftpd_refuses_a_duplicate_upload() {
    let (mut session, transcript) = open(&GL1, SessionOptions::default()).await;
    let name = unique_name("dupe");
    session.store(&name, 0, &mut &b"first"[..]).await.unwrap();
    let again = session.store(&name, 0, &mut &b"second"[..]).await;
    assert!(
        matches!(again, Err(FtpError::Rejected { code: 553, .. })),
        "{again:?}\n{}",
        transcript.text()
    );
    assert!(session.noop().await.is_ok());
    session.delete(&name).await.unwrap();
}

// ---------------------------------------------------------------------------
// TLS
// ---------------------------------------------------------------------------

/// The lab's own certificate authority, generated by `lab/gen-certs.sh`.
fn lab_ca() -> Vec<Vec<u8>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab/certs/ca.crt");
    let pem = std::fs::read(path).expect("lab/certs/ca.crt exists: run `cargo xtask lab certs`");
    certificates_from_pem(&pem).unwrap()
}

/// Trusts only the lab CA, between the given protocol versions.
fn lab_trust(min: TlsVersion, max: TlsVersion) -> TrustPolicy {
    TrustPolicy {
        system_roots: false,
        extra_roots: lab_ca(),
        min_version: min,
        max_version: max,
        ..TrustPolicy::default()
    }
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    Explicit(AuthMechanism),
    Implicit,
}

async fn open_tls(
    server: &Server,
    mode: Mode,
    policy: &TrustPolicy,
    options: SessionOptions,
) -> Result<(Session, Arc<Transcript>), FtpError> {
    let tls = Arc::new(RustlsSession::new(server.host, policy).unwrap());
    let (port, security) = match mode {
        Mode::Explicit(mechanism) => (server.port, Security::Explicit { tls, mechanism }),
        Mode::Implicit => (
            server
                .implicit_port
                .expect("the server has an implicit port"),
            Security::Implicit { tls },
        ),
    };
    let transcript = Arc::new(Transcript::default());
    let mut session =
        Session::connect(server.host, port, security, options, transcript.clone()).await?;
    session.login(server.user, server.password, None).await?;
    session.negotiate().await?;
    Ok((session, transcript))
}

/// Upload, listing and download over one secured session.
async fn secure_round_trip(server: &Server, mode: Mode, version: TlsVersion, protocol: &str) {
    let policy = lab_trust(version, version);
    let (mut session, transcript) = open_tls(server, mode, &policy, SessionOptions::default())
        .await
        .unwrap_or_else(|error| panic!("{} {mode:?} {protocol}: {error}", server.name));
    let context = |what: &str| {
        format!(
            "{} {mode:?} {protocol}: {what}\n{}",
            server.name,
            transcript.text()
        )
    };
    wait_until_ready(server, &mut session).await;

    assert_eq!(
        session.control_tls().map(|info| info.protocol.as_str()),
        Some(protocol),
        "{}",
        context("control")
    );

    let name = unique_name("tls");
    let content = payload(200_000);
    session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    let upload = session
        .last_data_tls()
        .cloned()
        .unwrap_or_else(|| panic!("{}", context("upload was not encrypted")));
    assert_eq!(
        upload.protocol,
        protocol,
        "{}",
        context("upload data connection")
    );

    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert!(
        listing
            .entries
            .iter()
            .any(|entry| entry.name == name.as_bytes()),
        "{}",
        context("listing")
    );

    let mut received = Vec::new();
    session
        .retrieve(&name, 0, &mut received)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert_eq!(received, content, "{}: bytes differ", server.name);
    let download = session
        .last_data_tls()
        .cloned()
        .unwrap_or_else(|| panic!("{}", context("download was not encrypted")));

    // Recorded for the plan: which servers let rustls resume the control session.
    println!(
        "RESUMPTION {:<9} {:<28} {protocol}: upload resumed={}, download resumed={}",
        server.name,
        format!("{mode:?}"),
        upload.resumed,
        download.resumed
    );

    let log = transcript.text();
    assert!(
        log.contains("> PBSZ 0") && log.contains("> PROT P"),
        "{}",
        context("PBSZ and PROT P are sent")
    );
    session.delete(&name).await.unwrap();
    session.quit().await.unwrap();
}

/// FlashFXP "After login use Clear Command Channel": on a server that
/// takes `CCC` the commands go in the clear after the login while the
/// data stays encrypted; on one that does not, nothing changes. Either
/// way everything a session does goes on working.
async fn clear_command_channel(server: &Server, mode: Mode, version: TlsVersion, clears: bool) {
    let policy = lab_trust(version, version);
    let options = SessionOptions {
        clear_command_channel: true,
        ..SessionOptions::default()
    };
    let (mut session, transcript) = open_tls(server, mode, &policy, options)
        .await
        .unwrap_or_else(|error| panic!("{} {mode:?} {version:?}: {error}", server.name));
    let context = |what: &str| {
        format!(
            "{} {mode:?} {version:?}: {what}\n{}",
            server.name,
            transcript.text()
        )
    };
    wait_until_ready(server, &mut session).await;
    assert_eq!(session.control_is_cleared(), clears, "{}", context("CCC"));
    let log = transcript.text();
    let position = |line: &str| {
        log.lines()
            .position(|logged| logged.starts_with(line))
            .unwrap_or_else(|| panic!("{}", context(&format!("no {line}"))))
    };
    // Asked once, after the login and after the data was told to be private.
    assert_eq!(count(&transcript, "> CCC"), 1, "{}", context("asked once"));
    assert!(
        position("> PASS") < position("> CCC"),
        "{}",
        context("order")
    );
    assert!(
        position("> PROT P") < position("> CCC"),
        "{}",
        context("order")
    );

    // Commands and answers, a listing, an upload, a download, a rename.
    assert!(
        !session.pwd().await.unwrap().is_empty(),
        "{}",
        context("PWD")
    );
    let name = unique_name("ccc");
    let content = payload(700_000);
    session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert!(
        session.last_data_tls().is_some(),
        "{}",
        context("the upload stays encrypted")
    );
    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert!(
        listing
            .entries
            .iter()
            .any(|entry| entry.name == name.as_bytes()),
        "{}",
        context("listing")
    );
    let mut received = Vec::new();
    session
        .retrieve(&name, 0, &mut received)
        .await
        .unwrap_or_else(|e| panic!("{}", context(&e.to_string())));
    assert!(received == content, "{}", context("the bytes"));
    assert!(
        session.last_data_tls().is_some(),
        "{}",
        context("the download stays encrypted")
    );
    assert_eq!(
        session.size(&name).await.unwrap(),
        700_000,
        "{}",
        context("SIZE")
    );
    session.delete(&name).await.unwrap();
    session.quit().await.unwrap();
}

macro_rules! ccc_tests {
    ($($name:ident => ($server:expr, $mode:expr, $version:expr, $clears:expr)),+ $(,)?) => {$(
        #[tokio::test(flavor = "multi_thread")]
        #[ignore = "needs the Docker lab: cargo xtask lab test"]
        async fn $name() {
            clear_command_channel(&$server, $mode, $version, $clears).await;
        }
    )+};
}

ccc_tests! {
    ccc_proftpd_tls13 => (PROFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls13, true),
    ccc_proftpd_tls12 => (PROFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls12, true),
    ccc_proftpd_implicit => (PROFTPD, Mode::Implicit, TlsVersion::Tls13, true),
    ccc_pureftpd_tls13 => (PUREFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls13, true),
    ccc_pureftpd_tls12 => (PUREFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls12, true),
    ccc_glftpd_keeps_encrypting => (GL1, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls13, false),
    ccc_vsftpd_keeps_encrypting => (VSFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls13, false),
    ccc_drftpd_keeps_encrypting => (DRFTPD, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls12, false),
}

macro_rules! tls_tests {
    ($($module:ident => $server:expr),+ $(,)?) => {$(
        mod $module {
            use super::*;

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn explicit_tls13() {
                secure_round_trip(&$server, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls13, "TLS 1.3").await;
            }

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn explicit_tls12() {
                secure_round_trip(&$server, Mode::Explicit(AuthMechanism::Tls), TlsVersion::Tls12, "TLS 1.2").await;
            }

            #[tokio::test(flavor = "multi_thread")]
            #[ignore = "needs the Docker lab: cargo xtask lab test"]
            async fn implicit() {
                if $server.implicit_port.is_some() {
                    secure_round_trip(&$server, Mode::Implicit, TlsVersion::Tls13, "TLS 1.3").await;
                    secure_round_trip(&$server, Mode::Implicit, TlsVersion::Tls12, "TLS 1.2").await;
                }
            }
        }
    )+};
}

tls_tests! {
    tls_glftpd => GL1,
    tls_proftpd => PROFTPD,
    tls_pureftpd => PUREFTPD,
    tls_vsftpd => VSFTPD,
    tls_drftpd => DRFTPD,
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_auth_ssl_on_glftpd() {
    secure_round_trip(
        &GL1,
        Mode::Explicit(AuthMechanism::Ssl),
        TlsVersion::Tls13,
        "TLS 1.3",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_control_encrypted_data_in_the_clear() {
    // "Secure file listing" and "Secure file transfers" both off: PROT C.
    let options = SessionOptions {
        protect_listings: false,
        protect_transfers: false,
        ..SessionOptions::default()
    };
    let policy = lab_trust(TlsVersion::Tls12, TlsVersion::Tls13);
    let (mut session, transcript) = open_tls(
        &PROFTPD,
        Mode::Explicit(AuthMechanism::Tls),
        &policy,
        options,
    )
    .await
    .unwrap();
    let name = unique_name("clear");
    session
        .store(&name, 0, &mut &b"sent over a clear data connection"[..])
        .await
        .unwrap();
    assert!(
        session.last_data_tls().is_none(),
        "the data connection must not be encrypted"
    );
    assert!(session.control_tls().is_some());
    let listing = session.list(None).await.unwrap();
    assert!(
        listing
            .entries
            .iter()
            .any(|entry| entry.name == name.as_bytes())
    );
    let log = transcript.text();
    assert!(
        log.contains("> PROT C") && !log.contains("> PROT P"),
        "{log}"
    );
    session.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_listings_protected_transfers_clear() {
    // The two options are independent: the level changes between operations.
    let options = SessionOptions {
        protect_listings: true,
        protect_transfers: false,
        list_method: ListMethod::List,
        ..SessionOptions::default()
    };
    let policy = lab_trust(TlsVersion::Tls12, TlsVersion::Tls13);
    let (mut session, transcript) =
        open_tls(&GL1, Mode::Explicit(AuthMechanism::Tls), &policy, options)
            .await
            .unwrap();
    let name = unique_name("mixed");
    session
        .store(&name, 0, &mut &b"clear data"[..])
        .await
        .unwrap();
    assert!(
        session.last_data_tls().is_none(),
        "the transfer must not be encrypted"
    );
    session.list(None).await.unwrap();
    assert!(
        session.last_data_tls().is_some(),
        "the listing must be encrypted"
    );
    let mut sink = Vec::new();
    session.retrieve(&name, 0, &mut sink).await.unwrap();
    assert!(
        session.last_data_tls().is_none(),
        "the transfer must not be encrypted"
    );
    assert_eq!(sink, b"clear data");
    let log = transcript.text();
    assert!(
        log.contains("> PROT P") && log.contains("> PROT C"),
        "{log}"
    );
    session.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_unknown_certificate_is_refused_then_accepted_by_fingerprint() {
    // No roots and no approved certificates: the lab's certificate is unknown.
    let strict = TrustPolicy {
        system_roots: false,
        ..TrustPolicy::default()
    };
    let refused = open_tls(
        &GL1,
        Mode::Explicit(AuthMechanism::Tls),
        &strict,
        SessionOptions::default(),
    )
    .await;
    let Err(FtpError::Tls(TlsError::UntrustedCertificate {
        fingerprint,
        certificate,
        ..
    })) = refused
    else {
        panic!(
            "an unknown certificate must be refused, got {:?}",
            refused.map(|_| "a session")
        );
    };
    assert_eq!(Fingerprint::of(&certificate), fingerprint);

    // The user approves it: the same certificate is now accepted by fingerprint alone.
    let approved = TrustPolicy {
        system_roots: false,
        pinned: vec![fingerprint],
        ..TrustPolicy::default()
    };
    let (mut session, _) = open_tls(
        &GL1,
        Mode::Explicit(AuthMechanism::Tls),
        &approved,
        SessionOptions::default(),
    )
    .await
    .unwrap();
    let name = unique_name("pin");
    session.store(&name, 0, &mut &b"pinned"[..]).await.unwrap();
    assert!(session.last_data_tls().is_some());
    session.delete(&name).await.unwrap();

    // A different approved fingerprint does not open the door.
    let other = TrustPolicy {
        system_roots: false,
        pinned: vec![Fingerprint::of(b"another")],
        ..TrustPolicy::default()
    };
    let refused = open_tls(
        &GL1,
        Mode::Explicit(AuthMechanism::Tls),
        &other,
        SessionOptions::default(),
    )
    .await;
    assert!(matches!(
        refused,
        Err(FtpError::Tls(TlsError::UntrustedCertificate { .. }))
    ));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn tls_system_roots_do_not_trust_the_lab() {
    // With the operating system's roots only, a private CA is not trusted.
    let policy = TrustPolicy::default();
    let refused = open_tls(
        &PROFTPD,
        Mode::Explicit(AuthMechanism::Tls),
        &policy,
        SessionOptions::default(),
    )
    .await;
    assert!(
        matches!(
            refused,
            Err(FtpError::Tls(TlsError::UntrustedCertificate { .. }))
        ),
        "must be refused"
    );
}

/// Whether each of a run of data connections resumed the control
/// connection's TLS session.
async fn resumptions(server: &Server, port: u16, version: TlsVersion) -> Vec<bool> {
    let policy = lab_trust(version, version);
    let tls = Arc::new(RustlsSession::new(server.host, &policy).unwrap());
    let security = Security::Explicit {
        tls,
        mechanism: AuthMechanism::Tls,
    };
    let transcript = Arc::new(Transcript::default());
    let mut session = Session::connect(
        server.host,
        port,
        security,
        SessionOptions::default(),
        transcript.clone(),
    )
    .await
    .unwrap_or_else(|error| panic!("{}:{port}: {error}. Is the lab up?", server.name));
    session
        .login(server.user, server.password, None)
        .await
        .unwrap();
    session.negotiate().await.unwrap();

    let context = |what: &str, error: &FtpError| -> ! {
        panic!(
            "{}:{port} {version:?}, {what}: {error}\n{}",
            server.name,
            transcript.text()
        )
    };
    let name = unique_name("reuse");
    let content = payload(50_000);
    let mut resumed = Vec::new();
    let mut note = |session: &Session| {
        resumed.push(session.last_data_tls().is_some_and(|info| info.resumed));
    };
    if let Err(error) = session.store(&name, 0, &mut content.as_slice()).await {
        context("the upload", &error);
    }
    note(&session);
    for round in 0..4 {
        if let Err(error) = session.list(None).await {
            context(&format!("listing {round}"), &error);
        }
        note(&session);
        let mut received = Vec::new();
        if let Err(error) = session.retrieve(&name, 0, &mut received).await {
            context(&format!("download {round}"), &error);
        }
        assert!(
            received == content,
            "{}: download {round} differs",
            server.name
        );
        note(&session);
    }
    session.delete(&name).await.unwrap();
    resumed
}

/// vsftpd and ProFTPD, as they ship, refuse a data connection that does not
/// resume the control connection's TLS session. The lab's main listeners
/// have that turned off because FXP needs it off; port 2121 of each has it
/// on. Nine data connections in a row must all be let through: the ninth
/// as much as the first.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn servers_that_insist_on_tls_session_reuse_are_satisfied_every_time() {
    for server in [&PROFTPD, &VSFTPD] {
        for version in [TlsVersion::Tls13, TlsVersion::Tls12] {
            let resumed = resumptions(server, 2121, version).await;
            println!("REUSE {:<9} strict {version:?}: {resumed:?}", server.name);
            assert_eq!(resumed, [true; 9], "{} {version:?}", server.name);
        }
    }
}

/// The same on the ordinary listeners, where nothing insists: recorded for
/// the lab notes. glftpd lets the first few data connections go without
/// resuming and resumes from then on; Pure-FTPd never resumes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn how_often_data_connections_resume_where_nothing_insists() {
    for server in [&GL1, &PROFTPD, &PUREFTPD, &VSFTPD] {
        for version in [TlsVersion::Tls13, TlsVersion::Tls12] {
            let resumed = resumptions(server, server.port, version).await;
            println!("REUSE {:<9} {version:?}: {resumed:?}", server.name);
            match server.name {
                // These resume every time, asked to or not.
                "proftpd" | "vsftpd" => {
                    assert_eq!(resumed, [true; 9], "{} {version:?}", server.name);
                }
                // glftpd settles into resuming after the first few.
                "gl1" => assert_eq!(
                    resumed.last(),
                    Some(&true),
                    "{} {version:?}: {resumed:?}",
                    server.name
                ),
                // Pure-FTPd does not resume at all, and does not mind.
                _ => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// MODE Z
// ---------------------------------------------------------------------------

/// Everything compressed, and the lab's private network not excepted.
fn compressing() -> SessionOptions {
    SessionOptions {
        compress_listings: true,
        compress_uploads: true,
        compress_downloads: true,
        compress_on_local_network: true,
        compression_level: 9,
        ..SessionOptions::default()
    }
}

/// Bytes that compress about as well as text does: every byte is one of
/// sixteen letters.
fn compressible(length: usize) -> Vec<u8> {
    payload(length)
        .into_iter()
        .map(|byte| b"etaoinshrdlucmfw"[usize::from(byte & 0x0f)])
        .collect()
}

fn count(transcript: &Transcript, line: &str) -> usize {
    transcript
        .text()
        .lines()
        .filter(|logged| *logged == line)
        .count()
}

async fn compressed_round_trip(session: &mut Session, transcript: &Transcript) {
    let name = unique_name("modez");
    let content = compressible(2_000_000);
    let context =
        |what: &str, error: &FtpError| -> ! { panic!("{what}: {error}\n{}", transcript.text()) };
    if let Err(error) = session.store(&name, 0, &mut content.as_slice()).await {
        context("the compressed upload", &error);
    }
    assert_eq!(
        session.size(&name).await.unwrap(),
        content.len() as u64,
        "stored uncompressed"
    );
    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|error| context("the compressed listing", &error));
    assert!(
        listing
            .entries
            .iter()
            .any(|entry| entry.name == name.as_bytes())
    );
    let mut received = Vec::new();
    if let Err(error) = session.retrieve(&name, 0, &mut received).await {
        context("the compressed download", &error);
    }
    assert!(received == content, "what came back is what went out");
    // Resuming works on the uncompressed offsets.
    let mut tail = Vec::new();
    session.retrieve(&name, 1_500_000, &mut tail).await.unwrap();
    assert!(
        tail == content[1_500_000..],
        "a resumed compressed download"
    );
    session.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn proftpd_compresses_listings_uploads_and_downloads() {
    let (mut session, transcript) = open(&PROFTPD, compressing()).await;
    assert!(session.can_compress());
    compressed_round_trip(&mut session, &transcript).await;
    assert!(session.is_compressed());
    assert_eq!(
        count(&transcript, "> MODE Z"),
        1,
        "the mode is set once, not for every transfer"
    );
    assert_eq!(count(&transcript, "> OPTS MODE Z LEVEL 9"), 1);

    // Back to plain when asked, and the command says so.
    assert!(!session.set_compression(false).await.unwrap());
    assert_eq!(count(&transcript, "> MODE S"), 1);
    session.quit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn compression_works_under_tls() {
    let policy = lab_trust(TlsVersion::Tls12, TlsVersion::Tls13);
    let (mut session, transcript) = open_tls(
        &PROFTPD,
        Mode::Explicit(AuthMechanism::Tls),
        &policy,
        compressing(),
    )
    .await
    .unwrap();
    compressed_round_trip(&mut session, &transcript).await;
    assert!(
        session.last_data_tls().is_some(),
        "compressed, then encrypted"
    );
    assert_eq!(count(&transcript, "> MODE Z"), 1);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn only_some_kinds_of_transfer_can_be_compressed() {
    // Downloads only: the mode goes back and forth as the transfers need.
    let options = SessionOptions {
        compress_listings: false,
        compress_uploads: false,
        ..compressing()
    };
    let (mut session, transcript) = open(&PROFTPD, options).await;
    let name = unique_name("modez-mixed");
    let content = compressible(300_000);
    session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap();
    assert_eq!(count(&transcript, "> MODE Z"), 0, "the upload goes plain");
    let mut received = Vec::new();
    session.retrieve(&name, 0, &mut received).await.unwrap();
    assert!(received == content);
    assert_eq!(count(&transcript, "> MODE Z"), 1);
    session.list(None).await.unwrap();
    assert_eq!(
        count(&transcript, "> MODE S"),
        1,
        "the listing goes plain again"
    );
    session.delete(&name).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn servers_without_compression_are_not_asked_for_it() {
    for server in [&GL1, &PUREFTPD, &VSFTPD] {
        let (mut session, transcript) = open(server, compressing()).await;
        assert!(!session.can_compress(), "{}", server.name);
        let name = unique_name("nomodez");
        let content = compressible(100_000);
        session
            .store(&name, 0, &mut content.as_slice())
            .await
            .unwrap();
        let mut received = Vec::new();
        session.retrieve(&name, 0, &mut received).await.unwrap();
        assert!(received == content, "{}", server.name);
        assert_eq!(count(&transcript, "> MODE Z"), 0, "{}", server.name);
        session.delete(&name).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn compression_is_left_off_on_the_local_network_unless_wanted_there() {
    // The lab is a private network: FlashFXP's "Disable for local network servers".
    let options = SessionOptions {
        compress_on_local_network: false,
        ..compressing()
    };
    let (mut session, transcript) = open(&PROFTPD, options).await;
    assert!(!session.can_compress());
    session.list(None).await.unwrap();
    assert_eq!(count(&transcript, "> MODE Z"), 0);
}

/// A limit of ProFTPD's own, recorded so that it is noticed if it goes
/// away: an upload whose compressed form expands enormously (here, two
/// megabytes of the same nine bytes) is aborted part of the way through.
/// Data that compresses as real files do is not affected; and the engine
/// sends a file that fails this way again without compression.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn proftpd_aborts_uploads_that_expand_enormously() {
    let (mut session, _) = open(&PROFTPD, compressing()).await;
    let name = unique_name("modez-extreme");
    let content: Vec<u8> = (0..2_000_000usize)
        .map(|index| b"LightFXP "[index % 9])
        .collect();
    let outcome = session.store(&name, 0, &mut content.as_slice()).await;
    assert!(
        matches!(outcome, Err(FtpError::Rejected { code: 451, .. })),
        "ProFTPD no longer refuses this: the note in lab/NOTES.md can go. {outcome:?}"
    );
    // The connection is still good, and without compression the file goes.
    session.give_up_compression();
    assert!(!session.can_compress());
    session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap();
    assert_eq!(session.size(&name).await.unwrap(), 2_000_000);
    // Downloads of the same file compress without trouble.
    let (mut again, _) = open(&PROFTPD, compressing()).await;
    let mut received = Vec::new();
    again.retrieve(&name, 0, &mut received).await.unwrap();
    assert!(again.is_compressed() && received == content);
    session.delete(&name).await.unwrap();
}

/// Commands typed by hand change the server's state behind the session's
/// back: the session has to notice, or the next transfer goes wrong.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn raw_commands_that_change_the_mode_are_noticed() {
    let (mut session, transcript) = open(&PROFTPD, compressing()).await;
    let name = unique_name("raw-state");
    let content = compressible(40_000);

    // Compression switched on by hand, then off by hand.
    session.raw("MODE Z").await.unwrap();
    assert!(session.is_compressed());
    session
        .store(&name, 0, &mut content.as_slice())
        .await
        .unwrap();
    assert_eq!(
        count(&transcript, "> MODE Z"),
        1,
        "already on: not sent again"
    );
    session.raw("MODE S").await.unwrap();
    assert!(!session.is_compressed());
    let mut received = Vec::new();
    session.retrieve(&name, 0, &mut received).await.unwrap();
    assert!(
        received == content,
        "the download was read as compressed, which it was again"
    );
    assert_eq!(count(&transcript, "> MODE Z"), 2);

    // The transfer type typed by hand is set again before a transfer.
    session.raw("TYPE A").await.unwrap();
    let mut again = Vec::new();
    session.retrieve(&name, 0, &mut again).await.unwrap();
    assert!(again == content, "binary, whatever was typed before");
    session.delete(&name).await.unwrap();
}
