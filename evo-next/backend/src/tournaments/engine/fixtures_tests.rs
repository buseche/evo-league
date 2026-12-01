use std::collections::HashMap;

use super::*;

fn ids(n: usize) -> Vec<EntryId> {
    (1..=n as i64).collect()
}

#[test]
fn every_pair_plays_exactly_legs_times() {
    for n in 2..=9usize {
        for legs in [1u8, 2] {
            let fx = round_robin(&ids(n), legs);
            let mut ordered: HashMap<(EntryId, EntryId), u32> = HashMap::new();
            let mut unordered: HashMap<(EntryId, EntryId), u32> = HashMap::new();
            for f in &fx {
                *ordered.entry((f.home, f.away)).or_default() += 1;
                *unordered
                    .entry((f.home.min(f.away), f.home.max(f.away)))
                    .or_default() += 1;
            }
            assert_eq!(unordered.len(), n * (n - 1) / 2, "n={n}");
            assert!(
                unordered.values().all(|&c| c == legs as u32),
                "n={n} legs={legs}"
            );
            if legs == 2 {
                assert!(ordered.values().all(|&c| c == 1), "n={n}");
            }
        }
    }
}

#[test]
fn rounds_are_well_formed() {
    for n in 2..=9usize {
        for legs in [1u8, 2] {
            let fx = round_robin(&ids(n), legs);
            let per_leg = if n % 2 == 0 { n - 1 } else { n } as u32;
            let max_round = fx.iter().map(|f| f.round).max().unwrap();
            assert_eq!(max_round, per_leg * legs as u32, "n={n}");
            for r in 1..=max_round {
                let in_round: Vec<&Fixture> = fx.iter().filter(|f| f.round == r).collect();
                let mut seen = Vec::new();
                for f in &in_round {
                    seen.push(f.home);
                    seen.push(f.away);
                }
                let total = seen.len();
                seen.sort();
                seen.dedup();
                assert_eq!(seen.len(), total, "entry plays twice in round {r}, n={n}");
                let mut slots: Vec<u32> = in_round.iter().map(|f| f.slot).collect();
                slots.sort();
                assert_eq!(slots, (1..=in_round.len() as u32).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn fixtures_are_sorted_by_round_then_slot() {
    let fx = round_robin(&ids(6), 2);
    assert!(fx
        .windows(2)
        .all(|w| (w[0].round, w[0].slot) < (w[1].round, w[1].slot)));
}

#[test]
fn home_away_balance_for_even_single_leg() {
    for n in (2..=14usize).step_by(2) {
        let mut diff: HashMap<EntryId, i32> = HashMap::new();
        for f in round_robin(&ids(n), 1) {
            *diff.entry(f.home).or_default() += 1;
            *diff.entry(f.away).or_default() -= 1;
        }
        assert!(diff.values().all(|d| d.abs() <= 1), "n={n} {diff:?}");
    }
}

#[test]
fn degenerate_sizes_have_no_fixtures() {
    assert!(round_robin(&[], 1).is_empty());
    assert!(round_robin(&[1], 2).is_empty());
}

#[test]
fn second_leg_swaps_home_and_away() {
    let fx = round_robin(&ids(4), 2);
    let first: Vec<_> = fx.iter().filter(|f| f.round <= 3).collect();
    for f in first {
        assert!(fx
            .iter()
            .any(|g| g.round > 3 && g.home == f.away && g.away == f.home));
    }
}
