//! Data saver (§2a: protocol-agnostic): counts received bytes per local day
//! and stops transfers when a daily or monthly cap is reached.

use std::sync::{Arc, Mutex};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::db::Db;

/// Caps in bytes; 0 = no cap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCap {
    pub daily: u64,
    pub monthly: u64,
}

/// Bytes received today and this month.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageView {
    pub today: u64,
    pub month: u64,
    pub cap: DataCap,
    pub over_cap: bool,
}

/// Unsaved bytes kept in memory before writing them to the database.
const FLUSH_EVERY: u64 = 1024 * 1024;

type Clock = Arc<dyn Fn() -> Date + Send + Sync>;

pub struct Usage {
    db: Arc<Db>,
    clock: Clock,
    state: Mutex<State>,
}

struct State {
    day: Date,
    today: u64,
    month: u64,
    pending: u64,
    cap: DataCap,
    /// Cancelled when a cap is reached; replaced when usage is under it again.
    stop: CancellationToken,
    /// Set when the cap is crossed, cleared by `take_reached` (one event).
    reached: bool,
}

fn day_key(d: Date) -> String {
    d.to_string()
}

fn month_key(d: Date) -> String {
    format!("{:04}-{:02}-", d.year(), d.month())
}

impl std::fmt::Debug for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Usage").finish_non_exhaustive()
    }
}

impl Usage {
    /// Uses the local calendar date.
    pub fn new(db: Arc<Db>) -> Self {
        Self::with_clock(db, Arc::new(|| jiff::ZonedDateTime::now().date()))
    }

    pub fn with_clock(db: Arc<Db>, clock: Clock) -> Self {
        let day = clock();
        let today = db.usage(&day_key(day)).unwrap_or(0);
        let month = db.usage(&month_key(day)).unwrap_or(0);
        Self {
            db,
            clock,
            state: Mutex::new(State {
                day,
                today,
                month,
                pending: 0,
                cap: DataCap::default(),
                stop: CancellationToken::new(),
                reached: false,
            }),
        }
    }

    fn over(s: &State) -> bool {
        (s.cap.daily > 0 && s.today >= s.cap.daily)
            || (s.cap.monthly > 0 && s.month >= s.cap.monthly)
    }

    /// Writes pending bytes and moves to a new day/month when the date changed.
    fn roll(&self, s: &mut State) {
        let today = (self.clock)();
        if today != s.day {
            self.flush_locked(s);
            let new_month = month_key(today) != month_key(s.day);
            s.day = today;
            s.today = self.db.usage(&day_key(today)).unwrap_or(0);
            if new_month {
                s.month = self.db.usage(&month_key(today)).unwrap_or(0);
            }
        }
        if !Self::over(s) && s.stop.is_cancelled() {
            s.stop = CancellationToken::new();
        }
    }

    fn flush_locked(&self, s: &mut State) {
        if s.pending > 0 {
            if let Err(e) = self.db.add_usage(&day_key(s.day), s.pending) {
                tracing::warn!(error = %e, "cannot save data usage");
                return;
            }
            s.pending = 0;
        }
    }

    /// Counts received bytes. Returns false once a cap is reached.
    pub fn add(&self, n: u64) -> bool {
        let mut s = self.state.lock().unwrap();
        self.roll(&mut s);
        s.today += n;
        s.month += n;
        s.pending += n;
        if s.pending >= FLUSH_EVERY {
            self.flush_locked(&mut s);
        }
        if Self::over(&s) {
            if !s.stop.is_cancelled() {
                s.reached = true;
            }
            s.stop.cancel();
            false
        } else {
            true
        }
    }

    /// True once after the cap was crossed (to notify the user once).
    pub fn take_reached(&self) -> bool {
        std::mem::take(&mut self.state.lock().unwrap().reached)
    }

    /// Saves the bytes counted so far.
    pub fn flush(&self) {
        let mut s = self.state.lock().unwrap();
        self.flush_locked(&mut s);
    }

    pub fn set_cap(&self, cap: DataCap) {
        let mut s = self.state.lock().unwrap();
        s.cap = cap;
        if Self::over(&s) {
            s.stop.cancel();
        }
        self.roll(&mut s);
    }

    /// Whether a cap is reached now (also handles a new day or month).
    pub fn over_cap(&self) -> bool {
        let mut s = self.state.lock().unwrap();
        self.roll(&mut s);
        Self::over(&s)
    }

    /// Cancelled when a cap is reached; take a fresh one for each run.
    pub fn stop_token(&self) -> CancellationToken {
        let mut s = self.state.lock().unwrap();
        self.roll(&mut s);
        s.stop.clone()
    }

    pub fn view(&self) -> UsageView {
        let mut s = self.state.lock().unwrap();
        self.roll(&mut s);
        UsageView {
            today: s.today,
            month: s.month,
            cap: s.cap,
            over_cap: Self::over(&s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    fn clock() -> (Arc<AtomicI32>, Clock) {
        // Day number since 2026-12-30.
        let n = Arc::new(AtomicI32::new(0));
        let c = n.clone();
        let f: Clock = Arc::new(move || {
            jiff::civil::date(2026, 12, 30)
                .checked_add(jiff::Span::new().days(c.load(Ordering::SeqCst)))
                .unwrap()
        });
        (n, f)
    }

    #[test]
    fn daily_cap_stops_and_resets_the_next_day() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let (day, c) = clock();
        let u = Usage::with_clock(db.clone(), c);
        u.set_cap(DataCap {
            daily: 3 * 1024 * 1024,
            monthly: 0,
        });
        let token = u.stop_token();
        assert!(u.add(2 * 1024 * 1024));
        assert!(!token.is_cancelled());
        assert!(!u.add(1024 * 1024));
        assert!(token.is_cancelled());
        assert!(u.over_cap());

        day.store(1, Ordering::SeqCst); // next day (and a new month)
        assert!(!u.over_cap());
        assert!(!u.stop_token().is_cancelled());
        assert_eq!(db.usage("2026-12-30").unwrap(), 3 * 1024 * 1024);
        assert_eq!(u.view().today, 0);
    }

    #[test]
    fn monthly_cap_survives_restarts_and_new_days() {
        let db = Arc::new(Db::open_in_memory().unwrap());
        let (day, c) = clock();
        let cap = DataCap {
            daily: 0,
            monthly: 5 * 1024 * 1024,
        };
        {
            let u = Usage::with_clock(db.clone(), c.clone());
            u.set_cap(cap);
            assert!(u.add(4 * 1024 * 1024));
            u.flush();
        }
        day.store(1, Ordering::SeqCst); // 2026-12-31, same month
        let u = Usage::with_clock(db.clone(), c.clone());
        u.set_cap(cap);
        assert_eq!(u.view().month, 4 * 1024 * 1024);
        assert!(!u.add(1024 * 1024));
        day.store(2, Ordering::SeqCst); // 2027-01-01
        assert!(!u.over_cap());
        assert_eq!(u.view().month, 0);
    }
}
