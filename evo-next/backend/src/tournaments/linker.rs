//! Background task that resolves pending fixtures from Sixserver games. Results go through
//! `result_service::record_result`, so manual and automatic results follow the same rules.
use std::time::Duration;

use sqlx::MySqlPool;
use tokio::time::MissedTickBehavior;

use super::input::ResultInput;
use super::linker_repo::{self, PendingFixture, SixCandidate};
use super::result_service::{record_result, RecordRequest, SixLink, Source};

/// Maps Sixserver's home/away score onto the fixture's home/away sides: pairing is
/// order-insensitive, so the fixture home player may have been the Sixserver away side.
pub fn align_scores(c: &SixCandidate) -> (u32, u32) {
    let (home, away) = (to_score(c.score_home), to_score(c.score_away));
    if c.home_player_was_home == 1 {
        (home, away)
    } else {
        (away, home)
    }
}

fn to_score(v: i64) -> u32 {
    u32::try_from(v).unwrap_or(0)
}

fn request_for(f: &PendingFixture, c: &SixCandidate) -> RecordRequest {
    let (home_score, away_score) = align_scores(c);
    RecordRequest {
        tournament_id: f.tournament_id,
        match_id: f.match_id,
        input: ResultInput {
            home_score,
            away_score,
            penalties_winner: None,
        },
        source: Source::Auto,
        link: Some(SixLink {
            six_match_id: c.six_match_id,
            played_epoch: c.played_epoch,
        }),
    }
}

/// One pass over every pending fixture; returns how many were linked. A failure on one fixture
/// is logged and skipped so it cannot starve the others.
pub async fn link_once(pool: &MySqlPool) -> Result<usize, sqlx::Error> {
    let mut linked = 0;
    for f in linker_repo::pending_fixtures(pool).await? {
        let Some(c) = linker_repo::find_candidate(pool, &f).await? else {
            continue;
        };
        match record_result(pool, &request_for(&f, &c)).await {
            Ok(()) => {
                linked += 1;
                tracing::info!(
                    match_id = f.match_id,
                    six_match_id = c.six_match_id,
                    "linked"
                );
            }
            Err(e) => tracing::warn!(match_id = f.match_id, error = %e, "link skipped"),
        }
    }
    Ok(linked)
}

/// Runs `link_once` every `interval_secs`. 0 disables the task. Each pass runs in its own task
/// so a panic is caught and logged; passes never overlap because the loop awaits each one.
pub fn spawn_linker(pool: MySqlPool, interval_secs: u64) -> Option<tokio::task::JoinHandle<()>> {
    if interval_secs == 0 {
        tracing::info!("auto-linker disabled (LINKER_INTERVAL_SECS=0)");
        return None;
    }
    Some(tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(interval_secs));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tick.tick().await;
            let pass = tokio::spawn({
                let pool = pool.clone();
                async move { link_once(&pool).await }
            });
            match pass.await {
                Ok(Ok(0)) => {}
                Ok(Ok(n)) => tracing::info!(linked = n, "linker pass done"),
                Ok(Err(e)) => tracing::warn!(error = %e, "linker pass failed"),
                Err(e) => tracing::error!(error = %e, "linker pass panicked"),
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(h: i64, a: i64, home_was_home: i64) -> SixCandidate {
        SixCandidate {
            six_match_id: 1,
            score_home: h,
            score_away: a,
            played_epoch: 0,
            home_player_was_home: home_was_home,
        }
    }

    #[test]
    fn scores_follow_the_fixture_home_player() {
        assert_eq!(align_scores(&cand(3, 1, 1)), (3, 1));
        assert_eq!(align_scores(&cand(3, 1, 0)), (1, 3));
        assert_eq!(align_scores(&cand(2, 2, 0)), (2, 2));
    }
}
