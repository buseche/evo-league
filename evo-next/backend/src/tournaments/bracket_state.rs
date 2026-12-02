//! Bridges persisted knockout rows and the pure engine `Bracket`: rebuild the bracket before an
//! edit and diff it afterwards so only the slots the engine touched are written back.
use super::engine::{Bracket, BracketSlot, Side};
use super::rows::MatchRow;

/// Where the winner of (round, slot) goes; same cross-slot rule the engine builds with.
fn next_of(round: u32, slot: u32, total_rounds: u32) -> Option<(u32, u32, Side)> {
    if round >= total_rounds {
        return None;
    }
    let side = if slot % 2 == 1 {
        Side::Home
    } else {
        Side::Away
    };
    Some((round + 1, slot.div_ceil(2), side))
}

/// Rebuilds the bracket from knockout rows. A tie has one row per leg: the sides come from leg 1
/// and the winner from the last leg. Returns None when the rows do not form a dense rounds x
/// slots grid (corrupt data), so callers never advance on a partial picture.
pub fn bracket_from_rows(rows: &[MatchRow]) -> Option<Bracket> {
    let total = rows.iter().map(|r| r.round).max()? as u32;
    let mut rounds: Vec<Vec<BracketSlot>> = (1..=total).map(|_| Vec::new()).collect();
    let mut sorted: Vec<&MatchRow> = rows.iter().collect();
    sorted.sort_by_key(|r| (r.round, r.slot, r.leg));
    for r in sorted {
        let (round, slot) = (r.round as u32, r.slot as u32);
        let bucket = rounds.get_mut(round.checked_sub(1)? as usize)?;
        if let Some(last) = bucket.last_mut().filter(|l| l.slot == slot) {
            last.winner = r.winner_entry_id;
            continue;
        }
        if slot as usize != bucket.len() + 1 {
            return None;
        }
        bucket.push(BracketSlot {
            round,
            slot,
            home: r.home_entry_id,
            away: r.away_entry_id,
            winner: r.winner_entry_id,
            next: next_of(round, slot, total),
        });
    }
    rounds
        .iter()
        .all(|r| !r.is_empty())
        .then_some(Bracket { rounds })
}

/// Sides of a leg row: even legs swap the tie's home and away.
pub fn leg_sides(leg: i64, home: Option<i64>, away: Option<i64>) -> (Option<i64>, Option<i64>) {
    if leg % 2 == 0 {
        (away, home)
    } else {
        (home, away)
    }
}

/// A slot whose participants or winner differ between two bracket snapshots.
#[derive(Debug, PartialEq, Eq)]
pub struct SlotChange {
    pub round: u32,
    pub slot: u32,
    pub home: Option<i64>,
    pub away: Option<i64>,
}

/// Slots whose participants changed; winners are persisted separately by the result writer.
pub fn participant_changes(before: &Bracket, after: &Bracket) -> Vec<SlotChange> {
    let mut out = Vec::new();
    for round in &after.rounds {
        for s in round {
            let changed = before
                .get(s.round, s.slot)
                .is_none_or(|b| b.home != s.home || b.away != s.away);
            if changed {
                out.push(SlotChange {
                    round: s.round,
                    slot: s.slot,
                    home: s.home,
                    away: s.away,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::engine::{advance, build_knockout, GroupQualifier};
    use super::*;

    fn rows_of(b: &Bracket) -> Vec<MatchRow> {
        b.rounds
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, s)| MatchRow {
                id: i as i64 + 1,
                stage: "knockout".into(),
                group_label: String::new(),
                round: s.round as i64,
                slot: s.slot as i64,
                leg: 1,
                home_entry_id: s.home,
                away_entry_id: s.away,
                home_score: None,
                away_score: None,
                winner_entry_id: s.winner,
                status: "pending".into(),
                source: None,
                played_at: None,
            })
            .collect()
    }

    fn four() -> Bracket {
        let q = |g, p, e| GroupQualifier {
            group: g,
            position: p,
            entry: e,
        };
        build_knockout(&[q('A', 1, 1), q('A', 2, 2), q('B', 1, 3), q('B', 2, 4)]).unwrap()
    }

    #[test]
    fn rebuild_round_trips_engine_output() {
        let b = four();
        assert_eq!(bracket_from_rows(&rows_of(&b)), Some(b));
    }

    #[test]
    fn rebuild_handles_byes() {
        let q = |g, p, e| GroupQualifier {
            group: g,
            position: p,
            entry: e,
        };
        let b = build_knockout(&[q('A', 1, 1), q('A', 2, 2), q('B', 1, 3)]).unwrap();
        assert_eq!(bracket_from_rows(&rows_of(&b)), Some(b));
    }

    #[test]
    fn rejects_gaps_and_empty() {
        assert_eq!(bracket_from_rows(&[]), None);
        let mut rows = rows_of(&four());
        rows.retain(|r| !(r.round == 1 && r.slot == 1));
        assert_eq!(bracket_from_rows(&rows), None);
    }

    #[test]
    fn diff_reports_only_the_advanced_slot() {
        let before = four();
        let mut after = before.clone();
        let first = before.get(1, 1).unwrap();
        let winner = first.home.unwrap();
        advance(&mut after, 1, 1, winner).unwrap();
        let changes = participant_changes(&before, &after);
        assert_eq!(changes.len(), 1);
        assert_eq!((changes[0].round, changes[0].slot), (2, 1));
        assert_eq!(changes[0].home, Some(winner));
    }

    fn leg_rows() -> Vec<MatchRow> {
        let mut rows = rows_of(&four());
        let leg2: Vec<MatchRow> = rows
            .iter()
            .filter(|r| r.round == 1)
            .map(|r| MatchRow {
                id: r.id + 100,
                leg: 2,
                home_entry_id: r.away_entry_id,
                away_entry_id: r.home_entry_id,
                ..r.clone()
            })
            .collect();
        rows.extend(leg2);
        rows
    }

    #[test]
    fn rebuild_merges_legs_into_one_slot_with_the_last_leg_winner() {
        let mut rows = leg_rows();
        let b = bracket_from_rows(&rows).unwrap();
        assert_eq!(b, four());
        let first = rows.iter_mut().find(|r| r.leg == 2 && r.slot == 1).unwrap();
        first.winner_entry_id = first.away_entry_id;
        let b = bracket_from_rows(&rows).unwrap();
        assert_eq!(b.get(1, 1).unwrap().winner, b.get(1, 1).unwrap().home);
    }

    #[test]
    fn even_legs_swap_the_sides() {
        assert_eq!(leg_sides(1, Some(1), Some(2)), (Some(1), Some(2)));
        assert_eq!(leg_sides(2, Some(1), Some(2)), (Some(2), Some(1)));
    }
}
