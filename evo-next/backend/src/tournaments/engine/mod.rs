//! Pure, deterministic tournament engine: group draw, round-robin fixtures,
//! standings and knockout bracket. No I/O, no async, no database.
//!
//! Randomness is injected as a `u64` seed so results are reproducible.

mod bracket;
mod draw;
mod error;
mod fixtures;
mod format;
mod rng;
mod standings;
mod tie;

#[cfg(test)]
mod bracket_tests;
#[cfg(test)]
mod draw_tests;
#[cfg(test)]
mod fixtures_tests;
#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod seeded_bracket_tests;
#[cfg(test)]
mod standings_tests;
#[cfg(test)]
mod third_place_tests;
#[cfg(test)]
mod tie_tests;

/// Identifier of a tournament entry (a player or a player+team pairing).
pub type EntryId = i64;

pub use bracket::{
    advance, build_knockout, build_seeded_knockout, is_complete, third_place_from, Bracket,
    BracketSlot, GroupQualifier, Side,
};
pub use draw::{draw_groups, order_entries, DrawMode, Group};
pub use error::EngineError;
pub use fixtures::{round_robin, Fixture};
pub use format::{FinalPhase, FormatError, Phase1, TournamentFormat};
pub use standings::{compute_standings, PlayedResult, StandingRow};
pub use tie::{resolve_tie, LegScore};
