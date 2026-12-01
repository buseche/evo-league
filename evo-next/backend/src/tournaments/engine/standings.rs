//! League table with head-to-head tiebreaks.

use std::collections::{BTreeMap, BTreeSet};

use super::error::EngineError;
use super::EntryId;

/// A finished match between two entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayedResult {
    pub home: EntryId,
    pub away: EntryId,
    pub home_score: u32,
    pub away_score: u32,
}

/// One table line; `position` is 1-based and unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingRow {
    pub entry: EntryId,
    pub played: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    pub gf: u32,
    pub ga: u32,
    pub gd: i32,
    pub points: u32,
    pub position: u32,
}

#[derive(Default, Clone, Copy)]
struct Mini {
    points: u32,
    gf: u32,
    ga: u32,
}

impl Mini {
    fn add(&mut self, scored: u32, conceded: u32) {
        self.gf += scored;
        self.ga += conceded;
        self.points += points_for(scored, conceded);
    }

    fn gd(&self) -> i32 {
        self.gf as i32 - self.ga as i32
    }
}

fn points_for(scored: u32, conceded: u32) -> u32 {
    match scored.cmp(&conceded) {
        std::cmp::Ordering::Greater => 3,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 0,
    }
}

/// Builds the table: points (3/1/0), then among entries level on points a
/// head-to-head mini-table (points, goal difference, goals for) over their
/// mutual matches only, then overall goal difference, overall goals for and
/// finally the lowest `EntryId`. The mini-table is computed once per tied
/// block (not re-applied recursively), which is deterministic for any size.
/// Results naming entries outside `entries` are rejected.
pub fn compute_standings(
    entries: &[EntryId],
    results: &[PlayedResult],
) -> Result<Vec<StandingRow>, EngineError> {
    let mut rows = tally(entries, results)?;
    rows.sort_by(|a, b| b.points.cmp(&a.points).then(a.entry.cmp(&b.entry)));
    let mut ordered = Vec::with_capacity(rows.len());
    let mut start = 0;
    while start < rows.len() {
        let end = rows[start..]
            .iter()
            .position(|r| r.points != rows[start].points)
            .map_or(rows.len(), |n| start + n);
        let mut block = rows[start..end].to_vec();
        if block.len() > 1 {
            break_ties(&mut block, results);
        }
        ordered.extend(block);
        start = end;
    }
    for (i, row) in ordered.iter_mut().enumerate() {
        row.position = i as u32 + 1;
    }
    Ok(ordered)
}

fn tally(entries: &[EntryId], results: &[PlayedResult]) -> Result<Vec<StandingRow>, EngineError> {
    let mut map: BTreeMap<EntryId, StandingRow> = BTreeMap::new();
    for &entry in entries {
        let row = StandingRow {
            entry,
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
            gf: 0,
            ga: 0,
            gd: 0,
            points: 0,
            position: 0,
        };
        if map.insert(entry, row).is_some() {
            return Err(EngineError::DuplicateEntry(entry));
        }
    }
    for r in results {
        if r.home == r.away {
            return Err(EngineError::SelfMatch(r.home));
        }
        for (who, scored, conceded) in [
            (r.home, r.home_score, r.away_score),
            (r.away, r.away_score, r.home_score),
        ] {
            let row = map.get_mut(&who).ok_or(EngineError::UnknownEntry(who))?;
            row.played += 1;
            row.gf += scored;
            row.ga += conceded;
            row.points += points_for(scored, conceded);
            match scored.cmp(&conceded) {
                std::cmp::Ordering::Greater => row.won += 1,
                std::cmp::Ordering::Equal => row.drawn += 1,
                std::cmp::Ordering::Less => row.lost += 1,
            }
            row.gd = row.gf as i32 - row.ga as i32;
        }
    }
    Ok(map.into_values().collect())
}

fn break_ties(block: &mut [StandingRow], results: &[PlayedResult]) {
    let members: BTreeSet<EntryId> = block.iter().map(|r| r.entry).collect();
    let mut mini: BTreeMap<EntryId, Mini> = BTreeMap::new();
    for r in results {
        if members.contains(&r.home) && members.contains(&r.away) {
            mini.entry(r.home)
                .or_default()
                .add(r.home_score, r.away_score);
            mini.entry(r.away)
                .or_default()
                .add(r.away_score, r.home_score);
        }
    }
    let key = |r: &StandingRow| {
        let m = mini.get(&r.entry).copied().unwrap_or_default();
        (
            std::cmp::Reverse(m.points),
            std::cmp::Reverse(m.gd()),
            std::cmp::Reverse(m.gf),
            std::cmp::Reverse(r.gd),
            std::cmp::Reverse(r.gf),
            r.entry,
        )
    };
    block.sort_by_key(key);
}
