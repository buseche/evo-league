//! Owner-only trophies: season medals (six_history), special awards (weblm_awards) and podium
//! finishes in finished evo tournaments (derived by the same code as the tournament detail).
use sqlx::MySqlPool;

use super::views::{AwardView, MedalView, SanctionView, TitleView, Trophies};
use crate::error::AppError;
use crate::members::repo as members_repo;
use crate::members::views::{non_empty, optional_iso};
use crate::tournaments::{detail, repo as tournaments_repo};

#[derive(Debug, sqlx::FromRow)]
struct MedalRow {
    season: i64,
    position: i64,
}

#[derive(Debug, sqlx::FromRow)]
struct AwardRow {
    kind: String,
    title: String,
    image: String,
}

async fn season_medals(pool: &MySqlPool, player_id: i32) -> Result<Vec<MedalView>, sqlx::Error> {
    let rows: Vec<MedalRow> = sqlx::query_as(
        "SELECT CAST(season AS SIGNED) AS season, CAST(position AS SIGNED) AS position \
         FROM six_history WHERE playerId = ? AND position BETWEEN 1 AND 6 \
         ORDER BY season, position",
    )
    .bind(player_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| MedalView {
            season: r.season,
            position: r.position,
        })
        .collect())
}

async fn awards(pool: &MySqlPool, player_id: i32) -> Result<Vec<AwardView>, sqlx::Error> {
    let rows: Vec<AwardRow> = sqlx::query_as(
        "SELECT `type` AS kind, titleText AS title, profileImage AS image \
         FROM weblm_awards WHERE playerId = ? ORDER BY id",
    )
    .bind(player_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| AwardView {
            kind: r.kind,
            title: r.title,
            image: r.image,
        })
        .collect())
}

fn position_of(podium: &crate::tournaments::views::PodiumView, entry: i64) -> Option<i64> {
    [podium.first, podium.second, podium.third]
        .iter()
        .position(|e| *e == Some(entry))
        .map(|i| i as i64 + 1)
}

async fn tournament_titles(pool: &MySqlPool, player_id: i32) -> Result<Vec<TitleView>, AppError> {
    let mut conn = pool.acquire().await?;
    let mine = tournaments_repo::list_my_tournaments(&mut conn, player_id).await?;
    let mut out = Vec::new();
    for t in mine.into_iter().filter(|t| t.status == "finished") {
        // One unreadable tournament must not take the whole profile down.
        let view = match detail::load(&mut conn, t.id).await {
            Ok(view) => view,
            Err(e) => {
                tracing::warn!(
                    player_id,
                    tournament_id = t.id,
                    error = %e,
                    "skipping tournament in trophies: detail load failed"
                );
                continue;
            }
        };
        let position = view
            .podium
            .as_ref()
            .and_then(|p| position_of(p, t.my_entry_id));
        if let Some(position) = position {
            out.push(TitleView {
                tournament_id: t.id,
                name: t.name,
                position,
            });
        }
    }
    Ok(out)
}

pub async fn trophies(pool: &MySqlPool, player_id: i32) -> Result<Trophies, AppError> {
    Ok(Trophies {
        season_medals: season_medals(pool, player_id).await?,
        tournament_titles: tournament_titles(pool, player_id).await?,
        awards: awards(pool, player_id).await?,
    })
}

/// The active ban from the members module (same liveness rule as the login check).
pub async fn sanction(pool: &MySqlPool, player_id: i32) -> Result<Option<SanctionView>, AppError> {
    let bans = members_repo::live_bans(pool, &[i64::from(player_id)]).await?;
    Ok(bans.into_iter().next().map(|b| SanctionView {
        kind: "ban",
        reason: b.reason,
        expires_at: optional_iso(b.expire_date),
        forum_link: non_empty(b.forum_link),
    }))
}
