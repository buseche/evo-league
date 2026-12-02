//! Group draw with snake distribution.

use std::collections::HashSet;

use super::error::EngineError;
use super::rng::SplitMix64;
use super::EntryId;

const MAX_GROUPS: usize = 26;

/// How entries are ordered before the snake distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawMode {
    /// Shuffle with the injected seed first.
    Random,
    /// Input order is seed order (first = best); the seed value is ignored.
    Seeded,
}

/// One drawn group; `label` runs `'A'..='Z'`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub label: char,
    pub entries: Vec<EntryId>,
}

/// Distributes `entries` over `num_groups` groups in snake order
/// (A,B,C,C,B,A,...), so sizes differ by at most one and, in seeded mode,
/// the top seeds land in different groups. Every group gets >= 2 entries.
pub fn draw_groups(
    entries: &[EntryId],
    num_groups: usize,
    mode: DrawMode,
    seed: u64,
) -> Result<Vec<Group>, EngineError> {
    if num_groups == 0 {
        return Err(EngineError::NoGroups);
    }
    if num_groups > MAX_GROUPS {
        return Err(EngineError::TooManyGroups(num_groups));
    }
    ensure_unique(entries)?;
    if num_groups * 2 > entries.len() {
        return Err(EngineError::GroupsTooSmall {
            entries: entries.len(),
            groups: num_groups,
        });
    }
    let ordered = order_entries(entries, mode, seed)?;
    Ok(snake(&ordered, num_groups))
}

/// Seed order for the draw: input order when seeded, a seeded shuffle when random.
pub fn order_entries(
    entries: &[EntryId],
    mode: DrawMode,
    seed: u64,
) -> Result<Vec<EntryId>, EngineError> {
    ensure_unique(entries)?;
    let mut ordered = entries.to_vec();
    if mode == DrawMode::Random {
        SplitMix64::new(seed).shuffle(&mut ordered);
    }
    Ok(ordered)
}

fn ensure_unique(entries: &[EntryId]) -> Result<(), EngineError> {
    let mut seen = HashSet::new();
    match entries.iter().find(|e| !seen.insert(**e)) {
        Some(dup) => Err(EngineError::DuplicateEntry(*dup)),
        None => Ok(()),
    }
}

fn snake(ordered: &[EntryId], num_groups: usize) -> Vec<Group> {
    let mut groups: Vec<Group> = (0..num_groups)
        .map(|i| Group {
            label: (b'A' + i as u8) as char,
            entries: Vec::new(),
        })
        .collect();
    for (i, entry) in ordered.iter().enumerate() {
        let (row, col) = (i / num_groups, i % num_groups);
        let idx = if row % 2 == 0 {
            col
        } else {
            num_groups - 1 - col
        };
        groups[idx].entries.push(*entry);
    }
    groups
}
