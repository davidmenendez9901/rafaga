//! Protocol-agnostic queue policy (§2a).
//!
//! The scheduler only sees [`Candidate`]s: an id, a priority and the user's
//! order. It knows nothing about HTTP, so torrents and Telegram transfers
//! plug into the same queue later.

use crate::db::Priority;

/// A transfer waiting for a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub id: i64,
    pub priority: Priority,
    /// User order (smaller first).
    pub position: i64,
}

/// Which waiting transfers to start now: highest priority first, then the
/// user's order. `max_concurrent == 0` means no limit.
pub fn pick(waiting: &[Candidate], active: usize, max_concurrent: usize) -> Vec<i64> {
    let free = if max_concurrent == 0 {
        usize::MAX
    } else {
        max_concurrent.saturating_sub(active)
    };
    let mut sorted = waiting.to_vec();
    sorted.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then(a.position.cmp(&b.position))
            .then(a.id.cmp(&b.id))
    });
    sorted.into_iter().take(free).map(|c| c.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: i64, priority: Priority, position: i64) -> Candidate {
        Candidate {
            id,
            priority,
            position,
        }
    }

    #[test]
    fn fills_free_slots_by_priority_then_order() {
        let waiting = [
            c(1, Priority::Normal, 3),
            c(2, Priority::Low, 1),
            c(3, Priority::High, 9),
            c(4, Priority::Normal, 2),
        ];
        assert_eq!(pick(&waiting, 0, 2), [3, 4]);
        assert_eq!(pick(&waiting, 1, 2), [3]);
        assert!(pick(&waiting, 2, 2).is_empty());
        assert!(pick(&waiting, 5, 2).is_empty());
        assert_eq!(pick(&waiting, 3, 0), [3, 4, 1, 2]);
    }
}
