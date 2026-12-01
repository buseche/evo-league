use super::*;

fn q(group: char, position: u32, entry: EntryId) -> GroupQualifier {
    GroupQualifier {
        group,
        position,
        entry,
    }
}

/// `groups` groups with `per` qualifiers each; entry id = 100*group_idx + position.
fn field(groups: usize, per: u32) -> Vec<GroupQualifier> {
    let mut v = Vec::new();
    for g in 0..groups {
        for p in 1..=per {
            v.push(q(
                (b'A' + g as u8) as char,
                p,
                100 * (g as i64 + 1) + p as i64,
            ));
        }
    }
    v
}

fn id(group: char, pos: i64) -> EntryId {
    100 * (group as i64 - 'A' as i64 + 1) + pos
}

fn pair(b: &Bracket, slot: usize) -> (Option<EntryId>, Option<EntryId>) {
    (b.rounds[0][slot].home, b.rounds[0][slot].away)
}

#[test]
fn two_groups_two_qualifiers_cross_seed() {
    let b = build_knockout(&field(2, 2)).unwrap();
    assert_eq!(b.rounds.len(), 2);
    assert_eq!(pair(&b, 0), (Some(id('A', 1)), Some(id('B', 2))));
    assert_eq!(pair(&b, 1), (Some(id('B', 1)), Some(id('A', 2))));
}

#[test]
fn four_groups_two_qualifiers_cross_seed() {
    let b = build_knockout(&field(4, 2)).unwrap();
    assert_eq!(b.rounds.len(), 3);
    assert_eq!(pair(&b, 0), (Some(id('A', 1)), Some(id('B', 2))));
    assert_eq!(pair(&b, 1), (Some(id('C', 1)), Some(id('D', 2))));
    assert_eq!(pair(&b, 2), (Some(id('B', 1)), Some(id('A', 2))));
    assert_eq!(pair(&b, 3), (Some(id('D', 1)), Some(id('C', 2))));
}

#[test]
fn three_groups_one_qualifier_gives_winner_a_bye() {
    let b = build_knockout(&field(3, 1)).unwrap();
    assert_eq!(b.rounds.len(), 2);
    assert_eq!(b.rounds[0][0].winner, Some(id('A', 1)));
    assert_eq!(b.rounds[1][0].home, Some(id('A', 1)));
    assert_eq!(b.rounds[1][0].away, None);
}

#[test]
fn field_sizes_and_bye_counts() {
    for groups in 1..=8usize {
        for per in 1..=3u32 {
            let f = field(groups, per);
            let n = f.len();
            if n < 2 {
                continue;
            }
            let b = build_knockout(&f).unwrap();
            let p = n.next_power_of_two();
            assert_eq!(b.rounds[0].len(), p / 2, "g={groups} per={per}");
            let byes = b.rounds[0].iter().filter(|s| s.winner.is_some()).count();
            assert_eq!(byes, p - n, "g={groups} per={per}");
            let mut seen: Vec<EntryId> = b.rounds[0]
                .iter()
                .flat_map(|s| [s.home, s.away])
                .flatten()
                .collect();
            seen.sort();
            let mut want: Vec<EntryId> = f.iter().map(|x| x.entry).collect();
            want.sort();
            assert_eq!(seen, want);
            assert_eq!(b.rounds.last().unwrap().len(), 1);
        }
    }
}

#[test]
fn byes_go_to_group_winners() {
    for (groups, per) in [(3usize, 1u32), (3, 2), (5, 1), (6, 1), (6, 2)] {
        let f = field(groups, per);
        let b = build_knockout(&f).unwrap();
        for s in b.rounds[0].iter().filter(|s| s.winner.is_some()) {
            let w = s.winner.unwrap();
            assert_eq!(w % 100, 1, "bye for non-winner {w} g={groups} per={per}");
        }
    }
}

#[test]
fn same_group_teams_do_not_meet_in_round_one_when_avoidable() {
    for (groups, per) in [(2usize, 2u32), (4, 2), (4, 3), (6, 2), (8, 2)] {
        let b = build_knockout(&field(groups, per)).unwrap();
        for s in &b.rounds[0] {
            if let (Some(h), Some(a)) = (s.home, s.away) {
                assert_ne!(h / 100, a / 100, "g={groups} per={per}");
            }
        }
    }
}

#[test]
fn links_are_consistent() {
    let b = build_knockout(&field(4, 2)).unwrap();
    assert_eq!(b.rounds[0][0].next, Some((2, 1, Side::Home)));
    assert_eq!(b.rounds[0][1].next, Some((2, 1, Side::Away)));
    assert_eq!(b.rounds[0][2].next, Some((2, 2, Side::Home)));
    assert_eq!(b.rounds[1][1].next, Some((3, 1, Side::Away)));
    assert_eq!(b.rounds[2][0].next, None);
    assert_eq!((b.rounds[1][1].round, b.rounds[1][1].slot), (2, 2));
}

#[test]
fn advance_flow_reaches_champion() {
    let mut b = build_knockout(&field(4, 2)).unwrap();
    assert_eq!(is_complete(&b), None);
    advance(&mut b, 1, 1, id('A', 1)).unwrap();
    advance(&mut b, 1, 2, id('D', 2)).unwrap();
    advance(&mut b, 1, 3, id('B', 1)).unwrap();
    advance(&mut b, 1, 4, id('C', 2)).unwrap();
    assert_eq!(b.rounds[1][0].home, Some(id('A', 1)));
    assert_eq!(b.rounds[1][0].away, Some(id('D', 2)));
    advance(&mut b, 2, 1, id('A', 1)).unwrap();
    advance(&mut b, 2, 2, id('C', 2)).unwrap();
    assert_eq!(is_complete(&b), None);
    advance(&mut b, 3, 1, id('C', 2)).unwrap();
    assert_eq!(is_complete(&b), Some(id('C', 2)));
}

#[test]
fn bye_winners_reach_next_round_automatically() {
    let mut b = build_knockout(&field(3, 1)).unwrap();
    advance(&mut b, 1, 2, id('C', 1)).unwrap();
    advance(&mut b, 2, 1, id('A', 1)).unwrap();
    assert_eq!(is_complete(&b), Some(id('A', 1)));
}

#[test]
fn advance_error_cases() {
    let mut b = build_knockout(&field(4, 2)).unwrap();
    assert_eq!(
        advance(&mut b, 9, 1, 1),
        Err(EngineError::MatchNotFound { round: 9, slot: 1 })
    );
    assert_eq!(
        advance(&mut b, 2, 1, 1),
        Err(EngineError::MatchNotReady { round: 2, slot: 1 })
    );
    assert_eq!(
        advance(&mut b, 1, 1, id('C', 1)),
        Err(EngineError::NotAParticipant(id('C', 1)))
    );
    advance(&mut b, 1, 1, id('A', 1)).unwrap();
    advance(&mut b, 1, 2, id('C', 1)).unwrap();
    advance(&mut b, 2, 1, id('A', 1)).unwrap();
    assert_eq!(
        advance(&mut b, 1, 1, id('B', 2)),
        Err(EngineError::WinnerLocked { round: 1, slot: 1 })
    );
}

#[test]
fn winner_can_be_corrected_while_next_match_is_open() {
    let mut b = build_knockout(&field(2, 2)).unwrap();
    advance(&mut b, 1, 1, id('A', 1)).unwrap();
    advance(&mut b, 1, 1, id('B', 2)).unwrap();
    assert_eq!(b.rounds[1][0].home, Some(id('B', 2)));
    assert_eq!(b.rounds[0][0].winner, Some(id('B', 2)));
}

#[test]
fn rejects_bad_qualifiers() {
    assert_eq!(build_knockout(&[]), Err(EngineError::NotEnoughQualifiers));
    assert_eq!(
        build_knockout(&[q('A', 1, 1)]),
        Err(EngineError::NotEnoughQualifiers)
    );
    assert_eq!(
        build_knockout(&[q('A', 1, 1), q('B', 1, 1)]),
        Err(EngineError::DuplicateEntry(1))
    );
    assert_eq!(
        build_knockout(&[q('A', 0, 1), q('B', 1, 2)]),
        Err(EngineError::InvalidPosition)
    );
}
