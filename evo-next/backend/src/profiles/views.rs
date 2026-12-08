//! Response shapes. `PublicProfile` is the only thing the member-visible player page returns:
//! adding a field to it is a privacy decision (see tests/profiles_public.rs).
use serde::Serialize;

use super::stats::StatLine;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SixProfileView {
    pub name: String,
    pub points: i64,
    pub rating: i64,
    pub season: StatLine,
    pub total: StatLine,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TournamentRecord {
    pub entered: i64,
    pub played: i64,
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicProfile {
    pub id: i64,
    pub name: String,
    pub six_profiles: Vec<SixProfileView>,
    pub tournament_record: TournamentRecord,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TeamPick {
    pub index: i64,
    pub name: String,
    pub abbr: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MedalView {
    pub season: i64,
    pub position: i64,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AwardView {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub image: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TitleView {
    pub tournament_id: i64,
    pub name: String,
    pub position: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trophies {
    pub season_medals: Vec<MedalView>,
    pub tournament_titles: Vec<TitleView>,
    pub awards: Vec<AwardView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SanctionView {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub reason: String,
    pub expires_at: Option<String>,
    pub forum_link: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerProfile {
    pub id: i64,
    pub name: String,
    pub alias: String,
    pub message: String,
    pub nationality: String,
    pub country: String,
    pub fav_teams: [Option<TeamPick>; 2],
    pub avatar_url: Option<String>,
    /// Owner-only: never add this to PublicProfile or any other member-visible shape.
    pub serial: Option<String>,
    pub six_profiles: Vec<SixProfileView>,
    pub tournament_record: TournamentRecord,
    pub trophies: Trophies,
    pub sanction: Option<SanctionView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvatarState {
    pub avatar_url: Option<String>,
}

/// The etag in the query string busts browser caches when the image changes.
pub fn avatar_url(etag: Option<&str>) -> Option<String> {
    etag.map(|e| format!("/api/me/avatar?v={e}"))
}
