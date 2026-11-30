// SPDX-License-Identifier: GPL-3.0-or-later

//! The control connection: commands out, replies in.

use std::sync::Arc;
use std::time::Duration;

use lightfxp_net::{BoxStream, Lender, Stream};
use lightfxp_proto::{LineBuffer, Reply, ReplyParser};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::command::Command;
use crate::error::FtpError;

/// Receives everything said on a control connection.
///
/// This is what feeds the status window and the session log. Commands arrive
/// with secrets already masked.
pub trait Observer: Send + Sync {
    /// A command was sent.
    fn command(&self, _text: &str) {}
    /// A reply was received.
    fn reply(&self, _reply: &Reply) {}
    /// The session has something to tell the user that is not protocol traffic.
    fn note(&self, _text: &str) {}
}

/// An observer that ignores everything.
#[derive(Debug, Clone, Copy, Default)]
pub struct Silent;

impl Observer for Silent {}

/// A control connection.
pub struct ControlChannel {
    stream: BoxStream,
    lines: LineBuffer,
    parser: ReplyParser,
    observer: Arc<dyn Observer>,
    reply_timeout: Duration,
    /// Commands sent whose final reply has not been read. More than none
    /// after whoever was waiting gave up (a task that was cancelled, a
    /// timeout) means replies are still on their way, and the next command
    /// would be answered by them.
    awaited: u32,
}

impl ControlChannel {
    /// Wraps a connected stream. No bytes are read until [`Self::read_reply`].
    #[must_use]
    pub fn new(
        stream: impl Stream + 'static,
        observer: Arc<dyn Observer>,
        reply_timeout: Duration,
    ) -> Self {
        Self {
            stream: Box::new(stream),
            lines: LineBuffer::default(),
            parser: ReplyParser::new(),
            observer,
            reply_timeout,
            awaited: 0,
        }
    }

    /// How many commands were sent whose final reply has not been read.
    #[must_use]
    pub const fn awaited(&self) -> u32 {
        self.awaited
    }

    /// Stops expecting the replies that never came: the server is one of
    /// those that answer less than they should.
    pub const fn forget_awaited(&mut self) {
        self.awaited = 0;
    }

    /// The observer this connection reports to.
    #[must_use]
    pub fn observer(&self) -> &Arc<dyn Observer> {
        &self.observer
    }

    /// How long a reply may take before the session gives up.
    #[must_use]
    pub fn reply_timeout(&self) -> Duration {
        self.reply_timeout
    }

    /// Sends a command without waiting for the reply.
    pub async fn send(&mut self, command: &Command) -> Result<(), FtpError> {
        self.observer.command(&command.display());
        self.stream.write_all(&command.to_wire()).await?;
        // Counted before the flush: once written, an answer will come,
        // whether or not anyone is still here to read it.
        self.awaited += 1;
        self.stream.flush().await?;
        Ok(())
    }

    /// Reads the next reply, waiting at most the configured timeout.
    pub async fn read_reply(&mut self) -> Result<Reply, FtpError> {
        self.read_reply_within(self.reply_timeout).await
    }

    /// Reads the next reply with a specific timeout, for replies that
    /// legitimately take long (the end of a transfer, a server-side timeout).
    pub async fn read_reply_within(&mut self, limit: Duration) -> Result<Reply, FtpError> {
        let mut buffer = [0u8; 4096];
        loop {
            while let Some(line) = self.lines.next_line()? {
                if let Some(reply) = self.parser.push_line(&line)? {
                    self.observer.reply(&reply);
                    // A preliminary reply (1xx) announces another one.
                    if !reply.is_positive_preliminary() {
                        self.awaited = self.awaited.saturating_sub(1);
                    }
                    return Ok(reply);
                }
            }
            let read = tokio::time::timeout(limit, self.stream.read(&mut buffer))
                .await
                .map_err(|_| FtpError::Timeout {
                    doing: "waiting for a reply",
                    after: limit,
                })??;
            if read == 0 {
                return Err(FtpError::Closed);
            }
            self.lines.extend(buffer.get(..read).unwrap_or(&[]));
        }
    }

    /// Sends a command and reads its reply.
    pub async fn execute(&mut self, command: &Command) -> Result<Reply, FtpError> {
        self.send(command).await?;
        self.read_reply().await
    }

    /// `CCC`: says goodbye on the encryption the connection runs under
    /// and waits for the server's, at most `limit` for each; then goes on
    /// over `below`, the stream the encryption itself ran over.
    ///
    /// A server that stops encrypting without saying so is taken at its
    /// word once `limit` has passed. A connection that ends instead is
    /// an error, and so is anything that arrives encrypted after the
    /// reply that agreed to stop.
    pub async fn leave_encryption(
        &mut self,
        below: Lender,
        limit: Duration,
    ) -> Result<(), FtpError> {
        if self.lines.has_partial_line() || self.parser.in_progress() {
            return Err(FtpError::InvalidReply(
                "data arrived while the encryption of the command channel was ending".to_owned(),
            ));
        }
        let stalled = |_| FtpError::Timeout {
            doing: "ending the encryption of the command channel",
            after: limit,
        };
        tokio::time::timeout(limit, self.stream.shutdown())
            .await
            .map_err(stalled)??;
        let mut scratch = [0u8; 64];
        match tokio::time::timeout(limit, self.stream.read(&mut scratch)).await {
            // The server's goodbye, or its silence.
            Ok(Ok(0)) | Err(_) => {}
            Ok(Ok(_)) => {
                return Err(FtpError::InvalidReply(
                    "the server went on encrypting after agreeing to stop".to_owned(),
                ));
            }
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::UnexpectedEof => {
                return Err(FtpError::Closed);
            }
            Ok(Err(error)) => return Err(FtpError::Io(error)),
        }
        // Only now: the goodbyes went over the stream while it was lent.
        self.stream = below.take_back().ok_or(FtpError::Closed)?;
        Ok(())
    }

    /// Gives the stream back, to wrap it in TLS.
    ///
    /// Fails if unread bytes are buffered: whatever arrived after the reply
    /// that agreed to start TLS was sent in the clear, and treating it as part
    /// of the encrypted session would let an attacker on the path inject
    /// replies.
    pub fn into_stream(self) -> Result<(BoxStream, Arc<dyn Observer>, Duration), FtpError> {
        if self.lines.has_partial_line() || self.parser.in_progress() {
            return Err(FtpError::DataBeforeTls);
        }
        Ok((self.stream, self.observer, self.reply_timeout))
    }
}

impl std::fmt::Debug for ControlChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlChannel")
            .field("reply_timeout", &self.reply_timeout)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

    use super::*;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<String>>);

    impl Observer for Recorder {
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

    fn channel(timeout_ms: u64) -> (ControlChannel, tokio::io::DuplexStream, Arc<Recorder>) {
        let (client, server) = duplex(4096);
        let recorder = Arc::new(Recorder::default());
        let control =
            ControlChannel::new(client, recorder.clone(), Duration::from_millis(timeout_ms));
        (control, server, recorder)
    }

    #[tokio::test]
    async fn the_replies_still_owed_are_counted() {
        let (mut control, mut server, _) = channel(200);
        // A greeting nobody asked for is owed by no command.
        server.write_all(b"220 Ready\r\n").await.unwrap();
        control.read_reply().await.unwrap();
        assert_eq!(control.awaited(), 0);

        // A command sent and never heard answered leaves one owed.
        control.send(&Command::new("PASV")).await.unwrap();
        assert_eq!(control.awaited(), 1);
        // A transfer: its first reply announces another one.
        control.send(&Command::new("MLSD")).await.unwrap();
        assert_eq!(control.awaited(), 2);
        server
            .write_all(b"227 Entering Passive Mode (127,0,0,1,4,0)\r\n150 Here it comes\r\n")
            .await
            .unwrap();
        assert_eq!(control.read_reply().await.unwrap().code(), 227);
        assert_eq!(control.awaited(), 1);
        assert_eq!(control.read_reply().await.unwrap().code(), 150);
        assert_eq!(control.awaited(), 1, "the listing is not over");
        server.write_all(b"226 Done\r\n").await.unwrap();
        assert_eq!(control.read_reply().await.unwrap().code(), 226);
        assert_eq!(control.awaited(), 0);

        // A refusal answers its command as much as an acceptance does.
        server.write_all(b"550 No such file\r\n").await.unwrap();
        control.execute(&Command::new("NOOP")).await.unwrap();
        assert_eq!(control.awaited(), 0);

        // A reply that never comes stays owed, until it is given up on.
        control.send(&Command::new("NOOP")).await.unwrap();
        assert!(matches!(
            control.read_reply().await,
            Err(FtpError::Timeout { .. })
        ));
        assert_eq!(control.awaited(), 1);
        control.forget_awaited();
        assert_eq!(control.awaited(), 0);
        let mut sent = vec![0u8; 64];
        let read = server.read(&mut sent).await.unwrap();
        assert!(read > 0);
    }

    #[tokio::test]
    async fn command_and_reply() {
        let (mut control, mut server, recorder) = channel(1000);
        server.write_all(b"200 Type set to I.\r\n").await.unwrap();
        let reply = control
            .execute(&Command::with_argument("TYPE", "I").unwrap())
            .await
            .unwrap();
        assert_eq!(reply.code(), 200);

        let mut sent = [0u8; 8];
        server.read_exact(&mut sent).await.unwrap();
        assert_eq!(&sent, b"TYPE I\r\n");
        assert_eq!(
            *recorder.0.lock().unwrap(),
            ["> TYPE I", "< 200 Type set to I."]
        );
    }

    #[tokio::test]
    async fn replies_split_across_reads_and_pipelined_replies() {
        let (mut control, mut server, _) = channel(1000);
        server.write_all(b"211-Feat").await.unwrap();
        let reader = tokio::spawn(async move {
            let first = control.read_reply().await.unwrap();
            let second = control.read_reply().await.unwrap();
            (first, second)
        });
        server
            .write_all(b"ures\r\n MDTM\r\n211 End\r\n200 OK\r\n")
            .await
            .unwrap();
        let (first, second) = reader.await.unwrap();
        assert_eq!((first.code().get(), first.lines().len()), (211, 3));
        assert_eq!(second.code(), 200);
    }

    #[tokio::test]
    async fn passwords_do_not_reach_the_observer() {
        let (mut control, _server, recorder) = channel(1000);
        control
            .send(&Command::secret("PASS", "hunter2").unwrap())
            .await
            .unwrap();
        assert_eq!(*recorder.0.lock().unwrap(), ["> PASS ****"]);
    }

    #[tokio::test]
    async fn timeout_when_the_server_is_silent() {
        let (mut control, _server, _) = channel(20);
        assert!(matches!(
            control.read_reply().await,
            Err(FtpError::Timeout { .. })
        ));
    }

    #[tokio::test]
    async fn closed_connection() {
        let (mut control, server, _) = channel(1000);
        drop(server);
        assert!(matches!(control.read_reply().await, Err(FtpError::Closed)));
    }

    #[tokio::test]
    async fn garbage_is_an_invalid_reply() {
        let (mut control, mut server, _) = channel(1000);
        server.write_all(b"<html>not ftp</html>\r\n").await.unwrap();
        assert!(matches!(
            control.read_reply().await,
            Err(FtpError::InvalidReply(_))
        ));
    }

    #[tokio::test]
    async fn bytes_after_the_tls_go_ahead_are_refused() {
        // A man in the middle appends a command to the clear-text `234` reply.
        let (mut control, mut server, _) = channel(1000);
        server
            .write_all(b"234 AUTH TLS successful\r\n230 injected\r\n")
            .await
            .unwrap();
        assert_eq!(control.read_reply().await.unwrap().code(), 234);
        assert!(matches!(
            control.into_stream(),
            Err(FtpError::DataBeforeTls)
        ));
    }

    #[tokio::test]
    async fn clean_handover_for_tls() {
        let (mut control, mut server, _) = channel(1000);
        server
            .write_all(b"234 AUTH TLS successful\r\n")
            .await
            .unwrap();
        assert_eq!(control.read_reply().await.unwrap().code(), 234);
        assert!(control.into_stream().is_ok());
    }
}
