use super::*;

fn fmt(groups: u8, quals: u8, phase: FinalPhase) -> TournamentFormat {
    TournamentFormat {
        phase1: Phase1 {
            num_groups: groups,
            qualifiers_per_group: quals,
            legs: 1,
        },
        final_phase: phase,
        group_stage: true,
    }
}

fn ko(knockout_legs: u8, final_legs: u8, third_place: bool) -> FinalPhase {
    FinalPhase::Knockout {
        knockout_legs,
        final_legs,
        third_place,
    }
}

#[test]
fn legacy_shape_is_valid() {
    assert!(fmt(2, 2, ko(1, 1, false)).validate().is_ok());
}

#[test]
fn league_only_needs_a_single_group() {
    assert!(fmt(1, 1, FinalPhase::None).validate().is_ok());
    assert!(fmt(2, 2, FinalPhase::None).validate().is_err());
}

#[test]
fn knockout_and_league_need_two_qualifiers() {
    assert!(fmt(1, 1, ko(1, 1, false)).validate().is_err());
    assert!(fmt(1, 1, FinalPhase::League { legs: 1 })
        .validate()
        .is_err());
    assert!(fmt(1, 2, FinalPhase::League { legs: 2 }).validate().is_ok());
}

#[test]
fn third_place_needs_four_qualifiers() {
    assert!(fmt(1, 3, ko(1, 1, true)).validate().is_err());
    assert!(fmt(2, 2, ko(2, 2, true)).validate().is_ok());
}

#[test]
fn ranges_are_enforced() {
    assert!(fmt(0, 2, ko(1, 1, false)).validate().is_err());
    assert!(fmt(9, 2, ko(1, 1, false)).validate().is_err());
    assert!(fmt(2, 5, ko(1, 1, false)).validate().is_err());
    assert!(fmt(2, 2, ko(3, 1, false)).validate().is_err());
    assert!(fmt(2, 2, ko(1, 0, false)).validate().is_err());
    assert!(fmt(2, 2, FinalPhase::League { legs: 3 })
        .validate()
        .is_err());
    let mut f = fmt(2, 2, ko(1, 1, false));
    f.phase1.legs = 3;
    assert!(f.validate().is_err());
}

#[test]
fn final_phase_round_trips_through_columns() {
    let p = ko(2, 1, true);
    let (kind, k, f, l, t) = p.columns();
    assert_eq!(kind, "knockout");
    assert_eq!(FinalPhase::from_columns(kind, k, f, l, t), Some(p));
    assert_eq!(
        FinalPhase::from_columns("league", 1, 1, 2, false),
        Some(FinalPhase::League { legs: 2 })
    );
    assert_eq!(
        FinalPhase::from_columns("none", 1, 1, 1, false),
        Some(FinalPhase::None)
    );
    assert_eq!(FinalPhase::from_columns("bogus", 1, 1, 1, false), None);
}

#[test]
fn knockout_only_ignores_phase_one_numbers_and_checks_legs() {
    assert!(TournamentFormat::knockout_only(2, 2, true)
        .validate()
        .is_ok());
    assert!(TournamentFormat::knockout_only(3, 1, false)
        .validate()
        .is_err());
    assert!(TournamentFormat::knockout_only(1, 0, false)
        .validate()
        .is_err());
    let mut f = TournamentFormat::knockout_only(1, 1, false);
    f.phase1.num_groups = 0;
    assert!(f.validate().is_ok());
}

#[test]
fn knockout_only_rejects_other_final_phases() {
    for phase in [FinalPhase::None, FinalPhase::League { legs: 1 }] {
        let mut f = TournamentFormat::knockout_only(1, 1, false);
        f.final_phase = phase;
        assert!(f.validate().is_err());
    }
}
