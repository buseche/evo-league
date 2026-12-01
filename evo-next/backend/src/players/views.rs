use serde::Serialize;

use super::repo::{ProfileRow, SummaryRow};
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
