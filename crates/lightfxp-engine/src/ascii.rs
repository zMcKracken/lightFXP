// SPDX-License-Identifier: GPL-3.0-or-later

//! Line endings for text transfers.
//!
//! In ASCII mode a line ends with CR LF on the wire, whatever the two
//! computers use. A Windows client has nothing to do: its own files end
//! lines that way. Everywhere else a line ends with LF alone, so text is
//! given its CR on the way out and loses it on the way in. Without this a
//! file sent up and fetched back comes home one byte longer per line.

use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Whether this computer's own text files need converting.
pub const CONVERTS: bool = !cfg!(windows);

/// A reader that turns LF into CR LF, leaving alone what is CR LF already.
pub struct ToNetwork<R> {
    inner: R,
    /// Converted bytes not yet handed out.
    ready: Vec<u8>,
    taken: usize,
    last_was_cr: bool,
}

impl<R> ToNetwork<R> {
    /// Wraps a reader of local text.
    pub const fn new(inner: R) -> Self {
        Self {
            inner,
            ready: Vec::new(),
            taken: 0,
            last_was_cr: false,
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for ToNetwork<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = &mut *self;
        if this.taken == this.ready.len() {
            // Nothing left over: read more, at most half of what fits, since
            // every byte may become two.
            let mut raw = [0u8; 4096];
            let limit = (buffer.remaining() / 2).clamp(1, raw.len());
            let mut window = ReadBuf::new(raw.get_mut(..limit).unwrap_or(&mut []));
            match Pin::new(&mut this.inner).poll_read(cx, &mut window) {
                Poll::Ready(Ok(())) => {}
                other => return other,
            }
            this.ready.clear();
            this.taken = 0;
            for &byte in window.filled() {
                if byte == b'\n' && !this.last_was_cr {
                    this.ready.push(b'\r');
                }
                this.ready.push(byte);
                this.last_was_cr = byte == b'\r';
            }
            // Nothing read is the end of the file: say so by adding nothing.
        }
        let rest = this.ready.get(this.taken..).unwrap_or(&[]);
        let count = rest.len().min(buffer.remaining());
        buffer.put_slice(rest.get(..count).unwrap_or(&[]));
        this.taken += count;
        Poll::Ready(Ok(()))
    }
}

/// A writer that turns CR LF into LF, leaving a CR on its own alone.
pub struct FromNetwork<W> {
    inner: W,
    /// Converted bytes not yet written.
    pending: Vec<u8>,
    written: usize,
    /// A CR was seen at the very end of the last chunk: whether it stays
    /// depends on what comes next.
    held_cr: bool,
}

impl<W> FromNetwork<W> {
    /// Wraps a writer of local text.
    pub const fn new(inner: W) -> Self {
        Self {
            inner,
            pending: Vec::new(),
            written: 0,
            held_cr: false,
        }
    }

    /// The writer inside. Call after shutting down, or what is held back is lost.
    pub fn into_inner(self) -> W {
        self.inner
    }
}

impl<W: AsyncWrite + Unpin> FromNetwork<W> {
    /// Writes out what was converted earlier.
    fn drain(&mut self, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        while self.written < self.pending.len() {
            let rest = self.pending.get(self.written..).unwrap_or(&[]);
            match Pin::new(&mut self.inner).poll_write(cx, rest) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(std::io::ErrorKind::WriteZero.into()));
                }
                Poll::Ready(Ok(count)) => self.written += count,
                Poll::Ready(Err(error)) => return Poll::Ready(Err(error)),
                Poll::Pending => return Poll::Pending,
            }
        }
        self.pending.clear();
        self.written = 0;
        Poll::Ready(Ok(()))
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for FromNetwork<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = &mut *self;
        if this.drain(cx).is_pending() {
            return Poll::Pending;
        }
        for &byte in data {
            if this.held_cr && byte != b'\n' {
                this.pending.push(b'\r');
            }
            this.held_cr = byte == b'\r';
            if !this.held_cr {
                this.pending.push(byte);
            }
        }
        // Taken in full; it reaches the file with the next write or flush.
        Poll::Ready(Ok(data.len()))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = &mut *self;
        match this.drain(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_flush(cx),
            other => other,
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = &mut *self;
        // A CR that was waiting for its LF never got one: it was just a CR.
        if this.held_cr {
            this.held_cr = false;
            this.pending.push(b'\r');
        }
        match this.drain(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_shutdown(cx),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// A reader that hands its data out in pieces of the given sizes.
    struct Pieces<'a> {
        data: &'a [u8],
        sizes: Vec<usize>,
    }

    impl AsyncRead for Pieces<'_> {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buffer: &mut ReadBuf<'_>,
        ) -> Poll<std::io::Result<()>> {
            let size = if self.sizes.is_empty() {
                usize::MAX
            } else {
                self.sizes.remove(0)
            };
            let count = size.min(self.data.len()).min(buffer.remaining());
            let (head, tail) = self.data.split_at(count);
            buffer.put_slice(head);
            self.data = tail;
            Poll::Ready(Ok(()))
        }
    }

    async fn to_network(local: &[u8], sizes: Vec<usize>) -> Vec<u8> {
        let mut reader = ToNetwork::new(Pieces { data: local, sizes });
        let mut out = Vec::new();
        reader.read_to_end(&mut out).await.unwrap();
        out
    }

    async fn from_network(wire: &[u8], split: &[usize]) -> Vec<u8> {
        let mut writer = FromNetwork::new(Vec::new());
        let mut rest = wire;
        for &size in split {
            let (head, tail) = rest.split_at(size.min(rest.len()));
            writer.write_all(head).await.unwrap();
            rest = tail;
        }
        writer.write_all(rest).await.unwrap();
        writer.shutdown().await.unwrap();
        writer.into_inner()
    }

    const CASES: [(&[u8], &[u8]); 9] = [
        (b"", b""),
        (b"no line end", b"no line end"),
        (b"one\ntwo\n", b"one\r\ntwo\r\n"),
        (b"\n\n\n", b"\r\n\r\n\r\n"),
        (b"\nstarts with one", b"\r\nstarts with one"),
        (b"already\r\nthere\r\n", b"already\r\nthere\r\n"),
        (b"mixed\r\nand\nplain\n", b"mixed\r\nand\r\nplain\r\n"),
        (b"a lone\rcarriage return", b"a lone\rcarriage return"),
        (b"ends with one\r", b"ends with one\r"),
    ];

    #[tokio::test]
    async fn going_out_every_line_gets_cr_lf() {
        for (local, wire) in CASES {
            assert_eq!(
                to_network(local, Vec::new()).await,
                wire,
                "{:?}",
                String::from_utf8_lossy(local)
            );
        }
    }

    #[tokio::test]
    async fn going_out_the_result_does_not_depend_on_how_the_file_is_read() {
        for (local, wire) in CASES {
            // Every way of cutting the file in two, and byte by byte.
            // (A first piece of no bytes at all would be the end of the file.)
            for cut in 1..=local.len() {
                assert_eq!(to_network(local, vec![cut]).await, wire, "cut at {cut}");
            }
            assert_eq!(to_network(local, vec![1; local.len()]).await, wire);
        }
    }

    #[tokio::test]
    async fn coming_in_cr_lf_becomes_lf() {
        // What was already CR LF locally comes back as LF: that is the
        // local convention, and the only reading the wire allows.
        let cases: [(&[u8], &[u8]); 8] = [
            (b"", b""),
            (b"no line end", b"no line end"),
            (b"one\r\ntwo\r\n", b"one\ntwo\n"),
            (b"\r\n\r\n", b"\n\n"),
            (b"bare\nline feeds\n", b"bare\nline feeds\n"),
            (b"a lone\rcarriage return", b"a lone\rcarriage return"),
            (b"ends with one\r", b"ends with one\r"),
            (b"two\r\r\nin a row", b"two\r\nin a row"),
        ];
        for (wire, local) in cases {
            assert_eq!(
                from_network(wire, &[]).await,
                local,
                "{:?}",
                String::from_utf8_lossy(wire)
            );
            // Every way of cutting the stream in two: a CR at the end of a
            // piece must wait to see what follows.
            for cut in 0..=wire.len() {
                assert_eq!(from_network(wire, &[cut]).await, local, "cut at {cut}");
            }
            assert_eq!(from_network(wire, &vec![1; wire.len()]).await, local);
        }
    }

    #[tokio::test]
    async fn a_file_sent_and_fetched_comes_home_unchanged() {
        let text = b"line one\nline two\n\nlast line without an end";
        let wire = to_network(text, vec![3, 5, 1]).await;
        assert_eq!(from_network(&wire, &[4, 9]).await, text);
        // Large enough to go through several internal buffers.
        let long: Vec<u8> = (0..50_000)
            .flat_map(|index| format!("line {index}\n").into_bytes())
            .collect();
        let wire = to_network(&long, Vec::new()).await;
        assert_eq!(wire.len(), long.len() + 50_000);
        assert_eq!(from_network(&wire, &[1000, 7, 123_456]).await, long);
    }

    #[test]
    fn only_windows_needs_no_conversion() {
        assert_eq!(CONVERTS, !cfg!(windows));
    }
}
