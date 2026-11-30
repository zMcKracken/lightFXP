// SPDX-License-Identifier: GPL-3.0-or-later

//! Byte streams that connections run over.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Anything a control or data connection can run over: a TCP socket, a TLS
/// stream, a proxy tunnel, or an in-memory pipe in tests.
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// A boxed [`Stream`].
pub type BoxStream = Box<dyn Stream>;

/// Turns an abrupt end of a TLS stream into an ordinary end of stream.
///
/// TLS says a peer must announce the end of its data with `close_notify`, so
/// that a cut connection cannot pass for a complete one. Many FTP servers
/// simply close the socket after the last byte of a file, and a TLS library
/// then reports an error at exactly the point where the file ended. For FTP
/// data connections that error carries no information the protocol does not
/// already give: the reply on the control connection says whether the
/// transfer completed, and sizes are checked afterwards. So data connections
/// are read through this wrapper, and control connections never are.
#[derive(Debug)]
pub struct LenientEof<S>(pub S);

impl<S: AsyncRead + Unpin> AsyncRead for LenientEof<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match Pin::new(&mut self.0).poll_read(cx, buf) {
            Poll::Ready(Err(error)) if error.kind() == io::ErrorKind::UnexpectedEof => {
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for LenientEof<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(cx)
    }
}

/// Lends a stream to something that will wrap it, such as a TLS layer,
/// in a way that it can be taken back from under the wrapper later.
///
/// FTP's `CCC` ends the encryption of a control connection and goes on
/// in the clear over the same socket. A TLS layer owns the stream it was
/// given and, told to end, also closes it; through this the layer gets a
/// stream whose closing only flushes, and the lender keeps the means to
/// have the real one back once the layer has said its goodbye.
#[must_use]
pub fn lend(stream: BoxStream) -> (Lent, Lender) {
    let shared = Arc::new(Mutex::new(Some(stream)));
    (Lent(shared.clone()), Lender(shared))
}

type Slot = Arc<Mutex<Option<BoxStream>>>;

/// The borrower's end of [`lend`]: a stream like the one lent, for as
/// long as it has not been taken back. After that it reads as ended and
/// refuses writes.
pub struct Lent(Slot);

/// The lender's end of [`lend`].
pub struct Lender(Slot);

impl Lender {
    /// Takes the stream back. `None` if it was taken back already.
    #[must_use]
    pub fn take_back(self) -> Option<BoxStream> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

impl std::fmt::Debug for Lent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lent")
    }
}

impl std::fmt::Debug for Lender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lender")
    }
}

fn taken_back() -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, "the stream was taken back")
}

impl AsyncRead for Lent {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            Some(stream) => Pin::new(stream).poll_read(cx, buf),
            None => Poll::Ready(Ok(())),
        }
    }
}

impl AsyncWrite for Lent {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            Some(stream) => Pin::new(stream).poll_write(cx, buf),
            None => Poll::Ready(Err(taken_back())),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            Some(stream) => Pin::new(stream).poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    /// The wrapper is done with the stream; the stream itself goes on.
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_flush(cx)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncReadExt;

    use super::*;

    /// Yields some bytes and then the error a TLS stream gives when the peer
    /// closes without `close_notify`.
    struct CutShort(Option<&'static [u8]>);

    impl AsyncRead for CutShort {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            match self.0.take() {
                Some(data) => {
                    buf.put_slice(data);
                    Poll::Ready(Ok(()))
                }
                None => Poll::Ready(Err(io::ErrorKind::UnexpectedEof.into())),
            }
        }
    }

    #[tokio::test]
    async fn abrupt_end_reads_as_end_of_stream() {
        let mut received = Vec::new();
        LenientEof(CutShort(Some(b"file contents")))
            .read_to_end(&mut received)
            .await
            .unwrap();
        assert_eq!(received, b"file contents");
    }

    #[tokio::test]
    async fn without_the_wrapper_it_is_an_error() {
        let mut received = Vec::new();
        let error = CutShort(Some(b"file contents"))
            .read_to_end(&mut received)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[tokio::test]
    async fn other_errors_pass_through() {
        struct Broken;
        impl AsyncRead for Broken {
            fn poll_read(
                self: Pin<&mut Self>,
                _: &mut Context<'_>,
                _: &mut ReadBuf<'_>,
            ) -> Poll<io::Result<()>> {
                Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()))
            }
        }
        let mut received = Vec::new();
        let error = LenientEof(Broken)
            .read_to_end(&mut received)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    }

    #[tokio::test]
    async fn a_stream_lent_is_taken_back_open_after_the_borrower_closed_it() {
        use tokio::io::AsyncWriteExt;

        let (ours, mut theirs) = tokio::io::duplex(64);
        let (mut lent, lender) = lend(Box::new(ours));
        lent.write_all(b"through the wrapper").await.unwrap();
        // The borrower closing does not close what was lent.
        lent.shutdown().await.unwrap();
        let mut seen = [0u8; 19];
        theirs.read_exact(&mut seen).await.unwrap();
        assert_eq!(&seen, b"through the wrapper");

        let mut back = lender.take_back().expect("still there");
        back.write_all(b"directly").await.unwrap();
        let mut seen = [0u8; 8];
        theirs.read_exact(&mut seen).await.unwrap();
        assert_eq!(&seen, b"directly");
        theirs.write_all(b"answer").await.unwrap();
        let mut answer = [0u8; 6];
        back.read_exact(&mut answer).await.unwrap();
        assert_eq!(&answer, b"answer");

        // What is left of the borrower's end is an ended stream.
        let mut rest = Vec::new();
        assert_eq!(lent.read_to_end(&mut rest).await.unwrap(), 0);
        assert!(lent.write_all(b"too late").await.is_err());
        lent.flush().await.unwrap();
    }
}
