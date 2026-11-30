// SPDX-License-Identifier: GPL-3.0-or-later

//! A server that has no port free for a data connection right now.
//!
//! glftpd with a small `pasv_ports` range answers `425 Can't open passive
//! connection: Address already in use` when many small files follow one
//! another: the port it tried is still winding down from the last transfer.
//! Asked again a moment later it finds another. The session asks again a
//! few times before taking the answer as final.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "this whole file is test code; a failure should panic"
)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lightfxp_ftp::{FtpError, ListMethod, Security, Session, SessionOptions, Silent};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// A server that refuses the first `busy` requests to listen with 425,
/// then serves one listing. Returns its port and how often it was asked.
async fn server(busy: usize) -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = asked.clone();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut control = BufReader::new(stream);
        let say = |text: String| async move { format!("{text}\r\n").into_bytes() };
        control
            .get_mut()
            .write_all(&say("220 ready".to_owned()).await)
            .await
            .unwrap();
        let mut data: Option<TcpListener> = None;
        loop {
            let mut line = String::new();
            if control.read_line(&mut line).await.unwrap_or(0) == 0 {
                return;
            }
            let verb = line.split_whitespace().next().unwrap_or("").to_owned();
            let answer = match verb.as_str() {
                "USER" => "230 in".to_owned(),
                "TYPE" => "200 ok".to_owned(),
                "PASV" => {
                    if counter.fetch_add(1, Ordering::SeqCst) < busy {
                        "425 Can't open passive connection: Address already in use".to_owned()
                    } else {
                        let listening = TcpListener::bind("127.0.0.1:0").await.unwrap();
                        let port = listening.local_addr().unwrap().port();
                        data = Some(listening);
                        format!(
                            "227 Entering Passive Mode (127,0,0,1,{},{})",
                            port >> 8,
                            port & 0xff
                        )
                    }
                }
                "LIST" => {
                    let listening = data.take().unwrap();
                    control
                        .get_mut()
                        .write_all(b"150 here it comes\r\n")
                        .await
                        .unwrap();
                    let (mut stream, _) = listening.accept().await.unwrap();
                    stream
                        .write_all(b"-rw-r--r-- 1 me me 5 Jan  1 2026 file.txt\r\n")
                        .await
                        .unwrap();
                    stream.shutdown().await.unwrap();
                    "226 done".to_owned()
                }
                _ => "500 what".to_owned(),
            };
            control
                .get_mut()
                .write_all(format!("{answer}\r\n").as_bytes())
                .await
                .unwrap();
        }
    });
    (port, asked)
}

async fn listing_from(port: u16) -> Result<Vec<String>, FtpError> {
    let options = SessionOptions {
        list_method: ListMethod::List,
        ..SessionOptions::default()
    };
    let mut session =
        Session::connect("127.0.0.1", port, Security::None, options, Arc::new(Silent))
            .await
            .unwrap();
    session.login("me", "secret", None).await.unwrap();
    session.list(None).await.map(|listing| {
        listing
            .entries
            .iter()
            .map(|entry| String::from_utf8_lossy(&entry.name).into_owned())
            .collect()
    })
}

#[tokio::test]
async fn a_server_with_no_port_free_is_asked_again() {
    let (port, asked) = server(2).await;
    assert_eq!(listing_from(port).await.unwrap(), ["file.txt"]);
    assert_eq!(
        asked.load(Ordering::SeqCst),
        3,
        "refused twice, then served"
    );
}

#[tokio::test]
async fn a_server_that_stays_busy_is_believed_in_the_end() {
    let (port, asked) = server(usize::MAX).await;
    let error = listing_from(port).await.err().unwrap();
    assert!(
        matches!(&error, FtpError::Rejected { code: 425, .. }),
        "{error}"
    );
    assert_eq!(asked.load(Ordering::SeqCst), 6, "once, and five times more");
}
