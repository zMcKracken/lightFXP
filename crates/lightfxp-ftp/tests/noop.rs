// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Send NOOP command during transfer": servers differ in what
//! they do with a command that arrives while a file moves. Some answer at
//! once, some when the transfer is over, some never, some with a refusal.
//! Whatever they do, the transfer must end as it ended and the control
//! connection must stay in step.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lightfxp_ftp::{Command, Security, Session, SessionOptions, Silent};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::net::tcp::OwnedWriteHalf;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

/// What a server does with a `NOOP` that arrives during a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Manner {
    /// Answers `200` there and then.
    AtOnce,
    /// Answers `200` after the transfer's own verdict.
    Afterwards,
    /// Never answers.
    Never,
    /// Answers `500` there and then.
    Refuses,
}

const PIECES: usize = 12;
const PIECE: usize = 1000;

struct Serving {
    lines: UnboundedReceiver<String>,
    control: OwnedWriteHalf,
    manner: Manner,
    noops: Arc<AtomicUsize>,
    /// `NOOP`s of the transfer in progress still to be answered.
    kept: usize,
}

impl Serving {
    async fn say(&mut self, text: &str) {
        self.control
            .write_all(format!("{text}\r\n").as_bytes())
            .await
            .unwrap();
    }

    /// Deals with one line that came while a transfer runs.
    async fn during_transfer(&mut self, line: &str) {
        assert!(line.starts_with("NOOP"), "during a transfer: {line:?}");
        self.noops.fetch_add(1, Ordering::SeqCst);
        match self.manner {
            Manner::AtOnce => self.say("200 NOOP ok").await,
            Manner::Refuses => self.say("500 Not while a file moves").await,
            Manner::Afterwards => self.kept += 1,
            Manner::Never => {}
        }
    }

    /// Lets `time` pass, dealing with what arrives meanwhile.
    async fn pass(&mut self, time: Duration) {
        let until = tokio::time::Instant::now() + time;
        loop {
            tokio::select! {
                () = tokio::time::sleep_until(until) => return,
                line = self.lines.recv() => match line {
                    Some(line) => self.during_transfer(&line).await,
                    None => return,
                },
            }
        }
    }

    /// The verdict of the transfer, then the answers that were kept.
    async fn verdict(&mut self, text: &str) {
        self.say(text).await;
        for _ in 0..std::mem::take(&mut self.kept) {
            self.say("200 NOOP ok").await;
        }
    }
}

/// A server for one session. Returns its port and how many `NOOP`s it saw.
async fn server(manner: Manner, verdict: &'static str) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let noops = Arc::new(AtomicUsize::new(0));
    let counter = noops.clone();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (reading, control) = stream.into_split();
        let (sender, lines) = unbounded_channel();
        tokio::spawn(async move {
            let mut reading = BufReader::new(reading);
            loop {
                let mut line = String::new();
                if reading.read_line(&mut line).await.unwrap_or(0) == 0
                    || sender.send(line).is_err()
                {
                    return;
                }
            }
        });
        let mut serving = Serving {
            lines,
            control,
            manner,
            noops: counter,
            kept: 0,
        };
        serving.say("220 ready").await;
        let mut data: Option<TcpListener> = None;
        while let Some(line) = serving.lines.recv().await {
            let verb = line.split_whitespace().next().unwrap_or("").to_owned();
            match verb.as_str() {
                "USER" => serving.say("230 in").await,
                "TYPE" | "NOOP" => serving.say("200 ok").await,
                "PWD" => serving.say("257 \"/in/step\" is where you are").await,
                "PASV" => {
                    let listening = TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let port = listening.local_addr().unwrap().port();
                    data = Some(listening);
                    serving
                        .say(&format!(
                            "227 Entering Passive Mode (127,0,0,1,{},{})",
                            port >> 8,
                            port & 0xff
                        ))
                        .await;
                }
                "RETR" => {
                    serving.say("150 here it comes").await;
                    // Without a data connection asked for, the file goes to
                    // another server: all there is here is the wait.
                    if let Some(listening) = data.take() {
                        let (mut stream, _) = listening.accept().await.unwrap();
                        for piece in 0..PIECES {
                            let byte = u8::try_from(piece).unwrap();
                            stream.write_all(&[byte; PIECE]).await.unwrap();
                            serving.pass(Duration::from_millis(40)).await;
                        }
                        stream.shutdown().await.unwrap();
                    } else {
                        serving.pass(Duration::from_millis(450)).await;
                    }
                    serving.verdict(verdict).await;
                }
                "STOR" => {
                    serving.say("150 send it").await;
                    let (mut stream, _) = data.take().unwrap().accept().await.unwrap();
                    let mut received = Vec::new();
                    stream.read_to_end(&mut received).await.unwrap();
                    assert_eq!(received.len(), PIECES * PIECE);
                    // Checking what arrived takes a while.
                    serving.pass(Duration::from_millis(450)).await;
                    serving.verdict(verdict).await;
                }
                other => panic!("unexpected {other:?}"),
            }
        }
    });
    (port, noops)
}

async fn session(port: u16, every: Option<Duration>) -> Session {
    let options = SessionOptions {
        noop_during_transfer: every,
        ..SessionOptions::default()
    };
    let mut session =
        Session::connect("127.0.0.1", port, Security::None, options, Arc::new(Silent))
            .await
            .unwrap();
    session.login("me", "secret", None).await.unwrap();
    session
}

const OFTEN: Option<Duration> = Some(Duration::from_millis(100));

#[tokio::test]
async fn nothing_is_sent_during_a_transfer_unless_asked() {
    let (port, noops) = server(Manner::AtOnce, "226 done").await;
    let mut session = session(port, None).await;
    let mut file = Vec::new();
    assert_eq!(
        session.retrieve("file", 0, &mut file).await.unwrap(),
        (PIECES * PIECE) as u64
    );
    assert_eq!(noops.load(Ordering::SeqCst), 0);
    assert_eq!(session.pwd().await.unwrap(), b"/in/step");
}

#[tokio::test]
async fn a_download_ends_as_it_ended_whatever_the_server_does_with_the_noops() {
    for manner in [
        Manner::AtOnce,
        Manner::Afterwards,
        Manner::Refuses,
        Manner::Never,
    ] {
        let (port, noops) = server(manner, "226 done").await;
        let mut session = session(port, OFTEN).await;
        let mut file = Vec::new();
        let received = session.retrieve("file", 0, &mut file).await;
        assert_eq!(received.unwrap(), (PIECES * PIECE) as u64, "{manner:?}");
        assert_eq!(file.len(), PIECES * PIECE);
        assert!(file.ends_with(&[11; PIECE]), "{manner:?}");
        let sent = noops.load(Ordering::SeqCst);
        assert!((2..=6).contains(&sent), "{manner:?}: {sent} NOOPs");
        // The next command hears its own answer, not one left over.
        assert!(!session.is_out_of_step(), "{manner:?}");
        assert_eq!(session.pwd().await.unwrap(), b"/in/step", "{manner:?}");
        // And nothing more goes out once the transfer is over.
        tokio::time::sleep(Duration::from_millis(250)).await;
        assert_eq!(noops.load(Ordering::SeqCst), sent, "{manner:?}");
    }
}

#[tokio::test]
async fn a_transfer_the_server_fails_is_a_failure_and_not_a_noop_answered() {
    for manner in [Manner::AtOnce, Manner::Afterwards, Manner::Refuses] {
        let (port, noops) = server(manner, "451 Local error: disk on fire").await;
        let mut session = session(port, OFTEN).await;
        let mut file = Vec::new();
        let failed = session.retrieve("file", 0, &mut file).await.unwrap_err();
        assert!(
            failed.to_string().contains("disk on fire"),
            "{manner:?}: {failed}"
        );
        assert!(noops.load(Ordering::SeqCst) >= 2, "{manner:?}");
        assert_eq!(session.pwd().await.unwrap(), b"/in/step", "{manner:?}");
    }
}

#[tokio::test]
async fn the_wait_for_the_verdict_of_an_upload_is_not_silent_either() {
    for manner in [Manner::AtOnce, Manner::Afterwards, Manner::Refuses] {
        let (port, noops) = server(manner, "226 checked and kept").await;
        let mut session = session(port, OFTEN).await;
        let file = vec![7u8; PIECES * PIECE];
        let sent = session.store("file", 0, &mut file.as_slice()).await;
        assert_eq!(sent.unwrap(), (PIECES * PIECE) as u64, "{manner:?}");
        // The file was gone in an instant: the NOOPs went out during the
        // wait for the server's verdict.
        let seen = noops.load(Ordering::SeqCst);
        assert!((2..=6).contains(&seen), "{manner:?}: {seen} NOOPs");
        assert_eq!(session.pwd().await.unwrap(), b"/in/step", "{manner:?}");
    }
}

#[tokio::test]
async fn one_side_of_a_site_to_site_transfer_waits_the_same_way() {
    for manner in [Manner::AtOnce, Manner::Afterwards, Manner::Refuses] {
        let (port, noops) = server(manner, "226 done").await;
        let mut session = session(port, OFTEN).await;
        let command = Command::with_argument("RETR", "file").unwrap();
        session.send_transfer_command(&command).await.unwrap();
        let started = session.next_reply(Duration::from_secs(5)).await.unwrap();
        assert!(started.is_positive_preliminary());
        let verdict = session
            .transfer_verdict(Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(verdict.code().get(), 226, "{manner:?}");
        assert!(noops.load(Ordering::SeqCst) >= 2, "{manner:?}");
        assert_eq!(session.pwd().await.unwrap(), b"/in/step", "{manner:?}");
    }
    // A verdict that does not come in time is still a timeout.
    let (port, _) = server(Manner::AtOnce, "226 done").await;
    let mut session = session(port, OFTEN).await;
    let command = Command::with_argument("RETR", "file").unwrap();
    session.send_transfer_command(&command).await.unwrap();
    session.next_reply(Duration::from_secs(5)).await.unwrap();
    let late = session.transfer_verdict(Duration::from_millis(150)).await;
    assert!(late.is_err(), "{late:?}");
}
