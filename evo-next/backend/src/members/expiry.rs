//! Timed sanctions are never swept by the legacy cron in Docker, so without this task a ban
//! with an expiry date would stay active (and the player locked out) forever.
use std::time::Duration;

use sqlx::MySqlPool;
use tokio::time::MissedTickBehavior;

use super::repo;
use crate::audit;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExpiryReport {
    pub warnings_expired: u64,
    pub bans_expired: u64,
    pub players_restored: u64,
}

/// One sweep, idempotent. For a ban the player is restored BEFORE its row is closed: a crash in
/// between leaves the row active, so the next sweep finishes the job instead of orphaning a
/// locked-out player (the table is MyISAM, there is no transaction to lean on).
pub async fn expire_once(pool: &MySqlPool) -> Result<ExpiryReport, sqlx::Error> {
    let mut report = ExpiryReport::default();
    for row in repo::expired_rows(pool).await? {
        if row.kind != "B" {
            report.warnings_expired += repo::deactivate_row(pool, row.id).await?;
            continue;
        }
        if !repo::has_other_active_ban(pool, row.user_id, row.id).await?
            && repo::restore_approved(pool, row.user_id).await?
        {
            report.players_restored += 1;
            let target = i32::try_from(row.user_id).ok();
            audit::record(pool, None, "member.ban_expired", target, None).await?;
        }
        report.bans_expired += repo::deactivate_row(pool, row.id).await?;
    }
    Ok(report)
}

/// Runs `expire_once` every `interval_secs`; 0 disables it. Each sweep runs in its own task so
/// a panic is logged instead of killing the loop, and a slow sweep delays (never overlaps) the
/// next one because ticks missed meanwhile are skipped.
pub fn spawn_expiry(pool: MySqlPool, interval_secs: u64) -> Option<tokio::task::JoinHandle<()>> {
    if interval_secs == 0 {
        tracing::info!("ban expiry disabled (BAN_EXPIRY_INTERVAL_SECS=0)");
        return None;
    }
    Some(tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(interval_secs));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let pass = tokio::spawn({
                let pool = pool.clone();
                async move { expire_once(&pool).await }
            });
            match pass.await {
                Ok(Ok(r)) if r == ExpiryReport::default() => {}
                Ok(Ok(r)) => tracing::info!(?r, "ban expiry sweep done"),
                Ok(Err(e)) => tracing::warn!(error = %e, "ban expiry sweep failed"),
                Err(e) => tracing::error!(error = %e, "ban expiry sweep panicked"),
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn zero_interval_disables_the_task() {
        let pool = MySqlPool::connect_lazy("mysql://x:y@127.0.0.1:1/none").unwrap();
        assert!(spawn_expiry(pool, 0).is_none());
    }
}
