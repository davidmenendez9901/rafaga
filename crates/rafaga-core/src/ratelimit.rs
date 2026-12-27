//! Token-bucket speed limits (§2a: protocol-agnostic).
//!
//! A [`RateLimiter`] knows only bytes and time, so HTTP, torrents and
//! Telegram transfers share the same global limit. Readers call
//! [`Limits::acquire`] after receiving a chunk and before reading the next
//! one: waiting there slows the TCP stream down instead of dropping data.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use crate::datasaver::Usage;
use tokio_util::sync::CancellationToken;

/// How much unused allowance may pile up (as time at the configured rate).
const BURST: Duration = Duration::from_millis(250);
/// Smallest burst, so tiny limits still let a whole chunk through.
const MIN_BURST: f64 = 16.0 * 1024.0;

/// A token bucket shared by any number of transfers. Rate 0 = unlimited.
#[derive(Debug)]
pub struct RateLimiter {
    rate: AtomicU64,
    bucket: Mutex<Bucket>,
    /// Every byte reserved so far (also while unlimited): lets a
    /// coordinator measure how fast the transfers sharing it go.
    consumed: AtomicU64,
    /// Bytes per second an engine that limits itself (librqbit) is using
    /// right now; set aside for it instead of charged here (see
    /// [`RateLimiter::set_external`]).
    external: AtomicU64,
}

#[derive(Debug)]
struct Bucket {
    /// May go negative: a debt that later callers wait for (fair queueing).
    tokens: f64,
    last: Instant,
}

impl RateLimiter {
    pub fn new(bytes_per_sec: u64) -> Self {
        Self {
            rate: AtomicU64::new(bytes_per_sec),
            bucket: Mutex::new(Bucket {
                tokens: 0.0,
                last: Instant::now(),
            }),
            consumed: AtomicU64::new(0),
            external: AtomicU64::new(0),
        }
    }

    pub fn unlimited() -> Self {
        Self::new(0)
    }

    /// Bytes per second; 0 means no limit.
    pub fn rate(&self) -> u64 {
        self.rate.load(Ordering::Relaxed)
    }

    /// Changes the limit; running transfers adapt within one chunk.
    pub fn set_rate(&self, bytes_per_sec: u64) {
        self.rate.store(bytes_per_sec, Ordering::Relaxed);
        let mut b = self.bucket.lock().unwrap();
        // Forget old debt/credit so a new limit applies right away.
        b.tokens = 0.0;
        b.last = Instant::now();
    }

    /// Sets aside `bytes_per_sec` for an engine that limits itself, so the
    /// transfers waiting here share only the rest. Charging that engine's
    /// bytes here instead would arrive in lumps (it reports once a second)
    /// and every reader behind the lump would wait for all of it, per chunk:
    /// a single HTTP connection got a quarter of its share that way. The
    /// others always keep at least half the limit, so a newcomer is never
    /// shut out while the engine's own budget is being lowered.
    pub fn set_external(&self, bytes_per_sec: u64) {
        self.external.store(bytes_per_sec, Ordering::Relaxed);
    }

    /// The rate the transfers waiting here share.
    fn effective_rate(&self) -> u64 {
        let rate = self.rate();
        let external = self.external.load(Ordering::Relaxed);
        rate.saturating_sub(external).max(rate / 2).max(1)
    }

    /// Total bytes reserved since creation.
    pub fn consumed(&self) -> u64 {
        self.consumed.load(Ordering::Relaxed)
    }

    /// Takes `n` bytes of allowance and returns how long to wait for it.
    pub fn reserve(&self, n: u64) -> Duration {
        self.consumed.fetch_add(n, Ordering::Relaxed);
        if self.rate() == 0 {
            return Duration::ZERO;
        }
        let rate = self.effective_rate() as f64;
        let mut b = self.bucket.lock().unwrap();
        let now = Instant::now();
        let burst = (rate * BURST.as_secs_f64()).max(MIN_BURST);
        let refill = now.duration_since(b.last).as_secs_f64() * rate;
        b.tokens = (b.tokens + refill).min(burst);
        b.last = now;
        b.tokens -= n as f64;
        if b.tokens >= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(-b.tokens / rate)
        }
    }
}

/// Download budget for an engine that cannot wait inside the shared bucket
/// (librqbit limits itself). Alone it gets the whole global limit; while
/// other transfers are active, half. Its measured rate is set aside in the
/// bucket ([`RateLimiter::set_external`]), so the others share the rest. A
/// budget that followed the others' measured rate would never give them
/// room to grow; a fixed half also changes rarely, and librqbit grants a new
/// burst on every change. The cost: when the others are slow for their own
/// reasons, part of the limit goes unused. `None` = no global limit.
pub fn leftover_budget(global: u64, others_active: bool) -> Option<u64> {
    if global == 0 {
        return None;
    }
    Some(if others_active { global / 2 } else { global }.max(1))
}

/// The limiters that apply to one running transfer.
#[derive(Debug, Clone)]
pub struct Limits {
    pub global: Arc<RateLimiter>,
    /// This transfer's own limit.
    pub own: Arc<RateLimiter>,
    /// Data saver counter, if any.
    pub usage: Option<Arc<Usage>>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            global: Arc::new(RateLimiter::unlimited()),
            own: Arc::new(RateLimiter::unlimited()),
            usage: None,
        }
    }
}

impl Limits {
    /// Accounts for `n` received bytes, waiting as both limits require.
    /// Returns false if cancelled while waiting.
    pub async fn acquire(&self, n: u64, cancel: &CancellationToken) -> bool {
        if let Some(u) = &self.usage {
            // Over the cap cancels the run's token (see Engine::run).
            u.add(n);
        }
        let wait = self.global.reserve(n).max(self.own.reserve(n));
        if wait.is_zero() {
            return true;
        }
        tokio::select! {
            _ = cancel.cancelled() => false,
            _ = tokio::time::sleep(wait) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftover_budget_shares_the_global_limit() {
        assert_eq!(leftover_budget(0, true), None);
        assert_eq!(leftover_budget(1000, false), Some(1000));
        assert_eq!(leftover_budget(1000, true), Some(500));
        assert_eq!(leftover_budget(1, true), Some(1));
    }

    #[test]
    fn external_engines_get_their_rate_set_aside() {
        let l = RateLimiter::new(1000);
        assert_eq!(l.effective_rate(), 1000);
        l.set_external(300);
        assert_eq!(l.effective_rate(), 700);
        // The others never drop below half.
        l.set_external(900);
        assert_eq!(l.effective_rate(), 500);
        l.set_external(0);
        assert_eq!(l.effective_rate(), 1000);
    }

    #[test]
    fn counts_reserved_bytes_even_when_unlimited() {
        let l = RateLimiter::unlimited();
        l.reserve(10);
        l.reserve(5);
        assert_eq!(l.consumed(), 15);
    }

    #[tokio::test(start_paused = true)]
    async fn holds_the_average_rate() {
        let l = RateLimiter::new(100 * 1024);
        let start = Instant::now();
        let cancel = CancellationToken::new();
        let limits = Limits {
            global: Arc::new(l),
            own: Arc::new(RateLimiter::unlimited()),
            usage: None,
        };
        // 1 MiB in 16 KiB chunks at 100 KiB/s ≈ 10 s.
        for _ in 0..64 {
            assert!(limits.acquire(16 * 1024, &cancel).await);
        }
        let secs = start.elapsed().as_secs_f64();
        assert!((9.5..=10.5).contains(&secs), "{secs}");
    }

    #[tokio::test(start_paused = true)]
    async fn the_stricter_limit_wins_and_changes_apply() {
        let limits = Limits {
            global: Arc::new(RateLimiter::new(1024 * 1024)),
            own: Arc::new(RateLimiter::new(64 * 1024)),
            usage: None,
        };
        let cancel = CancellationToken::new();
        let start = Instant::now();
        for _ in 0..16 {
            limits.acquire(16 * 1024, &cancel).await;
        }
        let secs = start.elapsed().as_secs_f64();
        assert!((3.5..=4.5).contains(&secs), "{secs}");

        limits.own.set_rate(0);
        let start = Instant::now();
        for _ in 0..16 {
            limits.acquire(16 * 1024, &cancel).await;
        }
        // Now only the 1 MiB/s global limit: 256 KiB ≈ 0.25 s.
        assert!(start.elapsed() <= Duration::from_millis(300));
    }

    #[tokio::test(start_paused = true)]
    async fn unlimited_never_waits_and_cancel_interrupts() {
        let limits = Limits::default();
        let cancel = CancellationToken::new();
        let start = Instant::now();
        for _ in 0..1000 {
            limits.acquire(1 << 20, &cancel).await;
        }
        assert_eq!(start.elapsed(), Duration::ZERO);

        let slow = Limits {
            global: Arc::new(RateLimiter::new(1024)),
            own: Arc::new(RateLimiter::unlimited()),
            usage: None,
        };
        slow.acquire(1 << 20, &cancel).await; // goes deep into debt
        cancel.cancel();
        assert!(!slow.acquire(1, &cancel).await);
    }
}
