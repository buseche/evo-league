//! Emblem use cases. Nothing is stored without an admin-confirmed page URL that exists in the
//! index, and every stored byte passed the size cap and PNG check.
use std::sync::Arc;

use sqlx::MySqlPool;

use super::index::{EntryKind, IndexEntry, IndexError, TeamIndex};
use super::input::{is_valid_png, ValidItem, MAX_EMBLEM_BYTES};
use super::matching::{normalize, score_team, MIN_SCORE};
use super::url::AllowedUrl;
use super::views::{CandidateView, EmblemMeta, ImportResultView, ImportSummaryView, ProposalView};
use super::{repo, EmblemRuntime};
use crate::audit;
use crate::branding::input::etag_of;
use crate::error::AppError;
use crate::patches::repo as patch_repo;
use crate::patches::rows::TeamRow;

const MAX_CANDIDATES: usize = 3;

fn source_unavailable() -> AppError {
    AppError::BadGateway("the emblem source is not available right now".into())
}

impl From<IndexError> for AppError {
    fn from(_: IndexError) -> Self {
        source_unavailable()
    }
}

async fn require_patch(pool: &MySqlPool, patch_id: i64) -> Result<(), AppError> {
    let mut conn = pool.acquire().await?;
    if patch_repo::find_patch(&mut conn, patch_id).await?.is_none() {
        return Err(AppError::NotFound("patch not found".into()));
    }
    Ok(())
}

fn candidates_for(team: &TeamRow, index: &TeamIndex) -> Vec<CandidateView> {
    let national = team.kind == "national";
    let kind = if national {
        EntryKind::National
    } else {
        EntryKind::Club
    };
    let tokens = normalize(&team.name, national);
    let mut scored: Vec<(f32, &IndexEntry)> = index
        .entries
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| (score_team(&tokens, &team.abbr, &e.tokens), e))
        .filter(|(s, _)| *s >= MIN_SCORE)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored
        .into_iter()
        .take(MAX_CANDIDATES)
        .map(|(score, e)| CandidateView {
            name: e.name.clone(),
            source_page_url: e.source_url.clone(),
            preview_url: e.asset_url.clone(),
            score: (score * 100.0).round() / 100.0,
        })
        .collect()
}

/// Teams that already have an emblem are skipped: removing one is how an admin re-imports it.
pub async fn proposals(
    pool: &MySqlPool,
    rt: &EmblemRuntime,
    patch_id: i64,
) -> Result<Vec<ProposalView>, AppError> {
    require_patch(pool, patch_id).await?;
    let teams = {
        let mut conn = pool.acquire().await?;
        patch_repo::list_teams(&mut conn, patch_id).await?
    };
    let index = rt.index.get(rt.fetcher.as_ref()).await?;
    Ok(teams
        .iter()
        .filter(|t| t.emblem_etag.is_none())
        .map(|t| ProposalView {
            team_index: t.team_index,
            name: t.name.clone(),
            abbr: t.abbr.clone(),
            kind: t.kind.clone(),
            candidates: candidates_for(t, &index),
        })
        .collect())
}

fn failed(team_index: i64, reason: &'static str) -> ImportResultView {
    ImportResultView {
        team_index,
        stored: false,
        reason: Some(reason),
    }
}

async fn import_one(
    pool: &MySqlPool,
    rt: &EmblemRuntime,
    index: &Arc<TeamIndex>,
    patch_id: i64,
    item: &ValidItem,
) -> Result<ImportResultView, AppError> {
    let idx = item.team_index;
    let mut conn = pool.acquire().await?;
    if patch_repo::find_team(&mut conn, patch_id, idx)
        .await?
        .is_none()
    {
        return Ok(failed(idx, "team_not_found"));
    }
    drop(conn);
    // The URL to fetch comes from our index, never from the request: the client only picks.
    let Some(entry) = index.find_by_page(&item.source_page_url) else {
        return Ok(failed(idx, "not_in_catalogue"));
    };
    let Ok(asset) = AllowedUrl::parse(&entry.asset_url) else {
        return Ok(failed(idx, "download_failed"));
    };
    let bytes = match rt.fetcher.get(&asset, MAX_EMBLEM_BYTES).await {
        Ok(b) => b,
        Err(super::fetch::FetchError::TooLarge) => return Ok(failed(idx, "too_large")),
        Err(_) => return Ok(failed(idx, "download_failed")),
    };
    if !is_valid_png(&bytes) {
        return Ok(failed(idx, "not_png"));
    }
    repo::upsert(
        pool,
        patch_id,
        idx,
        &bytes,
        &etag_of(&bytes),
        &entry.source_url,
    )
    .await
    .map_err(|e| AppError::Internal(format!("storing an emblem failed: {e}")))?;
    Ok(ImportResultView {
        team_index: idx,
        stored: true,
        reason: None,
    })
}

pub async fn import(
    pool: &MySqlPool,
    rt: &EmblemRuntime,
    actor: i32,
    patch_id: i64,
    items: Vec<ValidItem>,
) -> Result<ImportSummaryView, AppError> {
    require_patch(pool, patch_id).await?;
    let index = rt.index.get(rt.fetcher.as_ref()).await?;
    let mut results = Vec::with_capacity(items.len());
    for (n, item) in items.iter().enumerate() {
        if n > 0 && !rt.pause.is_zero() {
            tokio::time::sleep(rt.pause).await;
        }
        results.push(import_one(pool, rt, &index, patch_id, item).await?);
    }
    let stored = results.iter().filter(|r| r.stored).count();
    let summary = ImportSummaryView {
        stored,
        failed: results.len() - stored,
        results,
    };
    let details = format!(
        "patch={patch_id} stored={} failed={}",
        summary.stored, summary.failed
    );
    audit_best_effort(pool, actor, "patch.emblems_import", &details).await;
    Ok(summary)
}

pub async fn delete(
    pool: &MySqlPool,
    actor: i32,
    patch_id: i64,
    index: i64,
) -> Result<(), AppError> {
    if !repo::delete(pool, patch_id, index).await? {
        return Err(AppError::NotFound("emblem not found".into()));
    }
    let details = format!("patch={patch_id} team={index}");
    audit_best_effort(pool, actor, "patch.emblem_delete", &details).await;
    Ok(())
}

/// The change already happened; a failed audit write must not turn it into an error reply.
async fn audit_best_effort(pool: &MySqlPool, actor: i32, action: &str, details: &str) {
    if let Err(e) = audit::record(pool, Some(actor), action, None, Some(details)).await {
        tracing::warn!(error = %e, action, "failed to audit emblem change");
    }
}

pub struct Emblem {
    pub meta: EmblemMeta,
    pub data: Vec<u8>,
}

pub async fn meta(pool: &MySqlPool, patch_id: i64, index: i64) -> Result<EmblemMeta, AppError> {
    repo::find_meta(pool, patch_id, index)
        .await?
        .ok_or_else(|| AppError::NotFound("emblem not found".into()))
}

pub async fn bytes(
    pool: &MySqlPool,
    patch_id: i64,
    index: i64,
    meta: EmblemMeta,
) -> Result<Emblem, AppError> {
    let data = repo::find_data(pool, patch_id, index)
        .await?
        .ok_or_else(|| AppError::NotFound("emblem not found".into()))?;
    Ok(Emblem { meta, data })
}
