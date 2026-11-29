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

use lightfxp_ftp::{FtpError, ListMethod, Observer, Session, SessionOptions};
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
}

const GL1: Server = Server {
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
