use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::repo::{MatchRow, ParticipantRow, TeamRow};
use super::views::MatchItem;
use crate::error::AppError;

pub const DEFAULT_LIMIT: i64 = 20;
pub const MAX_LIMIT: i64 = 50;

#[derive(Debug, PartialEq, Eq)]
pub struct PageParams {
    pub cursor: Option<i64>,
    pub limit: i64,
}

/// Parses raw query strings; anything malformed is 422 rather than silently defaulted so
/// a client bug (e.g. cursor="abc") surfaces instead of replaying page one forever.
pub fn parse_page_params(
    cursor: Option<&str>,
    limit: Option<&str>,
) -> Result<PageParams, AppError> {
    let cursor = match cursor {
        None => None,
        Some(raw) => match raw.parse::<i64>() {
            Ok(n) if n > 0 => Some(n),
            _ => {
                return Err(AppError::Unprocessable(
                    "cursor must be a positive integer".into(),
                ))
            }
        },
    };
    let limit = match limit {
        None => DEFAULT_LIMIT,
        Some(raw) => match raw.parse::<i64>() {
            Ok(n) if (1..=MAX_LIMIT).contains(&n) => n,
            _ => {
                return Err(AppError::Unprocessable(format!(
                    "limit must be an integer between 1 and {MAX_LIMIT}"
                )))
            }
        },
    };
    Ok(PageParams { cursor, limit })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MatchResult {
    W,
    D,
    L,
}

pub fn derive_result(is_home: bool, score_home: i64, score_away: i64) -> MatchResult {
    let (mine, theirs) = if is_home {
        (score_home, score_away)
    } else {
        (score_away, score_home)
    };
    match mine.cmp(&theirs) {
        std::cmp::Ordering::Greater => MatchResult::W,
        std::cmp::Ordering::Equal => MatchResult::D,
        std::cmp::Ordering::Less => MatchResult::L,
    }
}

/// Formats epoch seconds as ISO-8601 UTC without a date crate (Howard Hinnant's
/// civil-from-days algorithm).
pub fn epoch_to_iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

/// Takes the `limit + 1` fetched rows; the extra row only signals that more exist, and the
/// cursor is the last id actually returned so the next page (id < cursor) has no gap.
pub fn slice_page<T>(
    mut rows: Vec<T>,
    limit: i64,
    id_of: impl Fn(&T) -> i64,
) -> (Vec<T>, Option<i64>) {
    let limit = usize::try_from(limit).unwrap_or(0);
    if rows.len() <= limit {
        return (rows, None);
    }
    rows.truncate(limit);
    let next = rows.last().map(&id_of);
    (rows, next)
}

/// Drops repeated match ids (two own profiles in one match), keeping the first row.
pub fn dedupe_by_match(rows: Vec<MatchRow>) -> Vec<MatchRow> {
    let mut seen = HashSet::new();
    rows.into_iter().filter(|r| seen.insert(r.id)).collect()
}

/// Joins the page rows with the batched participant and team lookups, in page order.
pub fn assemble_items(
    rows: Vec<MatchRow>,
    participants: Vec<ParticipantRow>,
    teams: Vec<TeamRow>,
) -> Vec<MatchItem> {
    let mut players: HashMap<(i64, bool), Vec<String>> = HashMap::new();
    for p in participants {
        players
            .entry((p.match_id, p.is_home == 1))
            .or_default()
            .push(p.name);
    }
    let mut team_by_match: HashMap<i64, TeamRow> = HashMap::new();
    for t in teams {
        team_by_match.entry(t.match_id).or_insert(t);
    }
    rows.into_iter()
        .map(|r| {
            let is_home = r.is_home == 1;
            let team = team_by_match.get(&r.id);
            MatchItem {
                id: r.id,
                played_at: epoch_to_iso(r.played_at),
                lobby_name: r.lobby_name,
                minutes: r.minutes,
                my_profile_id: r.profile_id,
                my_profile_name: r.profile_name,
                is_home,
                home_score: r.score_home,
                away_score: r.score_away,
                result: derive_result(is_home, r.score_home, r.score_away),
                points_diff: r.points_diff,
                rating_diff: r.rating_diff,
                home_players: players.get(&(r.id, true)).cloned().unwrap_or_default(),
                away_players: players.get(&(r.id, false)).cloned().unwrap_or_default(),
                home_team: team.and_then(|t| t.home_team.clone()),
                away_team: team.and_then(|t| t.away_team.clone()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: i64, is_home: i64) -> MatchRow {
        MatchRow {
            id,
            played_at: 0,
            lobby_name: "L".into(),
            minutes: 10,
            score_home: 1,
            score_away: 0,
            profile_id: 7,
            profile_name: "me".into(),
            is_home,
            points_diff: 0,
            rating_diff: 0,
        }
    }

    #[test]
    fn result_respects_side() {
        assert_eq!(derive_result(true, 2, 1), MatchResult::W);
        assert_eq!(derive_result(false, 2, 1), MatchResult::L);
        assert_eq!(derive_result(false, 0, 3), MatchResult::W);
        assert_eq!(derive_result(true, 0, 3), MatchResult::L);
        assert_eq!(derive_result(true, 2, 2), MatchResult::D);
        assert_eq!(derive_result(false, 0, 0), MatchResult::D);
    }

    #[test]
    fn result_serializes_as_letter() {
        assert_eq!(serde_json::to_string(&MatchResult::W).unwrap(), "\"W\"");
        assert_eq!(serde_json::to_string(&MatchResult::L).unwrap(), "\"L\"");
    }

    #[test]
    fn iso_conversion() {
        assert_eq!(epoch_to_iso(0), "1970-01-01T00:00:00Z");
        assert_eq!(epoch_to_iso(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(epoch_to_iso(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(epoch_to_iso(1_767_225_599), "2025-12-31T23:59:59Z");
        assert_eq!(epoch_to_iso(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn slice_with_extra_row_yields_cursor() {
        let rows: Vec<i64> = vec![9, 8, 7];
        let (items, next) = slice_page(rows, 2, |r| *r);
        assert_eq!(items, vec![9, 8]);
        assert_eq!(next, Some(8));
    }

    #[test]
    fn slice_without_extra_row_has_no_cursor() {
        let (items, next) = slice_page(vec![3_i64, 2], 2, |r| *r);
        assert_eq!(items, vec![3, 2]);
        assert_eq!(next, None);
        let (items, next) = slice_page(Vec::<i64>::new(), 5, |r| *r);
        assert!(items.is_empty() && next.is_none());
    }

    #[test]
    fn params_defaults_and_bounds() {
        assert_eq!(
            parse_page_params(None, None).unwrap(),
            PageParams {
                cursor: None,
                limit: 20
            }
        );
        assert_eq!(
            parse_page_params(Some("15"), Some("50")).unwrap(),
            PageParams {
                cursor: Some(15),
                limit: 50
            }
        );
        assert_eq!(parse_page_params(None, Some("1")).unwrap().limit, 1);
    }

    #[test]
    fn params_reject_invalid() {
        for (c, l) in [
            (Some("abc"), None),
            (Some("0"), None),
            (Some("-3"), None),
            (Some(""), None),
            (None, Some("0")),
            (None, Some("51")),
            (None, Some("x")),
            (None, Some("")),
        ] {
            let err = parse_page_params(c, l).unwrap_err();
            assert_eq!(err.status().as_u16(), 422, "{c:?} {l:?}");
        }
    }

    #[test]
    fn dedupe_keeps_first_per_match() {
        let rows = vec![row(5, 1), row(5, 0), row(4, 1)];
        let ids: Vec<i64> = dedupe_by_match(rows).iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![5, 4]);
    }

    #[test]
    fn assemble_groups_players_and_teams() {
        let rows = vec![row(2, 1), row(1, 0)];
        let parts = vec![
            ParticipantRow {
                match_id: 2,
                is_home: 1,
                name: "a".into(),
            },
            ParticipantRow {
                match_id: 2,
                is_home: 0,
                name: "b".into(),
            },
            ParticipantRow {
                match_id: 1,
                is_home: 0,
                name: "me".into(),
            },
        ];
        let teams = vec![TeamRow {
            match_id: 2,
            home_team: Some("Arsenal".into()),
            away_team: None,
        }];
        let items = assemble_items(rows, parts, teams);
        assert_eq!(items[0].home_players, vec!["a"]);
        assert_eq!(items[0].away_players, vec!["b"]);
        assert_eq!(items[0].home_team.as_deref(), Some("Arsenal"));
        assert_eq!(items[0].away_team, None);
        assert_eq!(items[0].result, MatchResult::W);
        assert_eq!(items[1].result, MatchResult::L);
        assert_eq!(items[1].home_team, None);
        assert_eq!(items[1].away_players, vec!["me"]);
    }

    #[test]
    fn item_serializes_camel_case() {
        let item = assemble_items(vec![row(1, 1)], vec![], vec![]).remove(0);
        let v = serde_json::to_value(&item).unwrap();
        for k in [
            "playedAt",
            "lobbyName",
            "myProfileId",
            "myProfileName",
            "isHome",
            "homeScore",
            "awayScore",
            "pointsDiff",
            "ratingDiff",
            "homePlayers",
            "awayPlayers",
            "homeTeam",
            "awayTeam",
        ] {
            assert!(v.get(k).is_some(), "missing {k}");
        }
        assert!(v["homeTeam"].is_null());
    }
}
