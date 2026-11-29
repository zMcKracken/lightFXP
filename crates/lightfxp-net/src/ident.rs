// SPDX-License-Identifier: GPL-3.0-or-later

//! The ident service (RFC 1413).
//!
//! Some FTP servers, on accepting a connection, connect back to port 113 of
//! the client and ask who owns the connection. A site may let users in only
//! if the answer is the name it expects, or simply wait a long time for an
//! answer that never comes. This is the small server that answers.
//!
//! Port 113 is below 1024: on Unix an ordinary user cannot listen on it,
//! and behind a router it has to be forwarded. Failing to listen is
//! reported and is not fatal: sites that do not ask never notice.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// What the service answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// FlashFXP "User ID".
    pub user: String,
    /// FlashFXP "System": the operating system named in the answer.
    pub system: String,
}

/// A running ident service. Stops when dropped.
#[derive(Debug)]
pub struct IdentServer {
    address: SocketAddr,
    identity: Arc<Mutex<Identity>>,
    task: JoinHandle<()>,
}

/// A query is two port numbers and nothing else: anything longer is not one.
const LONGEST_QUERY: usize = 64;
/// How long a client may take to send its query.
const PATIENCE: Duration = Duration::from_secs(10);

/// The answer to one query line.
#[must_use]
pub fn answer(query: &str, identity: &Identity) -> String {
    let port = |text: &str| text.trim().parse::<u16>().ok().filter(|port| *port != 0);
    let ports = query
        .split_once(',')
        .and_then(|(ours, theirs)| Some((port(ours)?, port(theirs)?)));
    let Some((ours, theirs)) = ports else {
        // The ports are echoed as far as they are numbers at all.
        let echoed: String = query
            .trim()
            .chars()
            .filter(|character| character.is_ascii_digit() || matches!(character, ',' | ' '))
            .take(LONGEST_QUERY)
            .collect();
        return format!("{} : ERROR : INVALID-PORT\r\n", echoed.trim());
    };
    // A colon or a line break in the answer would let it say something else
    // than a user name: such characters are left out.
    let clean = |text: &str| -> String {
        text.chars()
            .filter(|character| !character.is_control() && *character != ':')
            .collect()
    };
    let system = clean(&identity.system);
    let system = if system.is_empty() { "UNIX" } else { &system };
    format!(
        "{ours}, {theirs} : USERID : {system} : {}\r\n",
        clean(&identity.user)
    )
}

async fn serve(stream: TcpStream, identity: Arc<Mutex<Identity>>) {
    let (reading, mut writing) = stream.into_split();
    let mut line = String::new();
    let mut reader = BufReader::new(reading).take(LONGEST_QUERY as u64);
    let read = tokio::time::timeout(PATIENCE, reader.read_line(&mut line)).await;
    if !matches!(read, Ok(Ok(count)) if count > 0) {
        return;
    }
    let identity = identity
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let _ = writing.write_all(answer(&line, &identity).as_bytes()).await;
    let _ = writing.shutdown().await;
}

impl IdentServer {
    /// Starts answering on `address`, usually `0.0.0.0:113`.
    pub async fn start(address: SocketAddr, identity: Identity) -> std::io::Result<Self> {
        let listener = TcpListener::bind(address).await?;
        let address = listener.local_addr()?;
        let identity = Arc::new(Mutex::new(identity));
        let shared = identity.clone();
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, shared.clone()));
            }
        });
        Ok(Self {
            address,
            identity,
            task,
        })
    }

    /// Where the service listens.
    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Changes the answer, as when the site about to be connected to has an
    /// ident user of its own.
    pub fn set_user(&self, user: &str) {
        let mut identity = self
            .identity
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        user.clone_into(&mut identity.user);
    }
}

impl Drop for IdentServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Identity {
        Identity {
            user: "stjohns".to_owned(),
            system: "UNIX".to_owned(),
        }
    }

    #[test]
    fn answers_as_rfc_1413_shows() {
        // The RFC's own example: "6191, 23 : USERID : UNIX : stjohns".
        assert_eq!(
            answer("6191, 23\r\n", &identity()),
            "6191, 23 : USERID : UNIX : stjohns\r\n"
        );
        assert_eq!(
            answer("6191,23", &identity()),
            "6191, 23 : USERID : UNIX : stjohns\r\n"
        );
        assert_eq!(
            answer("  1 ,  65535 \n", &identity()),
            "1, 65535 : USERID : UNIX : stjohns\r\n"
        );
    }

    #[test]
    fn queries_that_are_not_two_ports_are_errors() {
        for bad in [
            "",
            "\r\n",
            "6191",
            "6191, ",
            "0, 23",
            "6191, 0",
            "70000, 23",
            "a, b",
            "6191; 23",
            "6191, 23, 4",
        ] {
            let reply = answer(bad, &identity());
            assert!(
                reply.ends_with(": ERROR : INVALID-PORT\r\n"),
                "{bad:?}: {reply:?}"
            );
            assert!(
                !reply.contains("stjohns"),
                "no name is given to a bad query"
            );
        }
        assert_eq!(
            answer("6191, x\r\n", &identity()),
            "6191, : ERROR : INVALID-PORT\r\n"
        );
    }

    #[test]
    fn the_answer_cannot_be_made_to_say_something_else() {
        let hostile = Identity {
            user: "me : OTHER\r\n0, 0 : USERID : UNIX : root".to_owned(),
            system: "WIN:32\n".to_owned(),
        };
        let reply = answer("1, 2", &hostile);
        assert_eq!(reply.matches(':').count(), 3, "{reply:?}");
        assert_eq!(reply.matches('\n').count(), 1, "{reply:?}");
        assert!(reply.starts_with("1, 2 : USERID : WIN32 : me  OTHER0, 0  USERID  UNIX  root"));
        // An empty system name falls back on the usual one.
        let nameless = Identity {
            user: "me".to_owned(),
            system: String::new(),
        };
        assert_eq!(answer("1, 2", &nameless), "1, 2 : USERID : UNIX : me\r\n");
    }

    async fn ask(address: SocketAddr, query: &[u8]) -> String {
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(query).await.unwrap();
        // Nothing more to say: the service need not wait for a line end.
        stream.shutdown().await.unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).await.unwrap();
        reply
    }

    #[tokio::test]
    async fn the_service_answers_and_can_change_its_answer() {
        let server = IdentServer::start("127.0.0.1:0".parse().unwrap(), identity())
            .await
            .unwrap();
        let address = server.address();
        assert_eq!(
            ask(address, b"40000, 21\r\n").await,
            "40000, 21 : USERID : UNIX : stjohns\r\n"
        );

        server.set_user("another");
        assert_eq!(
            ask(address, b"40001, 21\r\n").await,
            "40001, 21 : USERID : UNIX : another\r\n"
        );

        // Several at once, as when two sites are connected to together.
        let (first, second) = tokio::join!(ask(address, b"1, 2\r\n"), ask(address, b"3, 4\r\n"));
        assert!(first.starts_with("1, 2 :") && second.starts_with("3, 4 :"));

        // A query without its line end is still a query.
        assert_eq!(
            ask(address, b"5, 6").await,
            "5, 6 : USERID : UNIX : another\r\n"
        );
    }

    #[tokio::test]
    async fn a_flood_of_bytes_is_cut_short() {
        let server = IdentServer::start("127.0.0.1:0".parse().unwrap(), identity())
            .await
            .unwrap();
        let mut stream = TcpStream::connect(server.address()).await.unwrap();
        // No line end within the longest a query can be: the service stops reading.
        let _ = stream.write_all(&[b'9'; 4096]).await;
        let mut reply = String::new();
        let _ = stream.read_to_string(&mut reply).await;
        assert!(
            reply.is_empty() || reply.ends_with("INVALID-PORT\r\n"),
            "{reply:?}"
        );
        assert!(!reply.contains("stjohns"));
    }

    #[tokio::test]
    async fn the_service_stops_when_dropped() {
        let server = IdentServer::start("127.0.0.1:0".parse().unwrap(), identity())
            .await
            .unwrap();
        let address = server.address();
        drop(server);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(TcpStream::connect(address).await.is_err());
    }

    #[tokio::test]
    async fn a_port_that_cannot_be_listened_on_is_an_error() {
        let taken = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = taken.local_addr().unwrap();
        assert!(IdentServer::start(address, identity()).await.is_err());
    }
}
