//! Wire shapes (camelCase) for the patch endpoints.
use serde::Serialize;

use super::option_file::{ParsedTeam, TeamKind};
use super::rows::{PatchRow, TeamRow};

pub const PREVIEW_TEAM_LIMIT: usize = 200;

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatchView {
    pub id: i64,
    pub name: String,
    pub six_patch_hash: Option<String>,
    pub imported_at: String,
    pub team_count: i64,
    pub player_count: i64,
}

impl From<PatchRow> for PatchView {
    fn from(r: PatchRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            six_patch_hash: r.six_patch_hash,
            imported_at: r.imported_at,
            team_count: r.team_count,
            player_count: r.player_count,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct TeamView {
    pub index: i64,
    pub name: String,
    pub abbr: String,
    pub kind: String,
    pub renamed: bool,
    #[serde(rename = "hasEmblem")]
    pub has_emblem: bool,
    /// Content hash, appended to the image URL so browsers refetch a replaced emblem.
    #[serde(rename = "emblemVersion")]
    pub emblem_version: Option<String>,
}

impl From<TeamRow> for TeamView {
    fn from(r: TeamRow) -> Self {
        Self {
            index: r.team_index,
            name: r.name,
            abbr: r.abbr,
            kind: r.kind,
            renamed: r.renamed != 0,
            has_emblem: r.emblem_etag.is_some(),
            emblem_version: r.emblem_etag,
        }
    }
}

pub fn kind_str(kind: TeamKind) -> &'static str {
    match kind {
        TeamKind::Club => "club",
        TeamKind::National => "national",
    }
}

impl From<&ParsedTeam> for TeamView {
    fn from(t: &ParsedTeam) -> Self {
        Self {
            index: i64::from(t.index),
            name: t.name.clone(),
            abbr: t.abbr.clone(),
            kind: kind_str(t.kind).to_string(),
            renamed: false,
            has_emblem: false,
            emblem_version: None,
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreviewView {
    pub format: String,
    pub team_count: usize,
    pub player_count: usize,
    pub teams: Vec<TeamView>,
    pub warnings: Vec<String>,
}
