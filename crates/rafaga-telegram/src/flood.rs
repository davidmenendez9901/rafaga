//! Hard rule 2 (plan.md §3): on `FLOOD_WAIT_x` only the affected account
//! pauses, for the seconds Telegram asks; requests are also paced below
//! Telegram's limits so that waits stay rare.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use tokio::time::Instant;

/// Waits longer than this are shown to the user (plan §6b).
pub const NOTIFY_AFTER: Duration = Duration::from_secs(60);

/// Per-account pause after a `FLOOD_WAIT`.
#[derive(Default)]
pub struct FloodGate {
    until: Mutex<HashMap<String, Instant>>,
}

impl FloodGate {
    /// Records a `FLOOD_WAIT` of `secs` for `account` (an extra second
    /// covers clock rounding). Returns true when the user should be told.
    pub fn hit(&self, account: &str, secs: u32) -> bool {
        let wait = Duration::from_secs(u64::from(secs) + 1);
        let until = Instant::now() + wait;
        let mut map = self.until.lock().unwrap();
        let slot = map.entry(account.to_owned()).or_insert(until);
        *slot = (*slot).max(until);
        wait > NOTIFY_AFTER
    }

    /// Time left before `account` may send again.
    pub fn remaining(&self, account: &str) -> Option<Duration> {
        let now = Instant::now();
        let mut map = self.until.lock().unwrap();
        match map.get(account) {
            Some(&t) if t > now => Some(t - now),
            Some(_) => {
                map.remove(account);
                None
            }
            None => None,
        }
    }

    /// Sleeps while `account` is paused (a later hit extends the wait).
    pub async fn wait(&self, account: &str) {
        while let Some(d) = self.remaining(account) {
            tokio::time::sleep(d).await;
        }
    }
}

/// At most `per_second` requests per account, evenly spaced.
pub struct Pacer {
    gap: Duration,
    next: Mutex<HashMap<String, Instant>>,
}

impl Pacer {
    pub fn new(per_second: u32) -> Self {
        Self {
            gap: Duration::from_secs(1) / per_second.max(1),
            next: Mutex::default(),
        }
    }

    /// Waits for `account`'s next slot.
    pub async fn ready(&self, account: &str) {
        let at = {
            let now = Instant::now();
            let mut map = self.next.lock().unwrap();
            let slot = map.entry(account.to_owned()).or_insert(now);
            let at = (*slot).max(now);
            *slot = at + self.gap;
            at
        };
        tokio::time::sleep_until(at).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn only_the_flooded_account_waits() {
        let g = FloodGate::default();
        assert!(!g.hit("a", 30));
        assert!(g.remaining("b").is_none());
        let start = Instant::now();
        g.wait("b").await;
        assert_eq!(start.elapsed(), Duration::ZERO);
        g.wait("a").await;
        assert_eq!(start.elapsed(), Duration::from_secs(31));
        assert!(g.remaining("a").is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn long_waits_are_reported_and_never_shortened() {
        let g = FloodGate::default();
        assert!(g.hit("a", 300));
        assert!(!g.hit("a", 5));
        assert!(g.remaining("a").unwrap() > Duration::from_secs(300));
    }

    #[tokio::test(start_paused = true)]
    async fn pacer_spaces_requests_per_account() {
        let p = Pacer::new(10);
        let start = Instant::now();
        for _ in 0..5 {
            p.ready("a").await;
        }
        assert_eq!(start.elapsed(), Duration::from_millis(400));
        p.ready("b").await;
        assert_eq!(start.elapsed(), Duration::from_millis(400));
    }
}
