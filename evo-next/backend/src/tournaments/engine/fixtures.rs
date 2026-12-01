//! Round-robin fixtures using the circle method.

use super::EntryId;

/// One scheduled match; `round` and `slot` are 1-based, slots are
/// consecutive within a round (byes do not consume a slot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fixture {
    pub round: u32,
    pub slot: u32,
    pub home: EntryId,
    pub away: EntryId,
}

/// Every pair meets once per leg. `legs == 2` adds a mirrored second leg
/// with home and away swapped; any other value is treated as a single leg.
/// Odd entry counts produce a bye per round (no fixture). Output is sorted
/// by round then slot.
pub fn round_robin(entries: &[EntryId], legs: u8) -> Vec<Fixture> {
    if entries.len() < 2 {
        return Vec::new();
    }
    let mut ring: Vec<Option<EntryId>> = entries.iter().map(|&e| Some(e)).collect();
    if ring.len() % 2 == 1 {
        ring.push(None);
    }
    let rounds = ring.len() - 1;
    let mut fixtures = Vec::new();
    for round in 0..rounds {
        push_round(&ring, round, &mut fixtures);
        // Entry 0 stays fixed, the rest rotate.
        ring[1..].rotate_right(1);
    }
    if legs == 2 {
        let mirrored: Vec<Fixture> = fixtures
            .iter()
            .map(|f| Fixture {
                round: f.round + rounds as u32,
                slot: f.slot,
                home: f.away,
                away: f.home,
            })
            .collect();
        fixtures.extend(mirrored);
    }
    fixtures
}

fn push_round(ring: &[Option<EntryId>], round: usize, out: &mut Vec<Fixture>) {
    let m = ring.len();
    let mut slot = 0;
    for i in 0..m / 2 {
        let (Some(a), Some(b)) = (ring[i], ring[m - 1 - i]) else {
            continue;
        };
        slot += 1;
        // Alternating who hosts keeps home/away counts within one of each other.
        let swap = if i == 0 { round % 2 == 1 } else { i % 2 == 1 };
        let (home, away) = if swap { (b, a) } else { (a, b) };
        out.push(Fixture {
            round: round as u32 + 1,
            slot,
            home,
            away,
        });
    }
}
