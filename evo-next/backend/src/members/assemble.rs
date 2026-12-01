//! Turns raw member rows into API views: one batched query each for live bans and effective
//! roles, so a page never costs more than a fixed number of round trips.
use std::collections::HashMap;

use sqlx::MySqlPool;

use super::repo::{self, BanRow, MemberRow};
use super::views::{
    clean_mail, derive_status, non_empty, optional_iso, BanView, MemberView, Status,
};
use crate::access::service::effective_for;
use crate::error::AppError;

pub fn status_of(m: &MemberRow) -> Status {
    derive_status(m.banned > 0, m.rejected == 1, m.approved.as_deref())
}

fn ban_view(b: &BanRow) -> BanView {
    BanView {
        id: b.id,
        reason: b.reason.clone(),
        expires_at: optional_iso(b.expire_date),
        forum_link: non_empty(b.forum_link.clone()),
    }
}

pub async fn build_views(
    pool: &MySqlPool,
    rows: Vec<MemberRow>,
) -> Result<Vec<MemberView>, AppError> {
    let ids: Vec<i64> = rows.iter().map(|m| m.id).collect();
    let small: Vec<i32> = ids.iter().filter_map(|i| i32::try_from(*i).ok()).collect();
    let mut bans: HashMap<i64, BanRow> = HashMap::new();
    // Ordered by id, so a later (newer) ban overwrites an older one for the same member.
    for b in repo::live_bans(pool, &ids).await? {
        bans.insert(b.user_id, b);
    }
    let mut conn = pool.acquire().await?;
    let mut access = effective_for(&mut conn, &small).await?;
    Ok(rows
        .into_iter()
        .map(|m| {
            let roles = i32::try_from(m.id)
                .ok()
                .and_then(|id| access.remove(&id))
                .map(|e| e.roles.iter().map(|r| r.as_str()).collect())
                .unwrap_or_default();
            MemberView {
                id: m.id,
                status: status_of(&m),
                mail: clean_mail(m.mail),
                join_date: m.joindate.and_then(optional_iso),
                reject_reason: non_empty(m.reject_reason),
                active_ban: bans.get(&m.id).map(ban_view),
                roles,
                name: m.name,
            }
        })
        .collect())
}
