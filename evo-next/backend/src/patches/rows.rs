//! Row shapes of the evo_patch* tables; numeric columns are CAST to SIGNED in the queries so
//! they decode as i64 whatever their MySQL type.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PatchRow {
    pub id: i64,
    pub name: String,
    pub six_patch_hash: Option<String>,
    pub imported_at: String,
    pub team_count: i64,
    pub player_count: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TeamRow {
    pub team_index: i64,
    pub name: String,
    pub abbr: String,
    pub kind: String,
    pub renamed: i64,
    pub emblem_etag: Option<String>,
}

/// A manual rename that a re-import must not overwrite.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RenamedTeam {
    pub team_index: i64,
    pub name: String,
    pub abbr: String,
}
