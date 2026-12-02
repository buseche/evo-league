use super::*;

fn ids(n: usize) -> Vec<EntryId> {
    (1..=n as i64).collect()
}

#[test]
fn snake_sizes_differ_by_at_most_one() {
    for n in [7usize, 8, 9, 10] {
        for g in 2..=4usize {
            if g * 2 > n {
                continue;
            }
            for mode in [DrawMode::Random, DrawMode::Seeded] {
                let groups = draw_groups(&ids(n), g, mode, 42).unwrap();
                assert_eq!(groups.len(), g);
                let sizes: Vec<usize> = groups.iter().map(|x| x.entries.len()).collect();
                assert_eq!(sizes.iter().sum::<usize>(), n);
                assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1);
                for (i, grp) in groups.iter().enumerate() {
                    assert_eq!(grp.label, (b'A' + i as u8) as char);
                }
                let mut all: Vec<_> = groups.iter().flat_map(|x| x.entries.clone()).collect();
                all.sort();
                assert_eq!(all, ids(n));
            }
        }
    }
}

#[test]
fn seeded_uses_snake_order() {
    let groups = draw_groups(&ids(8), 2, DrawMode::Seeded, 0).unwrap();
    assert_eq!(groups[0].entries, vec![1, 4, 5, 8]);
    assert_eq!(groups[1].entries, vec![2, 3, 6, 7]);
}

#[test]
fn seeded_separates_top_two_seeds() {
    for n in 4..=16usize {
        for g in 2..=(n / 2).min(8) {
            let groups = draw_groups(&ids(n), g, DrawMode::Seeded, 7).unwrap();
            let of = |e| groups.iter().position(|x| x.entries.contains(&e)).unwrap();
            assert_ne!(of(1), of(2));
        }
    }
}

#[test]
fn seeded_ignores_seed_value() {
    let a = draw_groups(&ids(9), 3, DrawMode::Seeded, 1).unwrap();
    let b = draw_groups(&ids(9), 3, DrawMode::Seeded, 999).unwrap();
    assert_eq!(a, b);
}

#[test]
fn random_is_deterministic_per_seed_and_varies_across_seeds() {
    let a = draw_groups(&ids(12), 3, DrawMode::Random, 5).unwrap();
    assert_eq!(a, draw_groups(&ids(12), 3, DrawMode::Random, 5).unwrap());
    let differs = (6..40u64).any(|s| draw_groups(&ids(12), 3, DrawMode::Random, s).unwrap() != a);
    assert!(differs);
}

#[test]
fn rejects_invalid_input() {
    assert_eq!(
        draw_groups(&ids(8), 0, DrawMode::Random, 1),
        Err(EngineError::NoGroups)
    );
    assert_eq!(
        draw_groups(&ids(100), 27, DrawMode::Random, 1),
        Err(EngineError::TooManyGroups(27))
    );
    assert_eq!(
        draw_groups(&ids(7), 4, DrawMode::Random, 1),
        Err(EngineError::GroupsTooSmall {
            entries: 7,
            groups: 4
        })
    );
    assert_eq!(
        draw_groups(&[1, 2, 3, 2], 2, DrawMode::Random, 1),
        Err(EngineError::DuplicateEntry(2))
    );
    assert!(draw_groups(&[], 1, DrawMode::Random, 1).is_err());
}

#[test]
fn order_entries_keeps_input_order_when_seeded_and_shuffles_deterministically() {
    assert_eq!(order_entries(&ids(8), DrawMode::Seeded, 1).unwrap(), ids(8));
    let a = order_entries(&ids(8), DrawMode::Random, 7).unwrap();
    assert_eq!(a, order_entries(&ids(8), DrawMode::Random, 7).unwrap());
    let mut sorted = a.clone();
    sorted.sort();
    assert_eq!(sorted, ids(8));
    assert!(order_entries(&[1, 1], DrawMode::Seeded, 0).is_err());
}
