use super::*;

fn q(group: char, position: u32, entry: EntryId) -> GroupQualifier {
    GroupQualifier {
        group,
        position,
        entry,
    }
}

fn four() -> Bracket {
    build_knockout(&[q('A', 1, 1), q('A', 2, 2), q('B', 1, 3), q('B', 2, 4)]).unwrap()
}

#[test]
fn third_place_waits_for_both_semi_finals() {
    let mut b = four();
    assert_eq!(third_place_from(&b), None);
    let first = b.get(1, 1).unwrap().home.unwrap();
    advance(&mut b, 1, 1, first).unwrap();
    assert_eq!(third_place_from(&b), None);
}

#[test]
fn third_place_pairs_the_semi_final_losers() {
    let mut b = four();
    let (s1, s2) = (b.get(1, 1).unwrap().clone(), b.get(1, 2).unwrap().clone());
    advance(&mut b, 1, 1, s1.home.unwrap()).unwrap();
    advance(&mut b, 1, 2, s2.away.unwrap()).unwrap();
    assert_eq!(
        third_place_from(&b),
        Some((s1.away.unwrap(), s2.home.unwrap()))
    );
}

#[test]
fn a_bracket_without_semi_finals_has_no_third_place() {
    let mut b = build_knockout(&[q('A', 1, 1), q('B', 1, 2)]).unwrap();
    advance(&mut b, 1, 1, 1).unwrap();
    assert_eq!(third_place_from(&b), None);
}
