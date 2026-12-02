use super::*;

fn entries(n: i64) -> Vec<EntryId> {
    (1..=n).collect()
}

fn first_round(b: &Bracket) -> Vec<(Option<EntryId>, Option<EntryId>)> {
    b.rounds[0].iter().map(|s| (s.home, s.away)).collect()
}

#[test]
fn two_entries_play_the_final_directly() {
    let b = build_seeded_knockout(&entries(2)).unwrap();
    assert_eq!(b.rounds.len(), 1);
    assert_eq!(first_round(&b), vec![(Some(1), Some(2))]);
}

#[test]
fn three_entries_give_the_top_seed_the_only_bye() {
    let b = build_seeded_knockout(&entries(3)).unwrap();
    assert_eq!(first_round(&b), vec![(Some(1), None), (Some(2), Some(3))]);
    assert_eq!(b.rounds[0][0].winner, Some(1));
    assert_eq!(b.rounds[1][0].home, Some(1));
}

#[test]
fn four_entries_pair_one_vs_four_and_two_vs_three_on_opposite_halves() {
    let b = build_seeded_knockout(&entries(4)).unwrap();
    assert_eq!(
        first_round(&b),
        vec![(Some(1), Some(4)), (Some(2), Some(3))]
    );
}

#[test]
fn eight_entries_use_standard_bracket_seeding() {
    let b = build_seeded_knockout(&entries(8)).unwrap();
    let pairs: Vec<_> = first_round(&b)
        .into_iter()
        .map(|(h, a)| (h.unwrap(), a.unwrap()))
        .collect();
    assert_eq!(pairs, vec![(1, 8), (4, 5), (2, 7), (3, 6)]);
}

#[test]
fn bye_counts_and_positions_for_awkward_sizes() {
    for (n, byes) in [(5, 3), (6, 2), (7, 1), (9, 7), (16, 0)] {
        let b = build_seeded_knockout(&entries(n)).unwrap();
        let bye_slots: Vec<_> = b.rounds[0].iter().filter(|s| s.winner.is_some()).collect();
        assert_eq!(bye_slots.len(), byes, "n={n}");
        let mut bye_seeds: Vec<_> = bye_slots.iter().map(|s| s.winner.unwrap()).collect();
        bye_seeds.sort();
        assert_eq!(bye_seeds, (1..=byes as i64).collect::<Vec<_>>(), "n={n}");
    }
}

#[test]
fn every_entry_appears_once_and_round_one_has_no_same_seed_collisions() {
    for n in [2, 3, 4, 5, 6, 7, 8, 9, 16] {
        let b = build_seeded_knockout(&entries(n)).unwrap();
        let mut seen: Vec<EntryId> = b.rounds[0]
            .iter()
            .flat_map(|s| [s.home, s.away])
            .flatten()
            .collect();
        seen.sort();
        assert_eq!(seen, entries(n), "n={n}");
        assert!(b.rounds[0].iter().all(|s| s.home != s.away), "n={n}");
    }
}

#[test]
fn top_two_seeds_sit_on_opposite_halves() {
    for n in [4, 5, 6, 7, 8, 9, 16] {
        let b = build_seeded_knockout(&entries(n)).unwrap();
        let half = b.rounds[0].len() / 2;
        let side_of = |seed: EntryId| {
            b.rounds[0]
                .iter()
                .position(|s| s.home == Some(seed) || s.away == Some(seed))
                .unwrap()
                / half
        };
        assert_ne!(side_of(1), side_of(2), "n={n}");
    }
}

#[test]
fn rejects_fewer_than_two_and_duplicates() {
    assert!(build_seeded_knockout(&[]).is_err());
    assert!(build_seeded_knockout(&[7]).is_err());
    assert!(build_seeded_knockout(&[7, 7]).is_err());
}
