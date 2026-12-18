//! Retry policy: which errors are worth retrying and how long to wait.

use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::Error;

/// How failed requests are retried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Retries allowed in a row without any progress; `None` retries forever.
    pub max_retries: Option<u32>,
    /// First delay; doubles on every consecutive failure.
    pub base_delay: Duration,
    /// Upper bound for one delay, so downloads resume quickly once the network is back.
    pub max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: Some(10),
            base_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(30),
        }
    }
}

impl RetryPolicy {
    /// Retry forever (the network may be down for hours).
    pub fn infinite() -> Self {
        Self {
            max_retries: None,
            ..Self::default()
        }
    }

    /// Whether attempt number `failures` (1-based, consecutive) may be retried.
    pub fn allows(&self, failures: u32) -> bool {
        self.max_retries.is_none_or(|max| failures <= max)
    }

    /// Delay before retry number `failures` (1-based), honoring a server hint.
    pub fn delay(&self, failures: u32, hint: Option<Duration>) -> Duration {
        let exp = self
            .base_delay
            .saturating_mul(1u32 << failures.saturating_sub(1).min(16));
        let base = exp.min(self.max_delay);
        // ±20 % jitter so many connections don't reconnect in lockstep.
        let jitter = 0.8 + 0.4 * pseudo_random();
        let jittered = base.mul_f64(jitter).min(self.max_delay);
        match hint {
            Some(h) => h.max(jittered).min(Duration::from_secs(300)),
            None => jittered,
        }
    }
}

/// Errors caused by the network or a temporarily unhappy server.
pub fn is_retryable(e: &Error) -> bool {
    match e {
        Error::Http(e) => !e.is_builder() && !e.is_redirect(),
        Error::Status(code) => matches!(code, 408 | 425 | 500 | 502 | 504),
        Error::Throttled { .. }
        | Error::Stalled(_)
        | Error::IncompleteSegment
        | Error::Network(_) => true,
        _ => false,
    }
}

/// Server hint carried by the error, if any.
pub fn retry_after(e: &Error) -> Option<Duration> {
    match e {
        Error::Throttled { retry_after, .. } => *retry_after,
        _ => None,
    }
}

/// Sleeps for `delay`; returns `false` if cancelled first.
pub async fn sleep_or_cancel(delay: Duration, cancel: &CancellationToken) -> bool {
    tokio::select! {
        _ = cancel.cancelled() => false,
        _ = tokio::time::sleep(delay) => true,
    }
}

/// Parses `Retry-After` in seconds (HTTP dates are ignored).
pub fn parse_retry_after(value: Option<&reqwest::header::HeaderValue>) -> Option<Duration> {
    let secs: u64 = value?.to_str().ok()?.trim().parse().ok()?;
    Some(Duration::from_secs(secs.min(3600)))
}

fn pseudo_random() -> f64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    f64::from(nanos % 1000) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_and_is_capped() {
        let p = RetryPolicy::default();
        let d1 = p.delay(1, None);
        let d4 = p.delay(4, None);
        assert!(
            d1 >= Duration::from_millis(800) && d1 <= Duration::from_millis(1200),
            "{d1:?}"
        );
        assert!(
            d4 >= Duration::from_millis(6400) && d4 <= Duration::from_millis(9600),
            "{d4:?}"
        );
        assert!(p.delay(30, None) <= p.max_delay);
    }

    #[test]
    fn server_hint_wins_when_longer() {
        let p = RetryPolicy::default();
        assert!(p.delay(1, Some(Duration::from_secs(20))) >= Duration::from_secs(20));
    }

    #[test]
    fn limits() {
        let p = RetryPolicy::default();
        assert!(p.allows(10) && !p.allows(11));
        assert!(RetryPolicy::infinite().allows(u32::MAX));
    }

    #[test]
    fn classifies_errors() {
        assert!(is_retryable(&Error::Status(502)));
        assert!(!is_retryable(&Error::Status(404)));
        assert!(is_retryable(&Error::Throttled {
            status: 429,
            retry_after: None
        }));
        assert!(!is_retryable(&Error::RangeNotHonored));
        assert!(!is_retryable(&Error::NotFound(1)));
    }

    #[test]
    fn parses_retry_after() {
        let v = reqwest::header::HeaderValue::from_static("7");
        assert_eq!(parse_retry_after(Some(&v)), Some(Duration::from_secs(7)));
        let d = reqwest::header::HeaderValue::from_static("Wed, 21 Oct 2015 07:28:00 GMT");
        assert_eq!(parse_retry_after(Some(&d)), None);
    }
}
