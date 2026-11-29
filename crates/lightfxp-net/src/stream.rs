// SPDX-License-Identifier: GPL-3.0-or-later

//! Byte streams that connections run over.

use std::io;
use std::pin::Pin;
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
}
