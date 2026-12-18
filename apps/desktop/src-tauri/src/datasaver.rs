//! Data saver in the desktop app: applies the caps and detects very slow
//! connections (then the queue runs one download at a time).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use rafaga_core::Manager;
use rafaga_core::datasaver::DataCap;

use crate::settings::DataSaverPrefs;

const MIB: u64 = 1024 * 1024;

/// Total speed below this for [`HOLD`] means "very low bandwidth".
pub const SLOW_BPS: f64 = 64.0 * 1024.0;
/// Speed above this for [`HOLD`] leaves low-bandwidth mode.
pub const FAST_BPS: f64 = 128.0 * 1024.0;
pub const HOLD: Duration = Duration::from_secs(10);

/// Caps for the core (none when the data saver is off).
pub fn caps(p: &DataSaverPrefs) -> DataCap {
    if !p.enabled {
        return DataCap::default();
    }
    DataCap {
        daily: p.daily_mb.saturating_mul(MIB),
        monthly: p.monthly_mb.saturating_mul(MIB),
    }
}

/// Applies the data saver settings to the running engine.
pub fn apply(manager: &Arc<Manager>, p: &DataSaverPrefs) {
    manager.engine().usage().set_cap(caps(p));
    if !(p.enabled && p.single_on_slow) {
        manager.set_low_bandwidth(false);
    }
    manager.pump();
}

/// Decides low-bandwidth mode from progress events, with hysteresis.
#[derive(Default)]
pub struct SlowDetector {
    speeds: HashMap<i64, f64>,
    slow_since: Option<Instant>,
    fast_since: Option<Instant>,
    low: bool,
}

impl SlowDetector {
    pub fn progress(&mut self, id: i64, speed: f64) {
        self.speeds.insert(id, speed);
    }

    /// A download stopped running.
    pub fn stopped(&mut self, id: i64) {
        self.speeds.remove(&id);
    }

    /// Returns the new mode when it changes.
    pub fn evaluate(&mut self, now: Instant) -> Option<bool> {
        if self.speeds.is_empty() {
            self.slow_since = None;
            self.fast_since = None;
            return None;
        }
        let total: f64 = self.speeds.values().sum();
        if total < SLOW_BPS {
            self.fast_since = None;
            let since = *self.slow_since.get_or_insert(now);
            if !self.low && now.duration_since(since) >= HOLD {
                self.low = true;
                return Some(true);
            }
        } else if total > FAST_BPS {
            self.slow_since = None;
            let since = *self.fast_since.get_or_insert(now);
            if self.low && now.duration_since(since) >= HOLD {
                self.low = false;
                return Some(false);
            }
        } else {
            self.slow_since = None;
            self.fast_since = None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_only_when_enabled() {
        let mut p = DataSaverPrefs {
            daily_mb: 100,
            monthly_mb: 2000,
            ..Default::default()
        };
        assert_eq!(caps(&p), DataCap::default());
        p.enabled = true;
        assert_eq!(caps(&p).daily, 100 * MIB);
        assert_eq!(caps(&p).monthly, 2000 * MIB);
    }

    #[test]
    fn slow_mode_needs_a_sustained_slow_period_and_recovers() {
        let t0 = Instant::now();
        let mut d = SlowDetector::default();
        d.progress(1, 20_000.0);
        d.progress(2, 20_000.0);
        assert_eq!(d.evaluate(t0), None);
        assert_eq!(d.evaluate(t0 + Duration::from_secs(5)), None);
        assert_eq!(d.evaluate(t0 + HOLD), Some(true));
        assert_eq!(d.evaluate(t0 + HOLD * 2), None);
        // Medium speed: stays low (hysteresis).
        d.progress(2, 80_000.0);
        assert_eq!(d.evaluate(t0 + HOLD * 3), None);
        d.progress(1, 200_000.0);
        let t1 = t0 + HOLD * 4;
        assert_eq!(d.evaluate(t1), None);
        assert_eq!(d.evaluate(t1 + HOLD), Some(false));
        // Nothing running: no decision.
        d.stopped(1);
        d.stopped(2);
        assert_eq!(d.evaluate(t1 + HOLD * 5), None);
    }
}
