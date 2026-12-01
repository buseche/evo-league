//! SQL over `weblm_players` / `weblm_playerstatus`. Both are MyISAM (no transactions), so every
//! statement stands alone and callers order them to stay retry-safe. Liveness of a ban is always
//! judged with the DB clock (`UNIX_TIMESTAMP()`), the same one the login check uses.
use sqlx::{MySqlPool, QueryBuilder};

// A literal macro (not a const) so `concat!` can splice it into every statement: one
// definition of "currently banned" for filters, counts, rows and ban batches.
macro_rules! live_ban {
    () => {
        "EXISTS(SELECT 1 FROM weblm_playerstatus s WHERE s.userId = p.player_id \
         AND s.`type` = 'B' AND s.`active` = 'Y' \
         AND (s.expireDate = 0 OR s.expireDate > UNIX_TIMESTAMP()))"
    };
}

/// SQL mirror of `views::derive_status`; filters and counts compare against its output.
const STATUS_CASE: &str = concat!(
    "(CASE WHEN ",
    live_ban!(),
    " THEN 'banned' WHEN p.rejected = 1 THEN 'rejected' \
     WHEN COALESCE(p.approved, '') <> 'yes' THEN 'pending' ELSE 'active' END)"
);

const SELECT_MEMBER: &str = concat!(
    "SELECT CAST(p.player_id AS SIGNED) AS id, p.name AS name, p.mail AS mail, \
     CAST(p.joindate AS SIGNED) AS joindate, p.approved AS approved, \
     CAST(p.rejected AS SIGNED) AS rejected, p.rejectReason AS reject_reason, \
     CAST(",
    live_ban!(),
    " AS SIGNED) AS banned FROM weblm_players p"
);

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct MemberRow {
    pub id: i64,
    pub name: String,
    pub mail: Option<String>,
    pub joindate: Option<i64>,
    pub approved: Option<String>,
    pub rejected: i64,
    pub reject_reason: String,
    pub banned: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct BanRow {
    pub id: i64,
    pub user_id: i64,
    pub reason: String,
    pub expire_date: i64,
    pub forum_link: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct HistoryRow {
    pub id: i64,
    pub kind: String,
    pub reason: String,
    pub forum_link: String,
    pub created: i64,
    pub expire_date: i64,
    pub live: i64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ExpiredRow {
    pub id: i64,
    pub user_id: i64,
    pub kind: String,
}

pub async fn find_member(pool: &MySqlPool, id: i32) -> Result<Option<MemberRow>, sqlx::Error> {
    sqlx::query_as(&format!("{SELECT_MEMBER} WHERE p.player_id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

/// `status` is one of the four derived keys (already validated by the caller).
pub async fn list_members(
    pool: &MySqlPool,
    status: Option<&str>,
    pattern: Option<&str>,
    cursor: Option<i64>,
    limit: i64,
) -> Result<Vec<MemberRow>, sqlx::Error> {
    let mut qb = QueryBuilder::new(format!("{SELECT_MEMBER} WHERE 1 = 1"));
    if let Some(s) = status {
        qb.push(format!(" AND {STATUS_CASE} = "))
            .push_bind(s.to_string());
    }
    if let Some(p) = pattern {
        qb.push(" AND p.name LIKE ").push_bind(p.to_string());
    }
    if let Some(c) = cursor {
        qb.push(" AND p.player_id < ").push_bind(c);
    }
    qb.push(" ORDER BY p.player_id DESC LIMIT ")
        .push_bind(limit);
    qb.build_query_as().fetch_all(pool).await
}

pub async fn counts(pool: &MySqlPool) -> Result<(i64, i64, i64, i64), sqlx::Error> {
    let sql = format!(
        "SELECT CAST(COALESCE(SUM(t.s = 'pending'), 0) AS SIGNED), \
         CAST(COALESCE(SUM(t.s = 'active'), 0) AS SIGNED), \
         CAST(COALESCE(SUM(t.s = 'banned'), 0) AS SIGNED), \
         CAST(COALESCE(SUM(t.s = 'rejected'), 0) AS SIGNED) \
         FROM (SELECT {STATUS_CASE} AS s FROM weblm_players p) t"
    );
    sqlx::query_as(&sql).fetch_one(pool).await
}

pub async fn live_bans(pool: &MySqlPool, ids: &[i64]) -> Result<Vec<BanRow>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut qb = QueryBuilder::new(
        "SELECT CAST(s.id AS SIGNED) AS id, CAST(s.userId AS SIGNED) AS user_id, \
         s.reason AS reason, CAST(s.expireDate AS SIGNED) AS expire_date, \
         s.forumLink AS forum_link FROM weblm_playerstatus s \
         WHERE s.`type` = 'B' AND s.`active` = 'Y' \
         AND (s.expireDate = 0 OR s.expireDate > UNIX_TIMESTAMP()) AND s.userId IN (",
    );
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
    qb.push(") ORDER BY s.id");
    qb.build_query_as().fetch_all(pool).await
}

pub async fn history(
    pool: &MySqlPool,
    id: i32,
    limit: i64,
) -> Result<Vec<HistoryRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(id AS SIGNED) AS id, `type` AS kind, reason, forumLink AS forum_link, \
         CAST(`date` AS SIGNED) AS created, CAST(expireDate AS SIGNED) AS expire_date, \
         CAST(`active` = 'Y' AND (expireDate = 0 OR expireDate > UNIX_TIMESTAMP()) AS SIGNED) AS live \
         FROM weblm_playerstatus WHERE userId = ? ORDER BY id DESC LIMIT ?",
    )
    .bind(id)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub struct NewStatus<'a> {
    pub user_id: i32,
    pub user_name: &'a str,
    pub kind: &'a str,
    pub now: i64,
    pub expire_date: i64,
    pub forum_link: Option<&'a str>,
    pub reason: &'a str,
}

pub async fn insert_status(pool: &MySqlPool, s: &NewStatus<'_>) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO weblm_playerstatus \
         (userId, userName, `type`, `active`, `date`, expireDate, forumLink, reason) \
         VALUES (?, ?, ?, 'Y', ?, ?, ?, ?)",
    )
    .bind(s.user_id)
    .bind(s.user_name)
    .bind(s.kind)
    .bind(s.now)
    .bind(s.expire_date)
    .bind(s.forum_link.unwrap_or(""))
    .bind(s.reason)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_approved(pool: &MySqlPool, id: i32, approved: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE weblm_players SET approved = ? WHERE player_id = ?")
        .bind(approved)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn approve(pool: &MySqlPool, id: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE weblm_players SET approved = 'yes', rejected = 0, rejectReason = '' \
         WHERE player_id = ?",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn reject(pool: &MySqlPool, id: i32, reason: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE weblm_players SET rejected = 1, rejectReason = ? WHERE player_id = ?")
        .bind(reason)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Closes every open ban of the member (live or not yet swept as expired).
pub async fn deactivate_bans(pool: &MySqlPool, id: i32) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE weblm_playerstatus SET `active` = 'N' \
         WHERE userId = ? AND `type` = 'B' AND `active` = 'Y'",
    )
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_sessions(pool: &MySqlPool, id: i32) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM evo_sessions WHERE player_id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn expired_rows(pool: &MySqlPool) -> Result<Vec<ExpiredRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT CAST(id AS SIGNED) AS id, CAST(userId AS SIGNED) AS user_id, `type` AS kind \
         FROM weblm_playerstatus \
         WHERE `active` = 'Y' AND expireDate > 0 AND UNIX_TIMESTAMP() > expireDate ORDER BY id",
    )
    .fetch_all(pool)
    .await
}

/// Matches only while still active, so a repeated or concurrent sweep counts each row once.
pub async fn deactivate_row(pool: &MySqlPool, id: i64) -> Result<u64, sqlx::Error> {
    let res =
        sqlx::query("UPDATE weblm_playerstatus SET `active` = 'N' WHERE id = ? AND `active` = 'Y'")
            .bind(id)
            .execute(pool)
            .await?;
    Ok(res.rows_affected())
}

pub async fn has_other_active_ban(
    pool: &MySqlPool,
    user_id: i64,
    except_id: i64,
) -> Result<bool, sqlx::Error> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT CAST(COUNT(*) AS SIGNED) FROM weblm_playerstatus \
         WHERE userId = ? AND `type` = 'B' AND `active` = 'Y' AND id <> ?",
    )
    .bind(user_id)
    .bind(except_id)
    .fetch_one(pool)
    .await?;
    Ok(n > 0)
}

/// A rejected registration is never re-enabled by an expiring ban. The WHERE makes matched rows
/// equal changed rows, so the result says whether a player was really restored.
pub async fn restore_approved(pool: &MySqlPool, user_id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE weblm_players SET approved = 'yes' \
         WHERE player_id = ? AND rejected <> 1 AND COALESCE(approved, '') <> 'yes'",
    )
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() > 0)
}
