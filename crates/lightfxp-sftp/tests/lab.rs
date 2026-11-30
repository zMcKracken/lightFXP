// SPDX-License-Identifier: GPL-3.0-or-later

//! SFTP against the OpenSSH servers of the Docker lab.
//!
//! Port 22: password or public key, modern algorithms only, everyone locked
//! into `/srv/sftp` with nothing but SFTP. Port 2222: the password is asked
//! "keyboard-interactive", the old CBC ciphers and SHA-1 MAC are on, and the
//! user `shell` has a shell.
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

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use lightfxp_net::{ProxyError, Tunnel, TunnelKind};
use lightfxp_proto::EntryKind;
use lightfxp_sftp::{Login, SftpError, SftpOptions, SftpSession, host_key_entry};

const SFTP: &str = "10.213.77.61";
const PROXY: &str = "10.213.77.71";
const ED25519: &str = "SHA256:SFRTL3Jq2+19s2qDUmMaInj8aGeERQYsraLCD/VTFbQ";

fn lab_file(name: &str) -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../lab")).join(name)
}

fn unique(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{serial}", std::process::id())
}

fn tunnel(kind: TunnelKind, port: u16, user: &str, password: &str) -> Tunnel {
    Tunnel {
        kind,
        host: PROXY.to_owned(),
        port,
        user: user.to_owned(),
        password: password.to_owned(),
    }
}

fn password() -> Login {
    Login::Password("tester".to_owned())
}

fn known() -> Vec<String> {
    vec![host_key_entry("ssh-ed25519", ED25519)]
}

fn quick() -> SftpOptions {
    SftpOptions {
        connect_timeout: Duration::from_secs(15),
        idle_timeout: Duration::from_secs(20),
        ..SftpOptions::default()
    }
}

async fn connect_with(port: u16, user: &str, login: &Login, options: SftpOptions) -> SftpSession {
    SftpSession::connect(SFTP, port, user, login, &known(), options)
        .await
        .unwrap_or_else(|error| panic!("{user}@{SFTP}:{port}: {error}"))
}

async fn connect() -> SftpSession {
    connect_with(22, "tester", &password(), quick()).await
}

/// Text-like bytes that differ from one position to the next, so that a
/// piece put in the wrong place is noticed.
fn content(length: usize, seed: u8) -> Vec<u8> {
    (0..length)
        .map(|index| {
            let mixed = index.wrapping_mul(2_654_435_761) >> 7;
            b'a' + (u8::try_from(mixed % 251).unwrap().wrapping_add(seed) % 26)
        })
        .collect()
}

/// Length and a checksum: what is compared and printed in place of the bytes.
fn digest(bytes: &[u8]) -> (usize, u64) {
    let sum = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    (bytes.len(), sum)
}

async fn upload(session: &SftpSession, path: &str, bytes: &[u8]) {
    let sent = session
        .store(path.as_bytes(), 0, &mut &bytes[..])
        .await
        .unwrap();
    assert_eq!(sent, bytes.len() as u64);
}

async fn download(session: &SftpSession, path: &str) -> Vec<u8> {
    let mut received = Vec::new();
    session
        .retrieve(path.as_bytes(), 0, &mut received)
        .await
        .unwrap();
    received
}

// ---- host keys -----------------------------------------------------------

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn an_unknown_host_key_stops_the_connection_and_says_which_key_it_is() {
    let error = SftpSession::connect(SFTP, 22, "tester", &password(), &[], quick())
        .await
        .err()
        .expect("nobody accepted this key yet");
    match error {
        SftpError::UnknownHostKey {
            algorithm,
            fingerprint,
        } => {
            assert_eq!(algorithm, "ssh-ed25519");
            assert_eq!(
                fingerprint, ED25519,
                "the fingerprint is the one `ssh-keygen -l` prints"
            );
            // What is stored after a "yes" lets the next connection through.
            let accepted = vec![host_key_entry(&algorithm, &fingerprint)];
            let session = SftpSession::connect(SFTP, 22, "tester", &password(), &accepted, quick())
                .await
                .unwrap();
            assert_eq!(session.host_key(), ("ssh-ed25519", ED25519));
            session.quit().await.unwrap();
        }
        other => panic!("expected an unknown host key, got {other}"),
    }
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_changed_host_key_blocks_the_connection_whatever_the_password() {
    // The key accepted in the past is not the one presented now.
    let stale = vec![host_key_entry(
        "ssh-ed25519",
        "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    )];
    for login in [password(), Login::Password("wrong".to_owned())] {
        let error = SftpSession::connect(SFTP, 22, "tester", &login, &stale, quick())
            .await
            .err()
            .expect("a changed key is never accepted silently");
        match error {
            SftpError::ChangedHostKey {
                algorithm,
                fingerprint,
            } => {
                assert_eq!(algorithm, "ssh-ed25519");
                assert_eq!(fingerprint, ED25519, "the new key is shown, to be compared");
            }
            other => panic!("expected a changed host key, got {other}"),
        }
    }
}

// ---- logging in ----------------------------------------------------------

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_wrong_password_is_refused_and_is_not_worth_another_try() {
    let error = SftpSession::connect(
        SFTP,
        22,
        "tester",
        &Login::Password("wrong".to_owned()),
        &known(),
        quick(),
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(error, SftpError::Authentication(_)), "{error}");
    assert!(!error.is_transient());
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_private_key_logs_in_with_or_without_a_passphrase() {
    let key = std::fs::read_to_string(lab_file("certs/ssh/client_ed25519"))
        .expect("lab/certs/ssh exists: run `cargo xtask lab certs`");
    let plain = Login::Key {
        key: key.clone(),
        passphrase: None,
        password: None,
    };
    let session = connect_with(22, "tester", &plain, quick()).await;
    assert_eq!(session.home(), b"/upload");
    session.quit().await.unwrap();

    // The same key, locked with a passphrase.
    let folder = tempfile::tempdir().unwrap();
    let locked = folder.path().join("locked");
    std::fs::write(&locked, &key).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let changed = Command::new("ssh-keygen")
        .args(["-q", "-p", "-N", "open sesame", "-P", "", "-f"])
        .arg(&locked)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(changed.success());
    let locked = std::fs::read_to_string(&locked).unwrap();
    assert_ne!(locked, key);

    let with_passphrase = Login::Key {
        key: locked.clone(),
        passphrase: Some("open sesame".to_owned()),
        password: None,
    };
    connect_with(22, "tester", &with_passphrase, quick())
        .await
        .quit()
        .await
        .unwrap();

    // Without the passphrase, or with a wrong one, the key cannot be used:
    // that is said as such, and the site is not even asked.
    for passphrase in [None, Some("wrong".to_owned())] {
        let error = SftpSession::connect(
            SFTP,
            22,
            "tester",
            &Login::Key {
                key: locked.clone(),
                passphrase,
                password: Some("tester".to_owned()),
            },
            &known(),
            quick(),
        )
        .await
        .err()
        .unwrap();
        assert!(matches!(error, SftpError::Key(_)), "{error}");
    }
}

/// A key the server has never seen.
fn stranger_key() -> String {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("stranger");
    let made = Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-C", "stranger", "-f"])
        .arg(&path)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::read_to_string(&path).unwrap()
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_refused_key_falls_back_on_the_password_when_there_is_one() {
    let stranger = stranger_key();
    let with_password = Login::Key {
        key: stranger.clone(),
        passphrase: None,
        password: Some("tester".to_owned()),
    };
    connect_with(22, "tester", &with_password, quick())
        .await
        .quit()
        .await
        .unwrap();

    for password in [None, Some("wrong".to_owned())] {
        let error = SftpSession::connect(
            SFTP,
            22,
            "tester",
            &Login::Key {
                key: stranger.clone(),
                passphrase: None,
                password,
            },
            &known(),
            quick(),
        )
        .await
        .err()
        .unwrap();
        assert!(matches!(error, SftpError::Authentication(_)), "{error}");
    }
}

/// An `ssh-agent` of our own, killed when the test ends.
struct OwnAgent {
    child: std::process::Child,
    socket: PathBuf,
    _folder: tempfile::TempDir,
}

impl OwnAgent {
    fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let socket = folder.path().join("agent.sock");
        let child = Command::new("ssh-agent")
            .arg("-D")
            .arg("-a")
            .arg(&socket)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        for _ in 0..100 {
            if socket.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(socket.exists(), "ssh-agent did not start");
        Self {
            child,
            socket,
            _folder: folder,
        }
    }

    fn add(&self, key: &str) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("key");
        std::fs::write(&path, key).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let added = Command::new("ssh-add")
            .arg("-q")
            .arg(&path)
            .env("SSH_AUTH_SOCK", &self.socket)
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(added.success());
    }
}

impl Drop for OwnAgent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_agent_logs_in_with_the_key_the_site_knows_among_the_ones_it_holds() {
    let agent = OwnAgent::start();
    let login = Login::Agent {
        socket: Some(agent.socket.clone()),
    };

    // An agent with no keys.
    let error = SftpSession::connect(SFTP, 22, "tester", &login, &known(), quick())
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::Key(_)), "{error}");

    // Only a key the site does not know.
    agent.add(&stranger_key());
    let error = SftpSession::connect(SFTP, 22, "tester", &login, &known(), quick())
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::Authentication(_)), "{error}");

    // The right key too: the wrong one is tried first and does no harm.
    agent.add(&std::fs::read_to_string(lab_file("certs/ssh/client_ed25519")).unwrap());
    let session = connect_with(22, "tester", &login, quick()).await;
    assert_eq!(session.home(), b"/upload");
    session.quit().await.unwrap();

    // No agent where one is said to be.
    let nowhere = Login::Agent {
        socket: Some(PathBuf::from("/nonexistent/agent.sock")),
    };
    let error = SftpSession::connect(SFTP, 22, "tester", &nowhere, &known(), quick())
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::Key(_)), "{error}");
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_site_that_asks_for_the_password_interactively_gets_it() {
    // This server has no plain password login at all.
    let session = connect_with(2222, "tester", &password(), quick()).await;
    assert_eq!(session.home(), b"/upload");
    session.quit().await.unwrap();

    let error = SftpSession::connect(
        SFTP,
        2222,
        "tester",
        &Login::Password("wrong".to_owned()),
        &known(),
        quick(),
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(error, SftpError::Authentication(_)), "{error}");
}

// ---- files ---------------------------------------------------------------

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn files_and_folders_are_made_listed_renamed_and_removed() {
    let session = connect().await;
    let folder = format!("/upload/{}", unique("basics"));
    assert_eq!(session.stat(folder.as_bytes()).await.unwrap(), None);
    session.mkdir(folder.as_bytes()).await.unwrap();
    assert!(
        session.mkdir(folder.as_bytes()).await.is_err(),
        "a folder that exists is not made twice"
    );
    assert_eq!(session.list(folder.as_bytes()).await.unwrap(), []);

    let bytes = content(70_000, 1);
    upload(&session, &format!("{folder}/one.bin"), &bytes).await;
    upload(&session, &format!("{folder}/empty.bin"), b"").await;
    session
        .mkdir(format!("{folder}/inner").as_bytes())
        .await
        .unwrap();
    // A name that is not UTF-8 goes and comes back byte for byte.
    let mut latin = format!("{folder}/caf").into_bytes();
    latin.extend_from_slice(b"\xe9.txt");
    session
        .store(&latin, 0, &mut &b"latin-1"[..])
        .await
        .unwrap();

    let mut listing = session.list(folder.as_bytes()).await.unwrap();
    listing.sort_by(|a, b| a.name.cmp(&b.name));
    let seen: Vec<(&[u8], EntryKind, Option<u64>)> = listing
        .iter()
        .map(|entry| (entry.name.as_slice(), entry.kind, entry.size))
        .collect();
    assert_eq!(
        seen,
        [
            (&b"caf\xe9.txt"[..], EntryKind::File, Some(7)),
            (&b"empty.bin"[..], EntryKind::File, Some(0)),
            (&b"inner"[..], EntryKind::Directory, None),
            (&b"one.bin"[..], EntryKind::File, Some(70_000)),
        ]
    );
    let one = &listing[3];
    assert!(one.modified.is_some_and(|time| time.utc));
    assert!(one.mode.is_some() && one.owner.is_some() && one.group.is_some());

    assert_eq!(
        digest(&download(&session, &format!("{folder}/one.bin")).await),
        digest(&bytes)
    );
    assert_eq!(
        download(&session, &format!("{folder}/empty.bin")).await,
        b""
    );
    let mut received = Vec::new();
    session.retrieve(&latin, 0, &mut received).await.unwrap();
    assert_eq!(received, b"latin-1");

    // One entry on its own.
    let stat = session
        .stat(format!("{folder}/one.bin").as_bytes())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stat.name.as_slice(), stat.size),
        (&b"one.bin"[..], Some(70_000))
    );
    let stat = session.stat(folder.as_bytes()).await.unwrap().unwrap();
    assert_eq!(stat.kind, EntryKind::Directory);

    // The date of a file.
    session
        .set_modified(format!("{folder}/one.bin").as_bytes(), 1_500_000_000)
        .await
        .unwrap();
    let stat = session
        .stat(format!("{folder}/one.bin").as_bytes())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        stat.modified
            .unwrap()
            .to_unix_seconds((2026, 1, 1), 0)
            .map(|(seconds, _)| seconds),
        Some(1_500_000_000)
    );

    // Paths.
    assert_eq!(
        session
            .real_path(format!("{folder}/inner/..").as_bytes())
            .await
            .unwrap(),
        folder.as_bytes()
    );
    assert_eq!(session.real_path(b".").await.unwrap(), b"/upload");

    // Renaming, and moving into another folder.
    session
        .rename(
            format!("{folder}/one.bin").as_bytes(),
            format!("{folder}/inner/moved.bin").as_bytes(),
        )
        .await
        .unwrap();
    assert_eq!(
        session
            .stat(format!("{folder}/one.bin").as_bytes())
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        digest(&download(&session, &format!("{folder}/inner/moved.bin")).await),
        digest(&bytes)
    );

    // What cannot be done is refused, and said.
    assert!(
        session.rmdir(folder.as_bytes()).await.is_err(),
        "a folder with things in it stays"
    );
    assert!(session.delete(b"/upload/no-such-file").await.is_err());
    assert!(session.list(b"/upload/no-such-folder").await.is_err());
    assert!(
        session.mkdir(b"/outside").await.is_err(),
        "the root of the lab's chroot is not writable"
    );
    let mut nothing = Vec::new();
    let error = session
        .retrieve(b"/upload/no-such-file", 0, &mut nothing)
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::Refused(_)), "{error}");
    assert!(error.to_string().contains("no-such-file"), "{error}");

    // Clearing up.
    session
        .delete(format!("{folder}/inner/moved.bin").as_bytes())
        .await
        .unwrap();
    session
        .delete(format!("{folder}/empty.bin").as_bytes())
        .await
        .unwrap();
    session.delete(&latin).await.unwrap();
    session
        .rmdir(format!("{folder}/inner").as_bytes())
        .await
        .unwrap();
    session.rmdir(folder.as_bytes()).await.unwrap();
    assert_eq!(session.stat(folder.as_bytes()).await.unwrap(), None);
    session.quit().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn transfers_resume_where_they_stopped_in_both_directions() {
    let session = connect().await;
    let path = format!("/upload/{}.bin", unique("resume"));
    let bytes = content(3_000_000, 7);
    let cut = 1_234_567;

    // The first part arrives, then the rest is added to it.
    upload(&session, &path, &bytes[..cut]).await;
    let sent = session
        .store(path.as_bytes(), cut as u64, &mut &bytes[cut..])
        .await
        .unwrap();
    assert_eq!(sent, (bytes.len() - cut) as u64);
    assert_eq!(digest(&download(&session, &path).await), digest(&bytes));

    // A download continued from the middle gets only what is missing.
    let mut rest = Vec::new();
    let received = session
        .retrieve(path.as_bytes(), cut as u64, &mut rest)
        .await
        .unwrap();
    assert_eq!(received, (bytes.len() - cut) as u64);
    assert_eq!(digest(&rest), digest(&bytes[cut..]));

    // From the very end there is nothing left, and that is not an error.
    let mut nothing = Vec::new();
    let received = session
        .retrieve(path.as_bytes(), bytes.len() as u64, &mut nothing)
        .await
        .unwrap();
    assert_eq!((received, nothing.len()), (0, 0));

    // Starting again from zero replaces a longer file, leaving no tail.
    let shorter = content(1000, 9);
    upload(&session, &path, &shorter).await;
    assert_eq!(digest(&download(&session, &path).await), digest(&shorter));

    session.delete(path.as_bytes()).await.unwrap();
    session.quit().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn two_transfers_share_one_session() {
    let session = connect().await;
    let first = format!("/upload/{}.bin", unique("together-a"));
    let second = format!("/upload/{}.bin", unique("together-b"));
    let one = content(900_000, 3);
    let other = content(1_100_000, 4);
    tokio::join!(
        upload(&session, &first, &one),
        upload(&session, &second, &other)
    );
    let (got_one, got_other) =
        tokio::join!(download(&session, &first), download(&session, &second));
    assert_eq!(digest(&got_one), digest(&one));
    assert_eq!(digest(&got_other), digest(&other));
    session.delete(first.as_bytes()).await.unwrap();
    session.delete(second.as_bytes()).await.unwrap();
    session.quit().await.unwrap();
}

// ---- encryption, compression ---------------------------------------------

async fn round_trip(session: &SftpSession, what: &str) {
    let path = format!("/upload/{}.bin", unique("algorithms"));
    let bytes = content(200_000, 5);
    upload(session, &path, &bytes).await;
    assert_eq!(
        digest(&download(session, &path).await),
        digest(&bytes),
        "{what}"
    );
    session.delete(path.as_bytes()).await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn every_cipher_that_can_be_chosen_carries_files() {
    // What OpenSSH offers out of the box.
    for cipher in [
        "chacha20-poly1305@openssh.com",
        "aes256-gcm@openssh.com",
        "aes128-gcm@openssh.com",
        "aes256-ctr",
        "aes192-ctr",
        "aes128-ctr",
    ] {
        let options = SftpOptions {
            ciphers: vec![cipher.to_owned()],
            ..quick()
        };
        let session = connect_with(22, "tester", &password(), options).await;
        round_trip(&session, cipher).await;
        session.quit().await.unwrap();
    }

    // The old ones: refused by a server that has them off, which shows that
    // only what was chosen is offered; accepted by the one that has them on.
    for cipher in ["aes256-cbc", "aes192-cbc", "aes128-cbc"] {
        let options = SftpOptions {
            ciphers: vec![cipher.to_owned()],
            // The only kind of MAC the second server takes.
            macs: vec!["hmac-sha2-256".to_owned(), "hmac-sha1".to_owned()],
            ..quick()
        };
        let error =
            SftpSession::connect(SFTP, 22, "tester", &password(), &known(), options.clone())
                .await
                .err()
                .unwrap_or_else(|| panic!("{cipher} is off on this server"));
        assert!(matches!(error, SftpError::Ssh(_)), "{cipher}: {error}");

        let session = connect_with(2222, "tester", &password(), options).await;
        round_trip(&session, cipher).await;
        session.quit().await.unwrap();
    }
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn every_mac_that_can_be_chosen_carries_files() {
    // A MAC is used only with a cipher that has none of its own. The
    // second server accepts nothing but the SHA-1 ones.
    let cases = [
        (22, "hmac-sha2-512-etm@openssh.com"),
        (22, "hmac-sha2-256-etm@openssh.com"),
        (22, "hmac-sha2-512"),
        (22, "hmac-sha2-256"),
        (22, "hmac-sha1-etm@openssh.com"),
        (22, "hmac-sha1"),
        (2222, "hmac-sha1-etm@openssh.com"),
        (2222, "hmac-sha1"),
    ];
    for (port, mac) in cases {
        let options = SftpOptions {
            ciphers: vec!["aes256-ctr".to_owned()],
            macs: vec![mac.to_owned()],
            ..quick()
        };
        let session = connect_with(port, "tester", &password(), options).await;
        round_trip(&session, mac).await;
        session.quit().await.unwrap();
    }

    // What that server does not accept is refused: the choice is what is
    // offered, nothing else.
    for mac in ["hmac-sha2-512-etm@openssh.com", "hmac-sha2-256"] {
        let options = SftpOptions {
            ciphers: vec!["aes256-ctr".to_owned()],
            macs: vec![mac.to_owned()],
            ..quick()
        };
        let error = SftpSession::connect(SFTP, 2222, "tester", &password(), &known(), options)
            .await
            .err()
            .unwrap_or_else(|| panic!("{mac} is off on this server"));
        assert!(matches!(error, SftpError::Ssh(_)), "{mac}: {error}");
    }

    // A cipher that authenticates by itself needs no MAC in common.
    let options = SftpOptions {
        ciphers: vec!["chacha20-poly1305@openssh.com".to_owned()],
        macs: vec!["hmac-sha2-256".to_owned()],
        ..quick()
    };
    let session = connect_with(2222, "tester", &password(), options).await;
    round_trip(&session, "no MAC needed").await;
    session.quit().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn compression_on_or_off_gives_the_same_files() {
    for compression in [false, true] {
        let options = SftpOptions {
            compression,
            ..quick()
        };
        let session = connect_with(22, "tester", &password(), options).await;
        let path = format!("/upload/{}.bin", unique("zlib"));
        // Both what compresses well and what does not.
        let mut bytes = vec![b'x'; 600_000];
        bytes.extend(content(600_000, 2));
        upload(&session, &path, &bytes).await;
        assert_eq!(
            digest(&download(&session, &path).await),
            digest(&bytes),
            "compression {compression}"
        );
        session.delete(path.as_bytes()).await.unwrap();
        session.quit().await.unwrap();
    }
}

// ---- the network ---------------------------------------------------------

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_connection_goes_through_every_kind_of_proxy() {
    let tunnels = [
        ("SOCKS 4", tunnel(TunnelKind::Socks4, 1080, "", "")),
        ("SOCKS 4a", tunnel(TunnelKind::Socks4a, 1080, "", "")),
        ("SOCKS 5", tunnel(TunnelKind::Socks5, 1080, "", "")),
        (
            "SOCKS 5 with a password",
            tunnel(TunnelKind::Socks5, 1081, "tester", "tester"),
        ),
        ("HTTP", tunnel(TunnelKind::Http, 8888, "", "")),
        (
            "HTTP with a password",
            tunnel(TunnelKind::Http, 8889, "tester", "tester"),
        ),
    ];
    for (name, tunnel) in tunnels {
        let options = SftpOptions {
            proxy: Some(tunnel),
            ..quick()
        };
        let session = SftpSession::connect(SFTP, 22, "tester", &password(), &known(), options)
            .await
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        round_trip(&session, name).await;
        session.quit().await.unwrap();
    }

    // The host key is checked through a proxy as without one.
    let options = SftpOptions {
        proxy: Some(tunnel(TunnelKind::Socks5, 1080, "", "")),
        ..quick()
    };
    let error = SftpSession::connect(SFTP, 22, "tester", &password(), &[], options)
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::UnknownHostKey { .. }), "{error}");

    // A proxy that wants a password and does not get the right one.
    let options = SftpOptions {
        proxy: Some(tunnel(TunnelKind::Socks5, 1081, "tester", "wrong")),
        ..quick()
    };
    let error = SftpSession::connect(SFTP, 22, "tester", &password(), &known(), options)
        .await
        .err()
        .unwrap();
    assert!(
        matches!(error, SftpError::Proxy(ProxyError::Authentication)),
        "{error}"
    );
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn the_local_address_and_the_buffer_sizes_are_the_ones_asked_for() {
    // The address this computer has on the lab's network.
    let own = {
        let probe = tokio::net::TcpStream::connect((SFTP, 22)).await.unwrap();
        probe.local_addr().unwrap().ip()
    };
    let options = SftpOptions {
        bind_address: Some(own),
        send_buffer: Some(64 * 1024),
        receive_buffer: Some(64 * 1024),
        ..quick()
    };
    let session = connect_with(22, "tester", &password(), options).await;
    round_trip(&session, "bound").await;
    session.quit().await.unwrap();

    // From an address that cannot reach the site, nothing is reached.
    let options = SftpOptions {
        bind_address: Some("127.0.0.1".parse().unwrap()),
        connect_timeout: Duration::from_secs(3),
        ..quick()
    };
    let error = SftpSession::connect(SFTP, 22, "tester", &password(), &known(), options)
        .await
        .err()
        .expect("the loopback address does not lead to the lab");
    assert!(
        matches!(error, SftpError::Io(_) | SftpError::Timeout { .. }),
        "{error}"
    );
    assert!(error.is_transient());
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn nothing_listening_and_no_such_host_are_plain_network_errors() {
    let error = SftpSession::connect(SFTP, 2223, "tester", &password(), &known(), quick())
        .await
        .err()
        .unwrap();
    assert!(matches!(error, SftpError::Io(_)), "{error}");

    let error = SftpSession::connect(
        "no-such-host.invalid",
        22,
        "tester",
        &password(),
        &known(),
        quick(),
    )
    .await
    .err()
    .unwrap();
    assert!(matches!(error, SftpError::Io(_)), "{error}");
}

// ---- beyond SFTP ---------------------------------------------------------

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_shell_command_gives_its_output_and_its_exit_status() {
    let shell = Login::Password("shell".to_owned());
    let session = connect_with(2222, "shell", &shell, quick()).await;
    assert_eq!(session.home(), b"/home/shell");

    let (output, status) = session.execute("echo hello; echo oops >&2").await.unwrap();
    assert!(
        output.contains("hello") && output.contains("oops"),
        "{output}"
    );
    assert_eq!(status, Some(0));

    let (output, status) = session.execute("exit 3").await.unwrap();
    assert_eq!((output.as_str(), status), ("", Some(3)));

    // The session goes on being an SFTP session.
    assert!(session.list(b"/home/shell").await.is_ok());
    session.quit().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_command_on_a_site_that_allows_only_sftp_ends_at_once_and_harms_nothing() {
    // This user is given the SFTP server whatever is asked for.
    let session = connect().await;
    let started = std::time::Instant::now();
    let outcome = session.execute("echo never-printed").await;
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "no waiting for a command that will never speak: {:?}",
        started.elapsed()
    );
    match outcome {
        Ok((output, _)) => assert!(!output.contains("never-printed"), "{output}"),
        Err(error) => assert!(!error.breaks_connection(), "{error}"),
    }
    assert!(
        session.list(b"/upload").await.is_ok(),
        "still an SFTP session"
    );
    session.quit().await.unwrap();
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_custom_sftp_server_is_started_in_place_of_the_subsystem() {
    let shell = Login::Password("shell".to_owned());
    let options = SftpOptions {
        server: "/usr/lib/openssh/sftp-server".to_owned(),
        ..quick()
    };
    let session = connect_with(2222, "shell", &shell, options).await;
    assert_eq!(session.home(), b"/home/shell");
    let path = format!("/home/shell/{}.bin", unique("custom"));
    let bytes = content(50_000, 6);
    upload(&session, &path, &bytes).await;
    assert_eq!(digest(&download(&session, &path).await), digest(&bytes));
    session.delete(path.as_bytes()).await.unwrap();
    session.quit().await.unwrap();

    // A program that is not there: no session, and the reason.
    let options = SftpOptions {
        server: "/no/such/sftp-server".to_owned(),
        ..quick()
    };
    let error = SftpSession::connect(SFTP, 2222, "shell", &shell, &known(), options)
        .await
        .err()
        .expect("nothing speaks SFTP at the other end");
    assert!(
        matches!(error, SftpError::Ssh(_) | SftpError::Timeout { .. }),
        "{error}"
    );
}

#[tokio::test]
#[ignore = "needs the Docker lab: cargo xtask lab test"]
async fn a_large_file_goes_both_ways_intact() {
    let session = connect().await;
    let path = format!("/upload/{}.bin", unique("large"));
    let bytes = content(40_000_000, 8);
    let started = std::time::Instant::now();
    upload(&session, &path, &bytes).await;
    let up = started.elapsed();
    let started = std::time::Instant::now();
    let received = download(&session, &path).await;
    let down = started.elapsed();
    println!("40 MB: up in {up:.1?}, down in {down:.1?}");
    assert_eq!(digest(&received), digest(&bytes));
    session.delete(path.as_bytes()).await.unwrap();
    session.quit().await.unwrap();
}
