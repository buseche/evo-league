//! Request bodies and their validation. Pure functions so rules are unit-testable; failures are
//! 422 with a message that never echoes raw input.
use serde::Deserialize;

use super::engine::{DrawMode, Side};
use super::time::parse_iso_epoch;
use crate::error::AppError;

const MAX_SCORE: i64 = 99;
const MAX_ENTRIES: usize = 256;

fn invalid(msg: &str) -> AppError {
    AppError::Unprocessable(msg.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTournamentBody {
    pub name: String,
    pub num_groups: i64,
    pub qualifiers_per_group: i64,
    pub group_legs: i64,
    pub starts_at: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidNewTournament {
    pub name: String,
    pub num_groups: i64,
    pub qualifiers_per_group: i64,
    pub group_legs: i64,
    pub starts_at_epoch: Option<i64>,
}

pub fn validate_new(b: NewTournamentBody) -> Result<ValidNewTournament, AppError> {
    let name = b.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid("name must be 1-100 characters"));
    }
    if !(1..=8).contains(&b.num_groups) {
        return Err(invalid("numGroups must be between 1 and 8"));
    }
    if !(1..=4).contains(&b.qualifiers_per_group) {
        return Err(invalid("qualifiersPerGroup must be between 1 and 4"));
    }
    if !(1..=2).contains(&b.group_legs) {
        return Err(invalid("groupLegs must be 1 or 2"));
    }
    if b.num_groups * b.qualifiers_per_group < 2 {
        return Err(invalid("at least 2 players must qualify for the knockout"));
    }
    let starts_at_epoch = match b.starts_at.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => {
            Some(parse_iso_epoch(raw).ok_or_else(|| invalid("startsAt is not a valid ISO date"))?)
        }
    };
    Ok(ValidNewTournament {
        name,
        num_groups: b.num_groups,
        qualifiers_per_group: b.qualifiers_per_group,
        group_legs: b.group_legs,
        starts_at_epoch,
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntriesBody {
    pub player_ids: Vec<i64>,
}

pub fn validate_entries(b: EntriesBody) -> Result<Vec<i32>, AppError> {
    if b.player_ids.len() > MAX_ENTRIES {
        return Err(invalid("too many players"));
    }
    let mut ids = Vec::with_capacity(b.player_ids.len());
    for raw in b.player_ids {
        let id = i32::try_from(raw)
            .ok()
            .filter(|v| *v > 0)
            .ok_or_else(|| invalid("playerIds contains an invalid id"))?;
        if ids.contains(&id) {
            return Err(invalid("playerIds contains duplicates"));
        }
        ids.push(id);
    }
    Ok(ids)
}

#[derive(Debug, Deserialize)]
pub struct DrawBody {
    pub mode: String,
}

pub fn parse_draw_mode(raw: &str) -> Result<DrawMode, AppError> {
    match raw {
        "random" => Ok(DrawMode::Random),
        "seeded" => Ok(DrawMode::Seeded),
        _ => Err(invalid("mode must be random or seeded")),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreBody {
    pub home_score: i64,
    pub away_score: i64,
    pub penalties_winner: Option<String>,
}

/// Score submitted for one match; `penalties_winner` only matters for tied knockouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultInput {
    pub home_score: u32,
    pub away_score: u32,
    pub penalties_winner: Option<Side>,
}

pub fn validate_score(b: ScoreBody) -> Result<ResultInput, AppError> {
    let score = |v: i64| {
        u32::try_from(v)
            .ok()
            .filter(|s| i64::from(*s) <= MAX_SCORE)
            .ok_or_else(|| invalid("scores must be integers between 0 and 99"))
    };
    let penalties_winner = match b.penalties_winner.as_deref() {
        None => None,
        Some("home") => Some(Side::Home),
        Some("away") => Some(Side::Away),
        Some(_) => return Err(invalid("penaltiesWinner must be home or away")),
    };
    Ok(ResultInput {
        home_score: score(b.home_score)?,
        away_score: score(b.away_score)?,
        penalties_winner,
    })
}

/// Escapes LIKE wildcards; None when the query is empty (callers answer with an empty list).
pub fn like_pattern(q: &str) -> Option<String> {
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    let mut out = String::from("%");
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    type Mutation = Box<dyn Fn(&mut NewTournamentBody)>;

    fn body() -> NewTournamentBody {
        NewTournamentBody {
            name: " Cup ".into(),
            num_groups: 2,
            qualifiers_per_group: 2,
            group_legs: 1,
            starts_at: None,
        }
    }

    #[test]
    fn new_tournament_trims_and_accepts_valid() {
        let v = validate_new(body()).unwrap();
        assert_eq!(v.name, "Cup");
        assert_eq!(v.starts_at_epoch, None);
    }

    #[test]
    fn new_tournament_rejects_out_of_range() {
        let cases: Vec<Mutation> = vec![
            Box::new(|b| b.name = "  ".into()),
            Box::new(|b| b.name = "x".repeat(101)),
            Box::new(|b| b.num_groups = 0),
            Box::new(|b| b.num_groups = 9),
            Box::new(|b| b.qualifiers_per_group = 0),
            Box::new(|b| b.qualifiers_per_group = 5),
            Box::new(|b| b.group_legs = 3),
            Box::new(|b| {
                b.num_groups = 1;
                b.qualifiers_per_group = 1;
            }),
            Box::new(|b| b.starts_at = Some("soon".into())),
        ];
        for mutate in cases {
            let mut b = body();
            mutate(&mut b);
            assert!(matches!(validate_new(b), Err(AppError::Unprocessable(_))));
        }
    }

    #[test]
    fn entries_reject_duplicates_and_bad_ids() {
        let ok = validate_entries(EntriesBody {
            player_ids: vec![3, 1, 2],
        })
        .unwrap();
        assert_eq!(ok, vec![3, 1, 2]);
        for bad in [vec![1, 1], vec![0], vec![-4], vec![i64::MAX]] {
            assert!(validate_entries(EntriesBody { player_ids: bad }).is_err());
        }
    }

    #[test]
    fn score_validation() {
        let s = |h, a, p: Option<&str>| {
            validate_score(ScoreBody {
                home_score: h,
                away_score: a,
                penalties_winner: p.map(String::from),
            })
        };
        assert_eq!(s(2, 1, None).unwrap().home_score, 2);
        assert_eq!(
            s(1, 1, Some("away")).unwrap().penalties_winner,
            Some(Side::Away)
        );
        assert!(s(-1, 0, None).is_err());
        assert!(s(100, 0, None).is_err());
        assert!(s(1, 1, Some("both")).is_err());
    }

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("a_b%"), Some("%a\\_b\\%%".to_string()));
        assert_eq!(like_pattern("  "), None);
        assert!(parse_draw_mode("seeded").is_ok() && parse_draw_mode("x").is_err());
    }
}
