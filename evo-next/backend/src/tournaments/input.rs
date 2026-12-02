//! Request bodies and their validation. Pure functions so rules are unit-testable; failures are
//! 422 with a message that never echoes raw input.
use serde::Deserialize;

use super::engine::{DrawMode, FinalPhase, Phase1, Side, TournamentFormat};
use super::time::parse_iso_epoch;
use crate::error::AppError;

const MAX_SCORE: i64 = 99;

fn invalid(msg: &str) -> AppError {
    AppError::Unprocessable(msg.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewTournamentBody {
    pub name: String,
    /// Omitted (true) keeps the legacy shape; false is a pure knockout and ignores the three
    /// phase 1 numbers below.
    pub group_stage: Option<bool>,
    pub num_groups: Option<i64>,
    pub qualifiers_per_group: Option<i64>,
    pub group_legs: Option<i64>,
    pub starts_at: Option<String>,
    pub patch_id: Option<i64>,
    /// Omitted fields keep the legacy shape: single-leg knockout, no third place.
    pub final_format: Option<String>,
    pub knockout_legs: Option<i64>,
    pub final_legs: Option<i64>,
    pub final_league_legs: Option<i64>,
    pub third_place: Option<bool>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidNewTournament {
    pub name: String,
    pub format: TournamentFormat,
    pub starts_at_epoch: Option<i64>,
    pub patch_id: Option<i64>,
}

/// Out-of-range numbers map to 0 so the format validator rejects them with its own message.
fn small(v: i64) -> u8 {
    u8::try_from(v).unwrap_or(0)
}

fn parse_format(b: &NewTournamentBody) -> Result<TournamentFormat, AppError> {
    if b.group_stage == Some(false) {
        return parse_knockout_only(b);
    }
    let required = |v: Option<i64>, msg: &str| v.ok_or_else(|| invalid(msg));
    let one = |v: Option<i64>| small(v.unwrap_or(1));
    let kind = b.final_format.as_deref().unwrap_or("knockout");
    let final_phase = FinalPhase::from_columns(
        kind,
        one(b.knockout_legs),
        one(b.final_legs),
        one(b.final_league_legs),
        b.third_place.unwrap_or(false),
    )
    .ok_or_else(|| invalid("finalFormat must be none, knockout or league"))?;
    let format = TournamentFormat {
        phase1: Phase1 {
            num_groups: small(required(b.num_groups, "numGroups is required")?),
            qualifiers_per_group: small(required(
                b.qualifiers_per_group,
                "qualifiersPerGroup is required",
            )?),
            legs: small(required(b.group_legs, "groupLegs is required")?),
        },
        final_phase,
        group_stage: true,
    };
    format.validate().map_err(|e| invalid(e.0))?;
    Ok(format)
}

fn parse_knockout_only(b: &NewTournamentBody) -> Result<TournamentFormat, AppError> {
    if b.final_format.as_deref().is_some_and(|k| k != "knockout") {
        return Err(invalid(
            "a tournament without a group stage must be a knockout",
        ));
    }
    if b.final_league_legs.is_some() {
        return Err(invalid("finalLeagueLegs does not apply to a knockout"));
    }
    let one = |v: Option<i64>| small(v.unwrap_or(1));
    let format = TournamentFormat::knockout_only(
        one(b.knockout_legs),
        one(b.final_legs),
        b.third_place.unwrap_or(false),
    );
    format.validate().map_err(|e| invalid(e.0))?;
    Ok(format)
}

pub fn validate_new(b: NewTournamentBody) -> Result<ValidNewTournament, AppError> {
    let name = b.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(invalid("name must be 1-100 characters"));
    }
    let format = parse_format(&b)?;
    let starts_at_epoch = match b.starts_at.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(raw) => {
            Some(parse_iso_epoch(raw).ok_or_else(|| invalid("startsAt is not a valid ISO date"))?)
        }
    };
    if b.patch_id.is_some_and(|p| p < 1) {
        return Err(invalid("patchId must be a positive integer"));
    }
    Ok(ValidNewTournament {
        name,
        format,
        starts_at_epoch,
        patch_id: b.patch_id,
    })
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
            group_stage: None,
            num_groups: Some(2),
            qualifiers_per_group: Some(2),
            group_legs: Some(1),
            starts_at: None,
            patch_id: None,
            final_format: None,
            knockout_legs: None,
            final_legs: None,
            final_league_legs: None,
            third_place: None,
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
            Box::new(|b| b.num_groups = Some(0)),
            Box::new(|b| b.num_groups = Some(9)),
            Box::new(|b| b.qualifiers_per_group = Some(0)),
            Box::new(|b| b.qualifiers_per_group = Some(5)),
            Box::new(|b| b.group_legs = Some(3)),
            Box::new(|b| {
                b.num_groups = Some(1);
                b.qualifiers_per_group = Some(1);
            }),
            Box::new(|b| b.starts_at = Some("soon".into())),
            Box::new(|b| b.patch_id = Some(0)),
        ];
        for mutate in cases {
            let mut b = body();
            mutate(&mut b);
            assert!(matches!(validate_new(b), Err(AppError::Unprocessable(_))));
        }
    }

    #[test]
    fn group_stage_numbers_are_required_unless_knockout_only() {
        let mut b = body();
        b.num_groups = None;
        assert!(matches!(validate_new(b), Err(AppError::Unprocessable(_))));
        let mut b = body();
        b.group_stage = Some(false);
        b.num_groups = None;
        b.qualifiers_per_group = None;
        b.group_legs = None;
        let v = validate_new(b).unwrap();
        assert!(!v.format.group_stage);
    }

    #[test]
    fn knockout_only_rejects_contradictory_final_format() {
        let cases: Vec<Mutation> = vec![
            Box::new(|b| b.final_format = Some("league".into())),
            Box::new(|b| b.final_format = Some("none".into())),
            Box::new(|b| b.final_league_legs = Some(2)),
            Box::new(|b| b.knockout_legs = Some(3)),
        ];
        for mutate in cases {
            let mut b = body();
            b.group_stage = Some(false);
            mutate(&mut b);
            assert!(matches!(validate_new(b), Err(AppError::Unprocessable(_))));
        }
        let mut b = body();
        b.group_stage = Some(false);
        b.final_format = Some("knockout".into());
        b.third_place = Some(true);
        assert!(validate_new(b).is_ok());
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
