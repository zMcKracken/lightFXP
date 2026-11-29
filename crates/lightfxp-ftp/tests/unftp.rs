// SPDX-License-Identifier: GPL-3.0-or-later

//! The session against a real FTP server (libunftp) running inside the test
//! process, on a loopback port. No Docker needed, so these run everywhere.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    reason = "this whole file is test code; a failure should panic"
)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lightfxp_ftp::{
    DataMode, ExtendedPassive, FtpError, ListMethod, Observer, Security, Session, SessionOptions,
    TransferType, UploadResume,
};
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
            .active_passive_mode(libunftp::options::ActivePassiveMode::ActiveAndPassive)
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

// ---------------------------------------------------------------------------
// Data connection options
// ---------------------------------------------------------------------------

/// Upload, list and download with the given options, and return the dialogue.
async fn round_trip(options: SessionOptions) -> String {
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let (mut session, transcript) = session(address, options).await;

    let content = payload(150_000);
    session
        .store("active.bin", 0, &mut content.as_slice())
        .await
        .unwrap_or_else(|e| panic!("{e}\n{}", transcript.text()));
    let listing = session
        .list(None)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{}", transcript.text()));
    assert_eq!(names(&listing), ["active.bin"]);
    let mut received = Vec::new();
    session
        .retrieve("active.bin", 0, &mut received)
        .await
        .unwrap_or_else(|e| panic!("{e}\n{}", transcript.text()));
    assert_eq!(received, content);
    transcript.text()
}

/// The port announced by the last `PORT h1,h2,h3,h4,p1,p2` in a transcript.
fn announced_port(log: &str) -> u16 {
    let line = log
        .lines()
        .rev()
        .find(|line| line.starts_with("> PORT "))
        .expect("a PORT command was sent");
    let numbers: Vec<u16> = line
        .trim_start_matches("> PORT ")
        .split(',')
        .map(|n| n.parse().unwrap())
        .collect();
    numbers[4] * 256 + numbers[5]
}

#[tokio::test(flavor = "multi_thread")]
async fn active_mode() {
    let log = round_trip(SessionOptions {
        data_mode: DataMode::Active,
        ..SessionOptions::default()
    })
    .await;
    assert!(log.contains("> PORT 127,0,0,1,"), "{log}");
    assert!(!log.contains("> PASV") && !log.contains("> EPSV"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn active_mode_within_a_port_range() {
    let options = SessionOptions {
        data_mode: DataMode::Active,
        active_ports: Some(50_960..=50_979),
        ..SessionOptions::default()
    };
    let log = round_trip(options).await;
    assert!((50_960..=50_979).contains(&announced_port(&log)), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn active_mode_with_no_free_port_in_the_range() {
    // Occupy the only port of the range.
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port();

    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let options = SessionOptions {
        data_mode: DataMode::Active,
        active_ports: Some(port..=port),
        ..SessionOptions::default()
    };
    let (mut session, _) = session(address, options).await;
    let error = session.list(None).await.unwrap_err();
    assert!(
        matches!(&error, FtpError::Io(io) if io.kind() == std::io::ErrorKind::AddrInUse),
        "{error}"
    );
    // Nothing was sent, so the session is still usable.
    assert!(session.noop().await.is_ok());
}

#[tokio::test(flavor = "multi_thread")]
async fn passive_mode_is_the_default() {
    let log = round_trip(SessionOptions::default()).await;
    assert!(log.contains("> PASV") && !log.contains("> PORT"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn extended_passive_mode() {
    let options = SessionOptions {
        extended_passive: ExtendedPassive::Always,
        ..SessionOptions::default()
    };
    let log = round_trip(options).await;
    assert!(log.contains("> EPSV") && !log.contains("> PASV"), "{log}");
}

#[tokio::test(flavor = "multi_thread")]
async fn resumed_upload_both_ways() {
    for (how, expected_command) in [
        (UploadResume::Restart, "> STOR"),
        (UploadResume::Append, "> APPE"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let content = payload(120_000);
        // The server already has the first 50 000 bytes.
        std::fs::write(root.path().join("partial.bin"), &content[..50_000]).unwrap();
        let address = start_server(root.path().to_owned()).await;
        let options = SessionOptions {
            upload_resume: how,
            ..SessionOptions::default()
        };
        let (mut session, transcript) = session(address, options).await;

        let sent = session
            .store("partial.bin", 50_000, &mut &content[50_000..])
            .await
            .unwrap_or_else(|e| panic!("{how:?}: {e}\n{}", transcript.text()));
        assert_eq!(sent, 70_000, "{how:?}");
        assert_eq!(
            std::fs::read(root.path().join("partial.bin")).unwrap(),
            content,
            "{how:?}"
        );

        let log = transcript.text();
        assert!(log.contains(expected_command), "{how:?}\n{log}");
        assert_eq!(
            log.contains("> REST 50000"),
            how == UploadResume::Restart,
            "{how:?}\n{log}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ascii_file_type_is_requested() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("notes.txt"), b"plain text\n").unwrap();
    let address = start_server(root.path().to_owned()).await;
    let options = SessionOptions {
        file_type: TransferType::Ascii,
        ..SessionOptions::default()
    };
    let (mut session, transcript) = session(address, options).await;

    let mut received = Vec::new();
    session
        .retrieve("notes.txt", 0, &mut received)
        .await
        .unwrap();
    let log = transcript.text();
    assert!(
        log.contains("> TYPE A") && !log.contains("> TYPE I"),
        "{log}"
    );
    assert!(String::from_utf8_lossy(&received).contains("plain text"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_type_command_is_not_repeated() {
    // FlashFXP's "smart mode handling": TYPE is sent only when the type changes.
    let root = tempfile::tempdir().unwrap();
    let address = start_server(root.path().to_owned()).await;
    let options = SessionOptions {
        list_method: ListMethod::List,
        ..SessionOptions::default()
    };
    let (mut session, transcript) = session(address, options).await;

    session.store("a.bin", 0, &mut &b"a"[..]).await.unwrap();
    session.store("b.bin", 0, &mut &b"b"[..]).await.unwrap();
    session.list(None).await.unwrap();
    session.list(None).await.unwrap();
    session.store("c.bin", 0, &mut &b"c"[..]).await.unwrap();

    let log = transcript.text();
    let types: Vec<&str> = log
        .lines()
        .filter(|line| line.starts_with("> TYPE"))
        .collect();
    assert_eq!(types, ["> TYPE I", "> TYPE A", "> TYPE I"], "{log}");
}

/// A server on the IPv6 loopback address.
async fn start_server_v6(root: PathBuf) -> Option<SocketAddr> {
    // Some machines have no IPv6 at all: the test then has nothing to say.
    let listener = TcpListener::bind("[::1]:0").await.ok()?;
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let root = root.clone();
            let server = libunftp::ServerBuilder::new(Box::new(move || {
                unftp_sbe_fs::Filesystem::new(root.clone()).unwrap()
            }))
            .active_passive_mode(libunftp::options::ActivePassiveMode::ActiveAndPassive)
            .build()
            .unwrap();
            tokio::spawn(async move {
                let _ = server.service(stream).await;
            });
        }
    });
    Some(address)
}

#[tokio::test]
async fn over_ipv6_the_extended_commands_are_used() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("six.bin"), payload(70_000)).unwrap();
    let Some(address) = start_server_v6(root.path().to_owned()).await else {
        eprintln!("no IPv6 loopback on this machine: skipped");
        return;
    };

    for data_mode in [DataMode::Passive, DataMode::Active] {
        let transcript = Arc::new(Transcript::default());
        let options = SessionOptions {
            data_mode,
            ..SessionOptions::default()
        };
        let mut session = Session::connect(
            "::1",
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
        assert!(session.peer().is_ipv6());

        let listing = session.list(None).await;
        let log = transcript.text();
        if data_mode == DataMode::Active {
            // The test server has no EPRT. What matters here is that the
            // right command was sent, and that a refusal leaves the session
            // usable.
            assert!(
                matches!(&listing, Err(FtpError::Rejected { code: 500, .. })),
                "{listing:?}\n{log}"
            );
            assert!(log.contains("> EPRT |2|::1|"), "{log}");
            assert!(
                !log.contains("> PORT"),
                "PORT cannot carry an IPv6 address:\n{log}"
            );
            session.noop().await.unwrap();
            continue;
        }
        let listing = listing.unwrap_or_else(|error| panic!("{data_mode:?}: {error}\n{log}"));
        assert_eq!(names(&listing), ["six.bin"]);
        let mut received = Vec::new();
        session.retrieve("six.bin", 0, &mut received).await.unwrap();
        assert_eq!(received, payload(70_000));
        let log = transcript.text();
        assert!(log.contains("> EPSV") && !log.contains("> PASV"), "{log}");
    }
}
