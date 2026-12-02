//! Decides a knockout tie played over one leg or an aggregate of several.

use std::collections::BTreeMap;

use super::EntryId;

/// Goals of one leg; `home`/`away` are that leg's sides (swapped on the second leg).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegScore {
    pub home: EntryId,
    pub away: EntryId,
    pub home_goals: u32,
    pub away_goals: u32,
}

/// Winner by aggregate goals. A level aggregate is settled only by `penalties_winner`; there is
/// no away-goals rule. `None` while undecided: no legs, or level without a valid penalties winner.
pub fn resolve_tie(legs: &[LegScore], penalties_winner: Option<EntryId>) -> Option<EntryId> {
    let mut goals: BTreeMap<EntryId, u32> = BTreeMap::new();
    for l in legs {
        *goals.entry(l.home).or_default() += l.home_goals;
        *goals.entry(l.away).or_default() += l.away_goals;
    }
    let mut ranked: Vec<(EntryId, u32)> = goals.into_iter().collect();
    ranked.sort_by_key(|(_, g)| std::cmp::Reverse(*g));
    match ranked.as_slice() {
        [(a, ga), (b, gb), ..] if ga == gb => penalties_winner.filter(|p| p == a || p == b),
        [(a, _), ..] => Some(*a),
        [] => None,
    }
}
