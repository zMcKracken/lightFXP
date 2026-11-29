// SPDX-License-Identifier: GPL-3.0-or-later

//! The session against a real FTP server (libunftp) running inside the test
//! process, on a loopback port. No Docker needed, so these run everywhere.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lightfxp_ftp::{FtpError, ListMethod, Observer, Security, Session, SessionOptions};
use lightfxp_proto::{EntryKind, Reply};
use tokio::net::TcpListener;

/// Starts a server rooted at `root` and returns its address.
async fn start_server(root: PathBuf) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let root = root.clone();
            let server = libunftp::ServerBuilder::new(Box::new(move || {
                unftp_sbe_fs::Filesystem::new(root.clone()).unwrap()
            }))
            .greeting("LightFXP test server")
            .build()
            .unwrap();
            tokio::spawn(async move {
                let _ = server.service(stream).await;
            });
        }
    });
    address
}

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
}

impl Transcript {
    fn text(&self) -> String {
        self.0.lock().unwrap().join("\n")
    }
}

async fn session(address: SocketAddr, options: SessionOptions) -> (Session, Arc<Transcript>) {
    let transcript = Arc::new(Transcript::default());
    let mut session = Session::connect(
        "127.0.0.1",
        address.port(),
        Security::None,
        options,
        transcript.clone(),
    )
    .await
    .unwrap();
    session
        .login("tester", "not-a-real-password", None)
        .await
        .unwrap();
    session.negotiate().await.unwrap();
    (session, transcript)
}

/// Deterministic bytes that do not repeat on any short period.
fn payload(length: usize) -> Vec<u8> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[0]
        })
        .collect()
}

fn names(listing: &lightfxp_ftp::Listing) -> Vec<String> {
    let mut names: Vec<String> = listing
        .entries
        .iter()
        .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn login_and_negotiation() {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, transcript) = session(address, SessionOptions::default()).await;

    assert_eq!(session.greeting().code(), 220);
    assert!(
        !session.features().is_empty(),
        "the server announces features"
    );
    assert_eq!(session.pwd().await.unwrap(), b"/");
    session.noop().await.unwrap();

    let log = transcript.text();
    assert!(log.contains("> USER tester"), "{log}");
    assert!(log.contains("> PASS ****"), "{log}");
    assert!(
        !log.contains("not-a-real-password"),
        "the password leaked into the log:\n{log}"
    );
    session.quit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn upload_list_and_download() {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, _) = session(address, SessionOptions::default()).await;

    let content = payload(300_000);
    let sent = session
        .store("release.r00", 0, &mut content.as_slice())
        .await
        .unwrap();
    assert_eq!(sent, 300_000);
    assert_eq!(
        std::fs::read(root.path().join("release.r00")).unwrap(),
        content
    );

    assert_eq!(session.size("release.r00").await.unwrap(), 300_000);

    let listing = session.list(None).await.unwrap();
    assert!(
        listing.unrecognised.is_empty(),
        "{:?}",
        listing.unrecognised
    );
    let entry = listing
        .entries
        .iter()
        .find(|entry| entry.name == b"release.r00")
        .expect("the file is listed");
    assert_eq!((entry.kind, entry.size), (EntryKind::File, Some(300_000)));

    let mut received = Vec::new();
    let got = session
        .retrieve("release.r00", 0, &mut received)
        .await
        .unwrap();
    assert_eq!(got, 300_000);
    assert_eq!(received, content);
}

#[tokio::test(flavor = "multi_thread")]
async fn both_data_listing_methods_agree() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("a file.txt"), b"hello").unwrap();
    std::fs::create_dir(root.path().join("Sub Dir")).unwrap();
    let address = start_server(root.path().to_owned()).await;

    for method in [ListMethod::List, ListMethod::Mlsd] {
        let options = SessionOptions {
            list_method: method,
            list_flags: String::new(),
            ..SessionOptions::default()
        };
        let (mut session, transcript) = session(address, options).await;
        let listing = session.list(None).await.unwrap();
        assert_eq!(listing.method, method);
        assert!(
            listing.unrecognised.is_empty(),
            "{method:?}: {:?}",
            listing.unrecognised
        );
        assert_eq!(
            names(&listing),
            ["Sub Dir", "a file.txt"],
            "{method:?}\n{}",
            transcript.text()
        );

        let file = listing
            .entries
            .iter()
            .find(|entry| entry.name == b"a file.txt")
            .unwrap();
        assert_eq!(
            (file.kind, file.size),
            (EntryKind::File, Some(5)),
            "{method:?}"
        );
        let directory = listing
            .entries
            .iter()
            .find(|entry| entry.name == b"Sub Dir")
            .unwrap();
        assert_eq!(directory.kind, EntryKind::Directory, "{method:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn resumed_download() {
    let root = tempfile::tempdir().unwrap();
    let content = payload(200_000);
    std::fs::write(root.path().join("big.bin"), &content).unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, transcript) = session(address, SessionOptions::default()).await;

    // The first 80 000 bytes are already on disk; fetch the rest.
    let mut local = content[..80_000].to_vec();
    let got = session
        .retrieve("big.bin", 80_000, &mut local)
        .await
        .unwrap();
    assert_eq!(got, 120_000, "{}", transcript.text());
    assert_eq!(local, content);
    assert!(transcript.text().contains("> REST 80000"));
}

#[tokio::test(flavor = "multi_thread")]
async fn directories_rename_and_delete() {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, _) = session(address, SessionOptions::default()).await;

    session.mkdir("incoming").await.unwrap();
    session.cwd("incoming").await.unwrap();
    assert_eq!(session.pwd().await.unwrap(), b"/incoming");

    session.store("one.txt", 0, &mut &b"one"[..]).await.unwrap();
    session.rename("one.txt", "two.txt").await.unwrap();
    assert!(exists(root.path(), "incoming/two.txt") && !exists(root.path(), "incoming/one.txt"));

    session.delete("two.txt").await.unwrap();
    session.cdup().await.unwrap();
    assert_eq!(session.pwd().await.unwrap(), b"/");
    session.rmdir("incoming").await.unwrap();
    assert!(!exists(root.path(), "incoming"));
}

fn exists(root: &Path, relative: &str) -> bool {
    root.join(relative).exists()
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_are_errors_and_the_session_survives_them() {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, _) = session(address, SessionOptions::default()).await;

    let mut sink = Vec::new();
    let error = session
        .retrieve("missing.bin", 0, &mut sink)
        .await
        .unwrap_err();
    assert!(
        matches!(error, FtpError::Rejected { code: 550, .. }),
        "{error}"
    );
    assert!(sink.is_empty());

    assert!(session.cwd("no-such-directory").await.is_err());
    assert!(session.size("missing.bin").await.is_err());

    // The control connection is still in step after the failures.
    assert_eq!(session.pwd().await.unwrap(), b"/");
    session
        .store("after.txt", 0, &mut &b"still works"[..])
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(root.path().join("after.txt")).unwrap(),
        b"still works"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn raw_commands_return_the_reply_whatever_it_is() {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, _) = session(address, SessionOptions::default()).await;

    assert!(session.raw("NOOP").await.unwrap().is_positive_completion());
    assert!(session.raw("XYZZY nonsense").await.unwrap().is_negative());
    assert!(matches!(
        session.raw("NOOP\r\nDELE x").await,
        Err(FtpError::InvalidArgument { .. })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn names_that_would_inject_commands_are_refused_before_sending() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("victim.txt"), b"keep me").unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, transcript) = session(address, SessionOptions::default()).await;

    let hostile = "x\r\nDELE victim.txt";
    let mut sink = Vec::new();
    assert!(matches!(
        session.retrieve(hostile, 0, &mut sink).await,
        Err(FtpError::InvalidArgument { .. })
    ));
    assert!(matches!(
        session.delete(hostile).await,
        Err(FtpError::InvalidArgument { .. })
    ));
    assert!(exists(root.path(), "victim.txt"));
    assert!(!transcript.text().contains("DELE"), "{}", transcript.text());
}
