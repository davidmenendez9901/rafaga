//! Block plan for `upload.getFile`. Telegram requires `offset` and `limit`
//! to be multiples of 4 KiB, 1 MiB to be a multiple of `limit`, and one
//! request never to cross a 1 MiB boundary. Fixed 512 KiB parts at
//! multiples of 512 KiB meet all of that; segments of the engine can start
//! anywhere (dynamic splits, resume), so a request may cover bytes before
//! the segment, which are dropped.

/// Bytes per request (the most Telegram serves at once).
pub const PART: u64 = 512 * 1024;

/// One `upload.getFile` call and what to keep of its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub offset: u64,
    pub limit: u32,
    /// Leading bytes of the answer that belong to an earlier segment.
    pub skip: usize,
    /// Bytes to keep after `skip` (the answer can be shorter at the end of
    /// the file).
    pub take: usize,
}

/// Requests covering `start..end` of the file, in order.
pub fn requests(start: u64, end: u64) -> impl Iterator<Item = Request> {
    let mut pos = start;
    std::iter::from_fn(move || {
        if pos >= end {
            return None;
        }
        let offset = pos - pos % PART;
        let stop = end.min(offset + PART);
        let r = Request {
            offset,
            limit: PART as u32,
            skip: (pos - offset) as usize,
            take: (stop - pos) as usize,
        };
        pos = stop;
        Some(r)
    })
}

/// Rounds a split point down to a part boundary, so new segments start on
/// one and waste no bytes. Never returns less than `min`.
pub fn align(point: u64, min: u64) -> u64 {
    (point - point % PART).max(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn valid(r: &Request) -> bool {
        let l = u64::from(r.limit);
        r.offset.is_multiple_of(4096)
            && l.is_multiple_of(4096)
            && MIB.is_multiple_of(l)
            && r.offset / MIB == (r.offset + l - 1) / MIB
    }

    #[test]
    fn aligned_range_is_whole_parts() {
        let rs: Vec<_> = requests(0, 3 * PART).collect();
        assert_eq!(rs.len(), 3);
        assert!(rs.iter().all(|r| r.skip == 0 && r.take == PART as usize));
        assert_eq!(rs[2].offset, 2 * PART);
    }

    #[test]
    fn unaligned_segment_drops_the_front_and_stops_at_its_end() {
        let rs: Vec<_> = requests(PART + 100, 2 * PART + 7).collect();
        assert_eq!(
            rs,
            vec![
                Request {
                    offset: PART,
                    limit: PART as u32,
                    skip: 100,
                    take: PART as usize - 100
                },
                Request {
                    offset: 2 * PART,
                    limit: PART as u32,
                    skip: 0,
                    take: 7
                },
            ]
        );
    }

    #[test]
    fn every_request_follows_telegrams_rules_and_tiles_the_range() {
        for (start, end) in [
            (0, 1),
            (5, 10 * MIB + 3),
            (MIB - 1, MIB + 1),
            (3 * PART, 3 * PART + 1),
        ] {
            let mut next = start;
            for r in requests(start, end) {
                assert!(valid(&r), "{r:?}");
                assert_eq!(r.offset + r.skip as u64, next);
                next += r.take as u64;
            }
            assert_eq!(next, end);
        }
        assert_eq!(requests(9, 9).count(), 0);
    }

    #[test]
    fn split_points_land_on_parts() {
        assert_eq!(align(PART * 3 + 5, 0), PART * 3);
        assert_eq!(align(100, PART), PART);
    }
}
