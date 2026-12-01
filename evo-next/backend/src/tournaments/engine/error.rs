//! Error type shared by every engine module.

use thiserror::Error;

use super::EntryId;

/// Everything the pure tournament engine can reject.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EngineError {
    #[error("at least one group is required")]
    NoGroups,
    #[error("at most 26 groups are supported (got {0})")]
    TooManyGroups(usize),
    #[error("{groups} groups need at least {} entries (got {entries})", groups * 2)]
    GroupsTooSmall { entries: usize, groups: usize },
    #[error("duplicate entry {0}")]
    DuplicateEntry(EntryId),
    #[error("unknown entry {0}")]
    UnknownEntry(EntryId),
    #[error("a result cannot have the same entry on both sides ({0})")]
    SelfMatch(EntryId),
    #[error("a knockout needs at least two distinct qualifiers")]
    NotEnoughQualifiers,
    #[error("qualifier positions start at 1")]
    InvalidPosition,
    #[error("bracket match {round}/{slot} does not exist")]
    MatchNotFound { round: u32, slot: u32 },
    #[error("bracket match {round}/{slot} does not have both participants yet")]
    MatchNotReady { round: u32, slot: u32 },
    #[error("entry {0} does not play in this match")]
    NotAParticipant(EntryId),
    #[error("winner of {round}/{slot} cannot change: the next match is already decided")]
    WinnerLocked { round: u32, slot: u32 },
}
