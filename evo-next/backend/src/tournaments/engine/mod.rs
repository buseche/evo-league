//! Pure, deterministic tournament engine: group draw, round-robin fixtures,
//! standings and knockout bracket. No I/O, no async, no database.
//!
//! Randomness is injected as a `u64` seed so results are reproducible.

mod bracket;
mod draw;
mod error;
mod fixtures;
mod rng;
mod standings;

#[cfg(test)]
mod bracket_tests;
#[cfg(test)]
mod draw_tests;
#[cfg(test)]
mod fixtures_tests;
#[cfg(test)]
mod standings_tests;

/// Identifier of a tournament entry (a player or a player+team pairing).
pub type EntryId = i64;

pub use bracket::{
    advance, build_knockout, is_complete, Bracket, BracketSlot, GroupQualifier, Side,
};
pub use draw::{draw_groups, DrawMode, Group};
pub use error::EngineError;
pub use fixtures::{round_robin, Fixture};
pub use standings::{compute_standings, PlayedResult, StandingRow};
