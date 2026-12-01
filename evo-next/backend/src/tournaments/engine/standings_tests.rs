use super::*;

fn r(home: EntryId, away: EntryId, hs: u32, as_: u32) -> PlayedResult {
    PlayedResult {
        home,
        away,
        home_score: hs,
        away_score: as_,
    }
}

fn order(rows: &[StandingRow]) -> Vec<EntryId> {
    rows.iter().map(|x| x.entry).collect()
}

#[test]
fn empty_results_give_zero_rows_with_positions() {
    let rows = compute_standings(&[5, 3, 9], &[]).unwrap();
    assert_eq!(order(&rows), vec![3, 5, 9]);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row.position, i as u32 + 1);
        assert_eq!(
            (row.played, row.points, row.gf, row.ga, row.gd),
            (0, 0, 0, 0, 0)
        );
    }
}

#[test]
fn simple_table_counts_points_and_goals() {
    let rows =
        compute_standings(&[1, 2, 3], &[r(1, 2, 3, 0), r(2, 3, 1, 1), r(3, 1, 0, 2)]).unwrap();
    assert_eq!(order(&rows), vec![1, 3, 2]);
    let a = &rows[0];
    assert_eq!(
        (a.played, a.won, a.drawn, a.lost, a.gf, a.ga, a.gd, a.points),
        (2, 2, 0, 0, 5, 0, 5, 6)
    );
    assert_eq!(rows[1].points, 1);
    assert_eq!(rows[2].points, 1);
}

#[test]
fn two_way_tie_uses_head_to_head_before_goal_difference() {
    // 1 and 2 both end on 6 points; 2 beat 1 but 1 has the far better goal difference.
    let results = [
        r(1, 2, 0, 1),
        r(1, 3, 9, 0),
        r(2, 3, 1, 0),
        r(1, 4, 1, 0),
        r(2, 4, 0, 1),
        r(3, 4, 0, 0),
    ];
    let rows = compute_standings(&[1, 2, 3, 4], &results).unwrap();
    assert_eq!(rows[0].points, 6);
    assert_eq!(rows[1].points, 6);
    assert_eq!(order(&rows)[..2], [2, 1]);
}

#[test]
fn three_way_tie_resolved_by_mini_table() {
    // 1,2,3 each win once against another of the trio -> mini-table points tie;
    // mini-table goal difference decides: 1 (+2), 3 (0), 2 (-2).
    let results = [
        r(1, 2, 3, 0),
        r(2, 3, 1, 0),
        r(3, 1, 1, 0),
        r(1, 4, 0, 0),
        r(2, 4, 0, 0),
        r(3, 4, 0, 0),
    ];
    let rows = compute_standings(&[1, 2, 3, 4], &results).unwrap();
    assert_eq!(order(&rows), vec![1, 3, 2, 4]);
}

#[test]
fn level_two_way_tie_after_h2h_falls_to_entry_id() {
    // 1 and 2 are level on points, h2h, goal difference and goals for.
    let results = [
        r(1, 2, 1, 1),
        r(1, 3, 1, 0),
        r(2, 3, 1, 0),
        r(3, 4, 9, 0),
        r(1, 4, 0, 1),
        r(2, 4, 0, 1),
    ];
    let rows = compute_standings(&[1, 2, 3, 4], &results).unwrap();
    assert_eq!(order(&rows), vec![4, 1, 2, 3]);
}

#[test]
fn tie_falls_back_to_overall_goal_difference() {
    // 1 and 2 drew; same points, same h2h; 2 has the better overall GD.
    let results = [r(1, 2, 1, 1), r(1, 3, 1, 0), r(2, 3, 4, 0)];
    let rows = compute_standings(&[1, 2, 3], &results).unwrap();
    assert_eq!(order(&rows), vec![2, 1, 3]);
}

#[test]
fn final_tiebreak_is_lowest_entry_id() {
    let rows = compute_standings(&[7, 4], &[r(7, 4, 2, 2)]).unwrap();
    assert_eq!(order(&rows), vec![4, 7]);
    let rows = compute_standings(&[4, 7], &[r(4, 7, 2, 2)]).unwrap();
    assert_eq!(order(&rows), vec![4, 7]);
}

#[test]
fn unknown_entry_and_self_match_are_errors() {
    assert_eq!(
        compute_standings(&[1, 2], &[r(1, 9, 1, 0)]),
        Err(EngineError::UnknownEntry(9))
    );
    assert_eq!(
        compute_standings(&[1, 2], &[r(1, 1, 1, 0)]),
        Err(EngineError::SelfMatch(1))
    );
    assert_eq!(
        compute_standings(&[1, 1], &[]),
        Err(EngineError::DuplicateEntry(1))
    );
}

#[test]
fn result_order_does_not_change_the_table() {
    let mut results = vec![
        r(1, 2, 2, 1),
        r(2, 3, 0, 0),
        r(3, 1, 1, 1),
        r(1, 4, 3, 3),
        r(4, 2, 1, 0),
    ];
    let a = compute_standings(&[1, 2, 3, 4], &results).unwrap();
    results.reverse();
    assert_eq!(a, compute_standings(&[4, 3, 2, 1], &results).unwrap());
}
