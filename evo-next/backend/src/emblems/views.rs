//! Wire shapes (camelCase) for the emblem endpoints.
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CandidateView {
    pub name: String,
    pub source_page_url: String,
    /// Remote 700 px asset, only for the admin's review table; the stored copy is what is served.
    pub preview_url: String,
    pub score: f32,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProposalView {
    pub team_index: i64,
    pub name: String,
    pub abbr: String,
    pub kind: String,
    pub candidates: Vec<CandidateView>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportResultView {
    pub team_index: i64,
    pub stored: bool,
    /// Fixed machine-readable code, never an internal message.
    pub reason: Option<&'static str>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummaryView {
    pub stored: usize,
    pub failed: usize,
    pub results: Vec<ImportResultView>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EmblemMeta {
    pub content_type: String,
    pub etag: String,
}
