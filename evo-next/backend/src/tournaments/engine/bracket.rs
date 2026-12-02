//! Single-elimination bracket built from group qualifiers.

use std::collections::HashSet;

use super::error::EngineError;
use super::EntryId;

/// An entry that advanced out of its group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupQualifier {
    pub group: char,
    /// Final group position, 1-based.
    pub position: u32,
    pub entry: EntryId,
}

/// Which side of the next match a winner fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Home,
    Away,
}

/// One knockout match; `round` and `slot` are 1-based. `next` is the
/// downstream `(round, slot, side)`, `None` for the final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BracketSlot {
    pub round: u32,
    pub slot: u32,
    pub home: Option<EntryId>,
    pub away: Option<EntryId>,
    pub winner: Option<EntryId>,
    pub next: Option<(u32, u32, Side)>,
}

/// `rounds[0]` is the first round, the last round holds the final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bracket {
    pub rounds: Vec<Vec<BracketSlot>>,
}

impl Bracket {
    /// Looks a match up by its 1-based round and slot.
    pub fn get(&self, round: u32, slot: u32) -> Option<&BracketSlot> {
        let r = self.rounds.get((round as usize).checked_sub(1)?)?;
        r.get((slot as usize).checked_sub(1)?)
    }

    fn get_mut(&mut self, round: u32, slot: u32) -> Option<&mut BracketSlot> {
        let r = self.rounds.get_mut((round as usize).checked_sub(1)?)?;
        r.get_mut((slot as usize).checked_sub(1)?)
    }
}

/// Seeds qualifiers by position then group, pads to a power of two with
/// byes for the best seeds (group winners first) and auto-advances bye
/// winners. Cross seeding pairs group winners with the runner-up of the
/// partner group (A1-B2, B1-A2, C1-D2, D1-C2) and spreads winners over
/// the bracket, so same-group entries meet as late as possible.
pub fn build_knockout(qualifiers: &[GroupQualifier]) -> Result<Bracket, EngineError> {
    validate(qualifiers)?;
    let seeds = seed_order(qualifiers);
    let size = seeds.len().next_power_of_two();
    let half = size / 2;
    let bits = half.trailing_zeros();
    let total_rounds = size.trailing_zeros();
    let mut first = vec![empty_slot(1); half];
    for k in 1..=half {
        let idx = reverse_bits(k - 1, bits);
        first[idx].home = Some(seeds[k - 1]);
        first[idx].away = seeds.get(size - k).copied();
    }
    Ok(assemble(first, total_rounds))
}

/// Pure-knockout bracket: `seeds` is the seed order (best first). Uses standard seeding, so
/// seed 1 meets the weakest opponent, the top two seeds sit on opposite halves and byes (when
/// the count is not a power of two) go to the best seeds.
pub fn build_seeded_knockout(seeds: &[EntryId]) -> Result<Bracket, EngineError> {
    let mut seen = HashSet::new();
    if let Some(dup) = seeds.iter().find(|e| !seen.insert(**e)) {
        return Err(EngineError::DuplicateEntry(*dup));
    }
    if seeds.len() < 2 {
        return Err(EngineError::NotEnoughQualifiers);
    }
    let size = seeds.len().next_power_of_two();
    let order = standard_order(size);
    let first = order
        .chunks(2)
        .map(|pair| {
            let mut slot = empty_slot(1);
            slot.home = seeds.get(pair[0] - 1).copied();
            slot.away = seeds.get(pair[1] - 1).copied();
            slot
        })
        .collect();
    Ok(assemble(first, size.trailing_zeros()))
}

/// Seed numbers (1-based) in first-round slot order: 1 v size, then recursively spread.
fn standard_order(size: usize) -> Vec<usize> {
    let mut order = vec![1];
    while order.len() < size {
        let total = order.len() * 2 + 1;
        order = order.iter().flat_map(|s| [*s, total - s]).collect();
    }
    order
}

/// Adds the empty later rounds, numbers every slot, links winners downstream and settles byes.
fn assemble(first: Vec<BracketSlot>, total_rounds: u32) -> Bracket {
    let size = first.len() * 2;
    let mut rounds = vec![first];
    for r in 2..=total_rounds {
        rounds.push(vec![empty_slot(r); size >> r]);
    }
    for (r, round) in rounds.iter_mut().enumerate() {
        for (s, slot) in round.iter_mut().enumerate() {
            slot.round = r as u32 + 1;
            slot.slot = s as u32 + 1;
            slot.next = next_of(slot.round, slot.slot, total_rounds);
        }
    }
    let mut bracket = Bracket { rounds };
    advance_byes(&mut bracket);
    bracket
}

/// Records `winner` of a ready match and places it in the downstream slot.
/// Re-reporting the same winner is a no-op; the winner can be corrected
/// until the next match has a winner.
pub fn advance(
    bracket: &mut Bracket,
    round: u32,
    slot: u32,
    winner: EntryId,
) -> Result<(), EngineError> {
    let m = bracket
        .get(round, slot)
        .ok_or(EngineError::MatchNotFound { round, slot })?;
    let (Some(home), Some(away)) = (m.home, m.away) else {
        return Err(EngineError::MatchNotReady { round, slot });
    };
    if winner != home && winner != away {
        return Err(EngineError::NotAParticipant(winner));
    }
    if m.winner == Some(winner) {
        return Ok(());
    }
    let next = m.next;
    let locked = m.winner.is_some()
        && next.is_some_and(|(r, s, _)| bracket.get(r, s).is_some_and(|n| n.winner.is_some()));
    if locked {
        return Err(EngineError::WinnerLocked { round, slot });
    }
    set_winner(bracket, round, slot, winner);
    Ok(())
}

/// The champion once the final has a winner.
pub fn is_complete(bracket: &Bracket) -> Option<EntryId> {
    bracket.rounds.last()?.first()?.winner
}

/// The two semi-final losers once both semi-finals have a winner; `None` for a bracket
/// without semi-finals or while one is still open.
pub fn third_place_from(bracket: &Bracket) -> Option<(EntryId, EntryId)> {
    let semis = bracket.rounds.get(bracket.rounds.len().checked_sub(2)?)?;
    let mut losers = semis.iter().map(loser_of);
    let (a, b) = (losers.next()??, losers.next()??);
    Some((a, b))
}

fn loser_of(slot: &BracketSlot) -> Option<EntryId> {
    let winner = slot.winner?;
    let (home, away) = (slot.home?, slot.away?);
    Some(if winner == home { away } else { home })
}

fn set_winner(bracket: &mut Bracket, round: u32, slot: u32, winner: EntryId) {
    let Some(m) = bracket.get_mut(round, slot) else {
        return;
    };
    m.winner = Some(winner);
    let Some((r, s, side)) = m.next else { return };
    if let Some(n) = bracket.get_mut(r, s) {
        match side {
            Side::Home => n.home = Some(winner),
            Side::Away => n.away = Some(winner),
        }
    }
}

fn advance_byes(bracket: &mut Bracket) {
    let byes: Vec<(u32, EntryId)> = bracket.rounds[0]
        .iter()
        .filter_map(|s| match (s.home, s.away) {
            (Some(w), None) | (None, Some(w)) => Some((s.slot, w)),
            _ => None,
        })
        .collect();
    for (slot, winner) in byes {
        set_winner(bracket, 1, slot, winner);
    }
}

fn empty_slot(round: u32) -> BracketSlot {
    BracketSlot {
        round,
        slot: 0,
        home: None,
        away: None,
        winner: None,
        next: None,
    }
}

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

fn reverse_bits(value: usize, bits: u32) -> usize {
    (0..bits).fold(0, |acc, b| acc | (((value >> b) & 1) << (bits - 1 - b)))
}

fn validate(qualifiers: &[GroupQualifier]) -> Result<(), EngineError> {
    if qualifiers.iter().any(|q| q.position == 0) {
        return Err(EngineError::InvalidPosition);
    }
    let mut seen = HashSet::new();
    if let Some(dup) = qualifiers.iter().find(|q| !seen.insert(q.entry)) {
        return Err(EngineError::DuplicateEntry(dup.entry));
    }
    if qualifiers.len() < 2 {
        return Err(EngineError::NotEnoughQualifiers);
    }
    Ok(())
}

/// Seed list, best first: position-major; odd positions follow group order,
/// even positions use the reversed partner-swapped order so seed `k` meets
/// seed `size + 1 - k` from the partner group.
fn seed_order(qualifiers: &[GroupQualifier]) -> Vec<EntryId> {
    let mut groups: Vec<char> = qualifiers.iter().map(|q| q.group).collect();
    groups.sort();
    groups.dedup();
    let mut swapped = groups.clone();
    for pair in swapped.chunks_mut(2) {
        pair.reverse();
    }
    swapped.reverse();
    let max_pos = qualifiers.iter().map(|q| q.position).max().unwrap_or(0);
    let mut seeds = Vec::with_capacity(qualifiers.len());
    for position in 1..=max_pos {
        let order = if position % 2 == 1 { &groups } else { &swapped };
        for g in order {
            let found = qualifiers
                .iter()
                .find(|q| q.group == *g && q.position == position);
            seeds.extend(found.map(|q| q.entry));
        }
    }
    seeds
}
