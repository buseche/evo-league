use sqlx::MySqlPool;

use super::assemble::{build_views, status_of};
use super::input::{expire_date, sanction_details, ListParams, Sanction, StatusFilter};
use super::repo::{self, HistoryRow, MemberRow, NewStatus};
use super::views::{
    epoch_to_iso, non_empty, optional_iso, CountsView, HistoryEntry, MemberPage, MemberView, Status,
};
use crate::access::service::effective_for;
use crate::audit;
use crate::auth::context::AuthContext;
use crate::auth::limiter::now_secs;
use crate::auth::permissions::Permission;
use crate::auth::roles::Effective;
use crate::error::AppError;
use crate::players::service::slice_page;

const HISTORY_LIMIT: i64 = 100;

fn not_found() -> AppError {
    AppError::NotFound("resource not found".into())
}

pub async fn list(pool: &MySqlPool, p: &ListParams) -> Result<MemberPage, AppError> {
    let status = match p.status {
        StatusFilter::All => None,
        StatusFilter::Only(s) => Some(s),
    };
    // One extra row tells whether another page exists.
    let rows =
        repo::list_members(pool, status, p.pattern.as_deref(), p.cursor, p.limit + 1).await?;
    let (rows, next_cursor) = slice_page(rows, p.limit, |m| m.id);
    Ok(MemberPage {
        items: build_views(pool, rows).await?,
        next_cursor,
    })
}

pub async fn counts(pool: &MySqlPool) -> Result<CountsView, AppError> {
    let (pending, active, banned, rejected) = repo::counts(pool).await?;
    Ok(CountsView {
        pending,
        active,
        banned,
        rejected,
    })
}

async fn view_of(pool: &MySqlPool, id: i32) -> Result<MemberView, AppError> {
    let row = repo::find_member(pool, id).await?.ok_or_else(not_found)?;
    build_views(pool, vec![row])
        .await?
        .pop()
        .ok_or_else(|| AppError::Internal("member view missing".into()))
}

/// An actor may only act on members whose permissions it fully holds, so a moderator cannot
/// touch an administrator.
pub fn covers(actor: &AuthContext, target: &[Permission]) -> bool {
    target.iter().all(|p| actor.has(*p))
}

async fn load_target(
    pool: &MySqlPool,
    actor: &AuthContext,
    id: i32,
) -> Result<MemberRow, AppError> {
    let member = repo::find_member(pool, id).await?.ok_or_else(not_found)?;
    if actor.player_id == id {
        return Err(AppError::Conflict("cannot act on yourself".into()));
    }
    let mut conn = pool.acquire().await?;
    let eff: Effective = effective_for(&mut conn, &[id])
        .await?
        .remove(&id)
        .unwrap_or_default();
    if !covers(actor, &eff.permissions) {
        return Err(AppError::Forbidden(
            "insufficient privileges for this member".into(),
        ));
    }
    Ok(member)
}

async fn audit_action(
    pool: &MySqlPool,
    actor: &AuthContext,
    action: &str,
    target: i32,
    details: Option<&str>,
) -> Result<(), AppError> {
    audit::record(pool, Some(actor.player_id), action, Some(target), details).await?;
    Ok(())
}

pub async fn approve(
    pool: &MySqlPool,
    actor: &AuthContext,
    id: i32,
) -> Result<MemberView, AppError> {
    let member = load_target(pool, actor, id).await?;
    match status_of(&member) {
        Status::Banned => return Err(AppError::Conflict("member is banned".into())),
        Status::Active => {}
        Status::Pending | Status::Rejected => {
            repo::approve(pool, id).await?;
            audit_action(pool, actor, "member.approve", id, None).await?;
        }
    }
    view_of(pool, id).await
}

pub async fn reject(
    pool: &MySqlPool,
    actor: &AuthContext,
    id: i32,
    reason: &str,
) -> Result<MemberView, AppError> {
    let member = load_target(pool, actor, id).await?;
    if status_of(&member) != Status::Pending {
        return Err(AppError::Conflict("member is not pending".into()));
    }
    repo::reject(pool, id, reason).await?;
    audit_action(pool, actor, "member.reject", id, Some(reason)).await?;
    view_of(pool, id).await
}

pub async fn ban(
    pool: &MySqlPool,
    actor: &AuthContext,
    id: i32,
    s: &Sanction,
) -> Result<MemberView, AppError> {
    let member = load_target(pool, actor, id).await?;
    let details = if member.banned > 0 {
        // Ban row without approved='no' means an earlier attempt died half way: finish it
        // instead of refusing, otherwise the game server would keep letting the player in.
        if member.approved.as_deref() != Some("yes") {
            return Err(AppError::Conflict("member is already banned".into()));
        }
        "reconciled existing ban".to_string()
    } else {
        let now = i64::try_from(now_secs()).unwrap_or(i64::MAX);
        let new = NewStatus {
            user_id: id,
            user_name: &member.name,
            kind: "B",
            now,
            expire_date: expire_date(now, s.days),
            forum_link: s.forum_link.as_deref(),
            reason: &s.reason,
        };
        repo::insert_status(pool, &new).await?;
        sanction_details(&s.reason, s.days)
    };
    // Ban row first: a failure after it is healed by the retry above, never the reverse.
    repo::set_approved(pool, id, "no").await?;
    repo::delete_sessions(pool, id).await?;
    audit_action(pool, actor, "member.ban", id, Some(&details)).await?;
    view_of(pool, id).await
}

pub async fn unban(pool: &MySqlPool, actor: &AuthContext, id: i32) -> Result<MemberView, AppError> {
    let member = load_target(pool, actor, id).await?;
    if member.banned == 0 {
        return Err(AppError::Conflict("member is not banned".into()));
    }
    repo::deactivate_bans(pool, id).await?;
    if member.rejected != 1 {
        repo::set_approved(pool, id, "yes").await?;
    }
    audit_action(pool, actor, "member.unban", id, None).await?;
    view_of(pool, id).await
}

pub async fn warn(
    pool: &MySqlPool,
    actor: &AuthContext,
    id: i32,
    s: &Sanction,
) -> Result<(), AppError> {
    let member = load_target(pool, actor, id).await?;
    let now = i64::try_from(now_secs()).unwrap_or(i64::MAX);
    let new = NewStatus {
        user_id: id,
        user_name: &member.name,
        kind: "W",
        now,
        expire_date: expire_date(now, s.days),
        forum_link: s.forum_link.as_deref(),
        reason: &s.reason,
    };
    repo::insert_status(pool, &new).await?;
    audit_action(
        pool,
        actor,
        "member.warn",
        id,
        Some(&sanction_details(&s.reason, s.days)),
    )
    .await
}

fn history_entry(r: HistoryRow) -> HistoryEntry {
    HistoryEntry {
        id: r.id,
        kind: r.kind,
        active: r.live > 0,
        reason: r.reason,
        forum_link: non_empty(r.forum_link),
        created_at: epoch_to_iso(r.created),
        expires_at: optional_iso(r.expire_date),
    }
}

pub async fn history(pool: &MySqlPool, id: i32) -> Result<Vec<HistoryEntry>, AppError> {
    repo::find_member(pool, id).await?.ok_or_else(not_found)?;
    let rows = repo::history(pool, id, HISTORY_LIMIT).await?;
    Ok(rows.into_iter().map(history_entry).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::roles::{effective, LegacyFlags, Role};

    fn ctx(roles: &[Role], flags: LegacyFlags) -> AuthContext {
        let e = effective(roles, flags);
        AuthContext {
            player_id: 1,
            name: "a".into(),
            roles: e.roles,
            permissions: e.permissions,
        }
    }

    #[test]
    fn moderator_cannot_touch_admin_but_admin_can_touch_everyone() {
        let moderator = ctx(&[Role::Moderator], LegacyFlags::default());
        let admin = ctx(&[Role::Admin], LegacyFlags::default());
        let admin_perms = admin.permissions.clone();
        assert!(!covers(&moderator, &admin_perms));
        assert!(covers(&admin, &admin_perms));
        assert!(covers(&moderator, &moderator.permissions.clone()));
        assert!(covers(&moderator, &[]));
    }

    #[test]
    fn ban_only_flag_cannot_touch_an_approver() {
        let ban_only = ctx(
            &[],
            LegacyFlags {
                admin_ban: true,
                ..Default::default()
            },
        );
        let moderator = ctx(&[Role::Moderator], LegacyFlags::default());
        assert!(!covers(&ban_only, &moderator.permissions));
    }
}
