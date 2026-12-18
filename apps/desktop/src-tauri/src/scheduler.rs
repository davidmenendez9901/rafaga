//! Applies the user's schedules (start / pause the queue at set times).

use std::time::Duration;

use rafaga_core::schedule::{due, minute_of_week};
use tauri::{AppHandle, Manager as _};

use crate::{AppState, Settings};

/// How often the clock is checked. Schedules have minute precision.
const TICK: Duration = Duration::from_secs(15);

/// Local minute of the week (Monday 00:00 = 0).
fn now_minute_of_week() -> u32 {
    let now = jiff::ZonedDateTime::now();
    let weekday = u32::try_from(now.weekday().to_monday_zero_offset()).unwrap_or(0);
    let minute = u32::try_from(i32::from(now.hour()) * 60 + i32::from(now.minute())).unwrap_or(0);
    minute_of_week(weekday, minute)
}

/// Starts the background ticker. Nothing fires for the launch minute itself.
pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last = now_minute_of_week();
        let mut tick = tokio::time::interval(TICK);
        loop {
            tick.tick().await;
            let now = now_minute_of_week();
            if now == last {
                continue;
            }
            let manager = app.state::<AppState>().manager.clone();
            // A new day or month may lift a data cap: let waiting downloads go.
            manager.pump();
            let entries = Settings::load(manager.engine().db()).schedules;
            for action in due(&entries, last, now) {
                if let Err(e) = manager.apply_schedule(action).await {
                    tracing::warn!(?action, error = %e, "schedule failed");
                }
            }
            last = now;
        }
    });
}
