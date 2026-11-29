// SPDX-License-Identifier: GPL-3.0-or-later

//! Speed limits.
//!
//! A [`Limiter`] keeps the bytes that pass through it at or under a rate.
//! [`Throttled`] wraps a stream and makes it obey one. The rate can be
//! changed while a transfer runs, the way FlashFXP's session speed limit can.
//!
//! A limit applies to data that passes through this computer. A transfer
//! from site to site does not, and cannot be limited from here.

use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Instant, Sleep};

/// A speed limit shared by whatever streams are given a copy of it.
#[derive(Debug, Clone)]
pub struct Limiter {
    inner: Arc<Mutex<Inner>>,
}

#[derive(Debug)]
struct Inner {
    /// Bytes per second; zero for no limit.
    rate: u64,
    /// When the bytes already let through will have "used up" their time.
    busy_until: Instant,
}

impl Limiter {
    /// A limiter at `bytes_per_second`, or none at zero.
    #[must_use]
    pub fn new(bytes_per_second: u64) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                rate: bytes_per_second,
                busy_until: Instant::now(),
            })),
        }
    }

    /// A limiter from a setting in KB/s, where zero means no limit.
    #[must_use]
    pub fn from_kilobytes(kilobytes_per_second: u32) -> Self {
        Self::new(u64::from(kilobytes_per_second) * 1024)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        // A panic while holding the lock cannot leave the two numbers in a
        // state that matters: carry on with whatever is there.
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Changes the rate, effective at once. Zero removes the limit.
    pub fn set_rate(&self, bytes_per_second: u64) {
        self.lock().rate = bytes_per_second;
    }

    /// The rate in bytes per second; zero for no limit.
    #[must_use]
    pub fn rate(&self) -> u64 {
        self.lock().rate
    }

    /// The most bytes to move in one go, so that a slow limit comes out as a
    /// steady trickle rather than a burst and a long pause: about a tenth of
    /// a second's worth.
    #[must_use]
    pub fn chunk(&self) -> usize {
        match self.rate() {
            0 => usize::MAX,
            rate => usize::try_from((rate / 10).max(256)).unwrap_or(usize::MAX),
        }
    }

    /// Records that `bytes` went through just now, and says how long to wait
    /// before letting more through.
    #[must_use]
    pub fn spend(&self, bytes: usize) -> Duration {
        let mut inner = self.lock();
        if inner.rate == 0 {
            return Duration::ZERO;
        }
        let now = Instant::now();
        // Time not used while idle is not saved up for a burst later.
        let from = inner.busy_until.max(now);
        // Whole nanoseconds, in integers wide enough not to overflow.
        let nanoseconds = bytes as u128 * 1_000_000_000 / u128::from(inner.rate);
        let cost = Duration::from_nanos(u64::try_from(nanoseconds).unwrap_or(u64::MAX));
        inner.busy_until = from + cost;
        inner.busy_until.saturating_duration_since(now)
    }
}

/// Whether an address is on the local network: FlashFXP's "Disable for
/// local network servers" turns limits (and compression) off for these.
#[must_use]
pub fn is_local_network(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback()
                // Unique local fc00::/7 and link-local fe80::/10.
                || first & 0xfe00 == 0xfc00
                || first & 0xffc0 == 0xfe80
                || v6.to_ipv4_mapped().is_some_and(|v4| is_local_network(IpAddr::V4(v4)))
        }
    }
}

/// A stream that moves bytes no faster than its limiter allows.
pub struct Throttled<T> {
    inner: T,
    limiter: Limiter,
    pause: Option<Pin<Box<Sleep>>>,
}

impl<T> Throttled<T> {
    /// Wraps a stream.
    pub fn new(inner: T, limiter: Limiter) -> Self {
        Self {
            inner,
            limiter,
            pause: None,
        }
    }

    /// The stream inside.
    pub fn into_inner(self) -> T {
        self.inner
    }

    /// Waits out the pause owed for the bytes already moved.
    fn wait(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        if let Some(pause) = &mut self.pause {
            if pause.as_mut().poll(cx).is_pending() {
                return Poll::Pending;
            }
            self.pause = None;
        }
        Poll::Ready(())
    }

    fn moved(&mut self, bytes: usize) {
        let owed = self.limiter.spend(bytes);
        if !owed.is_zero() {
            self.pause = Some(Box::pin(tokio::time::sleep(owed)));
        }
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Throttled<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        if self.wait(cx).is_pending() {
            return Poll::Pending;
        }
        let allowed = data.len().min(self.limiter.chunk());
        let part = data.get(..allowed).unwrap_or(data);
        let written = Pin::new(&mut self.inner).poll_write(cx, part);
        if let Poll::Ready(Ok(bytes)) = written {
            self.moved(bytes);
        }
        written
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Throttled<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        if self.wait(cx).is_pending() {
            return Poll::Pending;
        }
        let allowed = buffer.remaining().min(self.limiter.chunk());
        // Read into a window of the caller's buffer no larger than allowed.
        let window = buffer.initialize_unfilled_to(allowed);
        let mut limited = ReadBuf::new(window);
        let read = Pin::new(&mut self.inner).poll_read(cx, &mut limited);
        let bytes = limited.filled().len();
        if let Poll::Ready(Ok(())) = read {
            buffer.advance(bytes);
            self.moved(bytes);
        }
        read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// How long it takes, on the paused clock, to push `bytes` through.
    async fn time_to_write(limiter: &Limiter, bytes: usize) -> Duration {
        let started = Instant::now();
        let mut sink = Throttled::new(Vec::new(), limiter.clone());
        sink.write_all(&vec![7u8; bytes]).await.unwrap();
        assert_eq!(sink.into_inner().len(), bytes, "every byte arrives");
        started.elapsed()
    }

    /// The pause owed for the last chunk is never waited for: nothing comes
    /// after it. So a transfer takes up to one chunk's worth less than the
    /// bytes divided by the rate; a fifth of a second covers every rate used
    /// here except the very slow ones, which say so themselves.
    fn close_to(actual: Duration, expected: Duration) -> bool {
        close_within(actual, expected, Duration::from_millis(200))
    }

    fn close_within(actual: Duration, expected: Duration, slack: Duration) -> bool {
        actual <= expected + Duration::from_millis(20) && actual + slack >= expected
    }

    #[tokio::test(start_paused = true)]
    async fn writing_takes_as_long_as_the_limit_says() {
        for (rate, bytes, seconds) in [
            (10_240u64, 102_400usize, 10.0),
            (1_024, 10_240, 10.0),
            (1_048_576, 10_485_760, 10.0),
            (50_000, 25_000, 0.5),
            (300, 3_000, 10.0),
        ] {
            let limiter = Limiter::new(rate);
            let took = time_to_write(&limiter, bytes).await;
            let expected = Duration::from_secs_f64(seconds);
            // One chunk's worth of slack, whatever the rate.
            let chunk = u64::try_from(limiter.chunk()).unwrap();
            let slack = Duration::from_millis(chunk * 1000 / rate + 20);
            assert!(
                close_within(took, expected, slack),
                "{bytes} bytes at {rate}/s took {took:?}, expected {expected:?}"
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn reading_takes_as_long_as_the_limit_says() {
        let data = vec![9u8; 51_200];
        let mut source = Throttled::new(data.as_slice(), Limiter::from_kilobytes(10));
        let started = Instant::now();
        let mut read = Vec::new();
        source.read_to_end(&mut read).await.unwrap();
        assert_eq!(read, data);
        assert!(
            close_to(started.elapsed(), Duration::from_secs(5)),
            "{:?}",
            started.elapsed()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn no_limit_means_no_waiting() {
        assert_eq!(
            time_to_write(&Limiter::new(0), 50_000_000).await,
            Duration::ZERO
        );
        assert_eq!(
            time_to_write(&Limiter::from_kilobytes(0), 1_000).await,
            Duration::ZERO
        );
        assert_eq!(Limiter::new(0).chunk(), usize::MAX);
    }

    #[tokio::test(start_paused = true)]
    async fn the_flow_is_a_trickle_not_bursts() {
        // At 10 KB/s nothing larger than about a tenth of a second's worth
        // goes through at once, however much is offered.
        let limiter = Limiter::from_kilobytes(10);
        assert_eq!(limiter.chunk(), 1024);
        let mut sink = Throttled::new(Vec::new(), limiter.clone());
        let written = sink.write(&vec![0u8; 1_000_000]).await.unwrap();
        assert_eq!(written, 1024);
        // Very slow limits still move a sensible amount per write.
        assert_eq!(Limiter::new(100).chunk(), 256);
    }

    #[tokio::test(start_paused = true)]
    async fn two_streams_share_one_limit() {
        let limiter = Limiter::from_kilobytes(10);
        let started = Instant::now();
        let (first, second) = tokio::join!(
            time_to_write(&limiter, 51_200),
            time_to_write(&limiter, 51_200)
        );
        let total = started.elapsed();
        assert!(
            close_to(total, Duration::from_secs(10)),
            "together they took {total:?}"
        );
        assert!(
            first > Duration::from_secs(8) && second > Duration::from_secs(8),
            "neither starved the other: {first:?} {second:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_rate_can_change_while_bytes_flow() {
        let limiter = Limiter::from_kilobytes(10);
        let started = Instant::now();
        let mut sink = Throttled::new(Vec::new(), limiter.clone());
        sink.write_all(&vec![0u8; 20_480]).await.unwrap();
        assert!(close_to(started.elapsed(), Duration::from_secs(2)));
        limiter.set_rate(102_400);
        assert_eq!(limiter.rate(), 102_400);
        let changed = Instant::now();
        sink.write_all(&vec![0u8; 204_800]).await.unwrap();
        assert!(
            close_to(changed.elapsed(), Duration::from_secs(2)),
            "{:?}",
            changed.elapsed()
        );
        // And the limit can be lifted altogether.
        limiter.set_rate(0);
        let lifted = Instant::now();
        sink.write_all(&vec![0u8; 5_000_000]).await.unwrap();
        assert!(
            lifted.elapsed() < Duration::from_millis(200),
            "only the pause already owed is waited"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn idle_time_is_not_saved_up_for_a_burst() {
        let limiter = Limiter::from_kilobytes(10);
        time_to_write(&limiter, 1_024).await;
        tokio::time::sleep(Duration::from_secs(60)).await;
        let took = time_to_write(&limiter, 20_480).await;
        assert!(
            close_to(took, Duration::from_secs(2)),
            "after a minute idle it still took {took:?}"
        );
    }

    #[test]
    fn local_network_addresses() {
        for local in [
            "10.1.2.3",
            "192.168.0.10",
            "172.16.0.1",
            "172.31.255.255",
            "127.0.0.1",
            "169.254.3.4",
            "::1",
            "fd12:3456::1",
            "fe80::1",
            "::ffff:192.168.1.1",
        ] {
            assert!(is_local_network(local.parse().unwrap()), "{local}");
        }
        for public in [
            "8.8.8.8",
            "172.32.0.1",
            "192.0.2.1",
            "2001:db8::1",
            "::ffff:8.8.8.8",
            "fec0::1",
        ] {
            assert!(!is_local_network(public.parse().unwrap()), "{public}");
        }
    }
}
