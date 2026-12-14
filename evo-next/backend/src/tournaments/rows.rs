//! Row shapes read from the evo_tournament* tables. Numeric columns are CAST to SIGNED and enums
//! to CHAR in the queries so every column decodes as i64/String regardless of its MySQL type.
use super::engine::FinalPhase;
use crate::error::AppError;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TournamentRow {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub num_groups: i64,
    pub qualifiers_per_group: i64,
    pub group_legs: i64,
    pub starts_at: Option<String>,
    pub entry_count: i64,
    pub patch_id: Option<i64>,
    pub patch_name: Option<String>,
    pub final_format: String,
    pub knockout_legs: i64,
    pub final_legs: i64,
    pub final_league_legs: i64,
    pub third_place: bool,
    pub group_stage: bool,
}

impl TournamentRow {
    /// Final-phase configuration as stored; an unknown kind means corrupt data.
    pub fn final_phase(&self) -> Result<FinalPhase, AppError> {
        let legs = |v: i64| u8::try_from(v).unwrap_or(0);
        FinalPhase::from_columns(
            &self.final_format,
            legs(self.knockout_legs),
            legs(self.final_legs),
            legs(self.final_league_legs),
            self.third_place,
        )
        .ok_or_else(|| AppError::Internal("unknown final format".into()))
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EntryRow {
    pub id: i64,
    pub player_id: i64,
    pub player_name: String,
    pub group_label: Option<String>,
    pub seed: Option<i64>,
    pub team_index: Option<i64>,
    pub team_name: Option<String>,
    pub emblem_version: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MatchRow {
    pub id: i64,
    pub stage: String,
    pub group_label: String,
    pub round: i64,
    pub slot: i64,
    pub leg: i64,
    pub home_entry_id: Option<i64>,
    pub away_entry_id: Option<i64>,
    pub home_score: Option<i64>,
    pub away_score: Option<i64>,
    pub winner_entry_id: Option<i64>,
    pub status: String,
    pub source: Option<String>,
    pub played_at: Option<String>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MyTournamentRow {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub group_label: Option<String>,
    pub my_entry_id: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlayerHit {
    pub id: i64,
    pub name: String,
}

/// Persisted lifecycle of a tournament; mirrors the `status` ENUM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Groups,
    FinalLeague,
    Knockout,
    Finished,
}

impl Status {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "draft" => Some(Self::Draft),
            "groups" => Some(Self::Groups),
            "final_league" => Some(Self::FinalLeague),
            "knockout" => Some(Self::Knockout),
            "finished" => Some(Self::Finished),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Groups => "groups",
            Self::FinalLeague => "final_league",
            Self::Knockout => "knockout",
            Self::Finished => "finished",
        }
    }
}
