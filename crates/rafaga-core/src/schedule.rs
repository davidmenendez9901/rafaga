//! Schedules: start or pause the queue at given times and weekdays.
//!
//! Pure time arithmetic on "minute of the week" (Monday 00:00 = 0), so the
//! UI supplies local time and tests need no clock. Ticks may be irregular
//! (the Mac slept): every boundary in `(last, now]` fires once.

use serde::{Deserialize, Serialize};

pub const MINUTES_PER_DAY: u32 = 24 * 60;
pub const MINUTES_PER_WEEK: u32 = 7 * MINUTES_PER_DAY;

/// What a schedule entry does when its time comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScheduleAction {
    /// Queue every paused download (the queue limits still apply).
    Start,
    /// Pause everything.
    Pause,
}

/// "On these weekdays at HH:MM, start/pause".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleEntry {
    pub enabled: bool,
    pub action: ScheduleAction,
    /// Monday first.
    pub days: [bool; 7],
    /// Minutes since midnight (0..1440).
    pub minute: u32,
}

/// Minute of the week from a weekday (0 = Monday) and minutes since midnight.
pub fn minute_of_week(weekday_from_monday: u32, minute_of_day: u32) -> u32 {
    (weekday_from_monday % 7) * MINUTES_PER_DAY + minute_of_day % MINUTES_PER_DAY
}

/// Actions whose time is in `(last, now]` (both minutes of the week; the
/// interval may wrap past Sunday midnight), in the order they happened.
/// Gaps longer than a day only fire what is in the last day, so waking up
/// after a long sleep does not replay a week of schedules.
pub fn due(entries: &[ScheduleEntry], last: u32, now: u32) -> Vec<ScheduleAction> {
    let span = (now + MINUTES_PER_WEEK - last) % MINUTES_PER_WEEK;
    let span = span.min(MINUTES_PER_DAY);
    let from = (now + MINUTES_PER_WEEK - span) % MINUTES_PER_WEEK;
    let mut hits: Vec<(u32, ScheduleAction)> = Vec::new();
    for e in entries
        .iter()
        .filter(|e| e.enabled && e.minute < MINUTES_PER_DAY)
    {
        for (day, on) in e.days.iter().enumerate() {
            if !on {
                continue;
            }
            let at = minute_of_week(day as u32, e.minute);
            // Distance after `from`, in (0, span].
            let offset = (at + MINUTES_PER_WEEK - from) % MINUTES_PER_WEEK;
            if offset > 0 && offset <= span {
                hits.push((offset, e.action));
            }
        }
    }
    hits.sort_by_key(|(o, _)| *o);
    hits.into_iter().map(|(_, a)| a).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(action: ScheduleAction, days: [bool; 7], h: u32, m: u32) -> ScheduleEntry {
        ScheduleEntry {
            enabled: true,
            action,
            days,
            minute: h * 60 + m,
        }
    }

    const WEEKDAYS: [bool; 7] = [true, true, true, true, true, false, false];

    #[test]
    fn fires_once_at_its_minute_on_its_days() {
        let s = [entry(ScheduleAction::Start, WEEKDAYS, 2, 0)];
        let mon_2 = minute_of_week(0, 120);
        assert_eq!(due(&s, mon_2 - 1, mon_2), [ScheduleAction::Start]);
        assert!(due(&s, mon_2, mon_2 + 1).is_empty());
        assert!(due(&s, mon_2 - 2, mon_2 - 1).is_empty());
        let sat_2 = minute_of_week(5, 120);
        assert!(due(&s, sat_2 - 1, sat_2).is_empty());
    }

    #[test]
    fn catches_up_after_sleep_and_wraps_the_week() {
        let s = [
            entry(ScheduleAction::Start, [true; 7], 1, 0),
            entry(ScheduleAction::Pause, [true; 7], 7, 0),
        ];
        // Slept from Monday 00:30 to 08:00: start then pause, in order.
        assert_eq!(
            due(&s, minute_of_week(0, 30), minute_of_week(0, 480)),
            [ScheduleAction::Start, ScheduleAction::Pause]
        );
        // Sunday 23:59 → Monday 01:00 crosses the week boundary.
        assert_eq!(
            due(&s, minute_of_week(6, 1439), minute_of_week(0, 60)),
            [ScheduleAction::Start]
        );
    }

    #[test]
    fn long_gaps_only_replay_the_last_day_and_disabled_never_fires() {
        let mut s = vec![entry(ScheduleAction::Start, [true; 7], 12, 0)];
        // Three days asleep: only one start, not three.
        assert_eq!(
            due(&s, minute_of_week(0, 0), minute_of_week(3, 13 * 60)),
            [ScheduleAction::Start]
        );
        s[0].enabled = false;
        assert!(due(&s, minute_of_week(0, 0), minute_of_week(0, 13 * 60)).is_empty());
        // Same minute: nothing.
        assert!(due(&s, 5, 5).is_empty());
    }
}
