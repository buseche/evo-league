use super::*;

fn leg(home: EntryId, away: EntryId, hg: u32, ag: u32) -> LegScore {
    LegScore {
        home,
        away,
        home_goals: hg,
        away_goals: ag,
    }
}

#[test]
fn single_leg_decided_by_score() {
    assert_eq!(resolve_tie(&[leg(1, 2, 2, 1)], None), Some(1));
    assert_eq!(resolve_tie(&[leg(1, 2, 0, 3)], Some(1)), Some(2));
}

#[test]
fn level_single_leg_needs_penalties() {
    assert_eq!(resolve_tie(&[leg(1, 2, 1, 1)], None), None);
    assert_eq!(resolve_tie(&[leg(1, 2, 1, 1)], Some(2)), Some(2));
    assert_eq!(resolve_tie(&[leg(1, 2, 1, 1)], Some(9)), None);
}

#[test]
fn two_legs_use_aggregate_with_swapped_sides() {
    let legs = [leg(1, 2, 0, 1), leg(2, 1, 1, 3)];
    assert_eq!(resolve_tie(&legs, None), Some(1));
}

#[test]
fn level_aggregate_has_no_away_goals_rule() {
    let legs = [leg(1, 2, 0, 2), leg(2, 1, 1, 3)];
    assert_eq!(resolve_tie(&legs, None), None);
    assert_eq!(resolve_tie(&legs, Some(2)), Some(2));
}

#[test]
fn empty_tie_is_unresolved() {
    assert_eq!(resolve_tie(&[], Some(1)), None);
}
