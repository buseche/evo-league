//! Wire shapes (camelCase) and their conversions from DB rows / engine output.
use std::collections::BTreeMap;

use serde::Serialize;

use super::engine::StandingRow;
use super::rows::{EntryRow, MatchRow, MyTournamentRow, PlayerHit, TournamentRow};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TournamentView {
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

impl From<TournamentRow> for TournamentView {
    fn from(r: TournamentRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            status: r.status,
            num_groups: r.num_groups,
            qualifiers_per_group: r.qualifiers_per_group,
            group_legs: r.group_legs,
            starts_at: r.starts_at,
            entry_count: r.entry_count,
            patch_id: r.patch_id,
            patch_name: r.patch_name,
            final_format: r.final_format,
            knockout_legs: r.knockout_legs,
            final_legs: r.final_legs,
            final_league_legs: r.final_league_legs,
            third_place: r.third_place,
            group_stage: r.group_stage,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub id: i64,
    pub player_id: i64,
    pub player_name: String,
    pub group_label: Option<String>,
    pub seed: Option<i64>,
    pub team_index: Option<i64>,
    pub team_name: Option<String>,
    /// Set when the entry's team has an emblem; the image is at /api/patches/{patchId}/teams/{teamIndex}/emblem.
    pub emblem_version: Option<String>,
}

impl From<EntryRow> for EntryView {
    fn from(r: EntryRow) -> Self {
        Self {
            id: r.id,
            player_id: r.player_id,
            player_name: r.player_name,
            group_label: r.group_label.filter(|g| !g.is_empty()),
            seed: r.seed,
            team_index: r.team_index,
            team_name: r.team_name,
            emblem_version: r.emblem_version,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchView {
    pub id: i64,
    pub stage: String,
    pub group_label: Option<String>,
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

impl From<MatchRow> for MatchView {
    fn from(r: MatchRow) -> Self {
        Self {
            id: r.id,
            stage: r.stage,
            // Knockout rows store '' so the unique slot key works; the API exposes null.
            group_label: Some(r.group_label).filter(|g| !g.is_empty()),
            round: r.round,
            slot: r.slot,
            leg: r.leg,
            home_entry_id: r.home_entry_id,
            away_entry_id: r.away_entry_id,
            home_score: r.home_score,
            away_score: r.away_score,
            winner_entry_id: r.winner_entry_id,
            status: r.status,
            source: r.source,
            played_at: r.played_at,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StandingView {
    pub entry_id: i64,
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

impl From<StandingRow> for StandingView {
    fn from(r: StandingRow) -> Self {
        Self {
            entry_id: r.entry,
            played: r.played,
            won: r.won,
            drawn: r.drawn,
            lost: r.lost,
            gf: r.gf,
            ga: r.ga,
            gd: r.gd,
            points: r.points,
            position: r.position,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetailView {
    pub tournament: TournamentView,
    pub entries: Vec<EntryView>,
    pub matches: Vec<MatchView>,
    pub standings: BTreeMap<String, Vec<StandingView>>,
    pub champion: Option<i64>,
    pub final_standings: Vec<StandingView>,
    pub ties: Vec<TieView>,
    pub third_place: Option<TieView>,
    pub podium: Option<PodiumView>,
}

/// A knockout tie: the sides of leg 1, the goals summed over played legs and every leg row.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TieView {
    pub round: i64,
    pub slot: i64,
    pub home_entry_id: Option<i64>,
    pub away_entry_id: Option<i64>,
    pub home_aggregate: Option<i64>,
    pub away_aggregate: Option<i64>,
    pub winner_entry_id: Option<i64>,
    pub legs: Vec<MatchView>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PodiumView {
    pub first: Option<i64>,
    pub second: Option<i64>,
    pub third: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MyTournamentView {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub group_label: Option<String>,
    pub my_entry_id: i64,
}

impl From<MyTournamentRow> for MyTournamentView {
    fn from(r: MyTournamentRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            status: r.status,
            group_label: r.group_label.filter(|g| !g.is_empty()),
            my_entry_id: r.my_entry_id,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct PlayerHitView {
    pub id: i64,
    pub name: String,
}

impl From<PlayerHit> for PlayerHitView {
    fn from(r: PlayerHit) -> Self {
        Self {
            id: r.id,
            name: r.name,
        }
    }
}
