use serde::Serialize;

use super::repo::{ProfileRow, SettingsRow, SummaryRow};
use super::service::MatchResult;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    pub id: i64,
    pub name: String,
    pub rating: i64,
    pub points: i64,
    pub rank: i64,
    pub disconnects: i64,
    pub seconds_played: i64,
}

impl From<ProfileRow> for ProfileView {
    fn from(r: ProfileRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            rating: r.rating,
            points: r.points,
            rank: r.rank,
            disconnects: r.disconnects,
            seconds_played: r.seconds_played,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchItem {
    pub id: i64,
    pub played_at: String,
    pub lobby_name: String,
    pub minutes: i64,
    pub my_profile_id: i64,
    pub my_profile_name: String,
    pub is_home: bool,
    pub home_score: i64,
    pub away_score: i64,
    pub result: MatchResult,
    pub points_diff: i64,
    pub rating_diff: i64,
    pub home_players: Vec<String>,
    pub away_players: Vec<String>,
    pub home_team: Option<String>,
    pub away_team: Option<String>,
    pub settings: Option<SettingsView>,
}

/// Raw Sixserver values; the UI owns the labels.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub duration_seconds: i64,
    pub match_time: i64,
    pub time_limit: i64,
    pub pauses: i64,
    pub condition: i64,
    pub injuries: i64,
    pub max_substitutions: i64,
    pub extra_time: i64,
    pub penalties: i64,
    pub time_of_day: i64,
    pub season: i64,
    pub weather: i64,
}

impl From<SettingsRow> for SettingsView {
    fn from(r: SettingsRow) -> Self {
        Self {
            duration_seconds: r.duration_seconds,
            match_time: r.match_time,
            time_limit: r.time_limit,
            pauses: r.pauses,
            condition: r.condition,
            injuries: r.injuries,
            max_substitutions: r.max_substitutions,
            extra_time: r.match_type_ex,
            penalties: r.match_type_pk,
            time_of_day: r.time_setting,
            season: r.season,
            weather: r.weather,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchPage {
    pub items: Vec<MatchItem>,
    pub next_cursor: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryView {
    pub played: i64,
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
    pub goals_for: i64,
    pub goals_against: i64,
}

impl From<SummaryRow> for SummaryView {
    fn from(r: SummaryRow) -> Self {
        Self {
            played: r.played,
            won: r.won,
            drawn: r.drawn,
            lost: r.lost,
            goals_for: r.goals_for,
            goals_against: r.goals_against,
        }
    }
}
