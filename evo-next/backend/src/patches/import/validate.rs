//! Format-independent rules every upload must satisfy before it reaches the database. Failures
//! are 422 messages that name the offending index but never echo raw input.
use std::collections::HashSet;

use crate::error::AppError;
use crate::patches::option_file::{OptionFileData, TeamKind};

pub const MAX_TEAMS: usize = 1000;
pub const MAX_PLAYERS: usize = 20_000;
pub const MAX_WARNINGS: usize = 50;
const MAX_NAME: usize = 96;
const MAX_ABBR: usize = 16;
const MAX_SHIRT: usize = 32;

pub fn invalid(msg: impl Into<String>) -> AppError {
    AppError::Unprocessable(msg.into())
}

/// Indexes are stored unsigned but entries reference them through a signed column, so the
/// usable range is 0..=i32::MAX.
pub fn checked_index(value: i64) -> Option<u32> {
    i32::try_from(value)
        .ok()
        .and_then(|v| u32::try_from(v).ok())
}

pub fn parse_kind(raw: &str) -> Option<TeamKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "club" => Some(TeamKind::Club),
        "national" => Some(TeamKind::National),
        _ => None,
    }
}

fn check_text(
    label: &str,
    index: u32,
    value: &mut String,
    max: usize,
    required: bool,
) -> Result<(), AppError> {
    *value = value.trim().to_string();
    let len = value.chars().count();
    if len > max || (required && len == 0) {
        let range = if required { "1" } else { "0" };
        return Err(invalid(format!(
            "{label} {index}: must be {range}-{max} characters"
        )));
    }
    Ok(())
}

/// Name/abbreviation rules shared by uploads and the single-team rename.
pub fn validate_team_text(
    index: u32,
    name: &str,
    abbr: &str,
) -> Result<(String, String), AppError> {
    let (mut name, mut abbr) = (name.to_string(), abbr.to_string());
    check_text("team name", index, &mut name, MAX_NAME, true)?;
    check_text("team abbreviation", index, &mut abbr, MAX_ABBR, false)?;
    Ok((name, abbr))
}

fn validate_teams(data: &mut OptionFileData) -> Result<HashSet<u32>, AppError> {
    if data.teams.is_empty() {
        return Err(invalid("the upload contains no teams"));
    }
    if data.teams.len() > MAX_TEAMS {
        return Err(invalid(format!("too many teams (maximum {MAX_TEAMS})")));
    }
    let mut seen = HashSet::new();
    for t in &mut data.teams {
        if !seen.insert(t.index) {
            return Err(invalid(format!("team index {} is duplicated", t.index)));
        }
        check_text("team name", t.index, &mut t.name, MAX_NAME, true)?;
        check_text("team abbreviation", t.index, &mut t.abbr, MAX_ABBR, false)?;
    }
    Ok(seen)
}

fn validate_players(data: &mut OptionFileData, teams: &HashSet<u32>) -> Result<(), AppError> {
    if data.players.len() > MAX_PLAYERS {
        return Err(invalid(format!("too many players (maximum {MAX_PLAYERS})")));
    }
    let mut seen = HashSet::new();
    for p in &mut data.players {
        if !seen.insert(p.index) {
            return Err(invalid(format!("player index {} is duplicated", p.index)));
        }
        check_text("player name", p.index, &mut p.name, MAX_NAME, true)?;
        check_text(
            "player shirt name",
            p.index,
            &mut p.shirt_name,
            MAX_SHIRT,
            false,
        )?;
        if let Some(team) = p.team_index.filter(|t| !teams.contains(t)) {
            return Err(invalid(format!(
                "player {} references unknown team {team}",
                p.index
            )));
        }
    }
    Ok(())
}

pub fn cap_warnings(warnings: &mut Vec<String>) {
    if warnings.len() > MAX_WARNINGS {
        let omitted = warnings.len() - MAX_WARNINGS;
        warnings.truncate(MAX_WARNINGS);
        warnings.push(format!("{omitted} more warnings omitted"));
    }
}

pub fn validate(mut data: OptionFileData) -> Result<OptionFileData, AppError> {
    let teams = validate_teams(&mut data)?;
    validate_players(&mut data, &teams)?;
    cap_warnings(&mut data.warnings);
    Ok(data)
}

/// Option files can place a player in a squad whose club slot is unnamed; that is a data quirk
/// of the file, not a client error, so the link is dropped and reported as a warning.
pub fn clear_unknown_player_teams(data: &mut OptionFileData) {
    let known: HashSet<u32> = data.teams.iter().map(|t| t.index).collect();
    let mut cleared = 0usize;
    for p in &mut data.players {
        if p.team_index.is_some_and(|t| !known.contains(&t)) {
            p.team_index = None;
            cleared += 1;
        }
    }
    if cleared > 0 {
        data.warnings.push(format!(
            "{cleared} players referenced unnamed teams and were left without a team"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patches::option_file::{ParsedPlayer, ParsedTeam};

    fn team(index: u32, name: &str) -> ParsedTeam {
        ParsedTeam {
            index,
            name: name.into(),
            abbr: String::new(),
            kind: TeamKind::Club,
        }
    }

    fn player(index: u32, team_index: Option<u32>) -> ParsedPlayer {
        ParsedPlayer {
            index,
            name: "P".into(),
            shirt_name: String::new(),
            team_index,
        }
    }

    fn data(teams: Vec<ParsedTeam>, players: Vec<ParsedPlayer>) -> OptionFileData {
        OptionFileData {
            teams,
            players,
            warnings: Vec::new(),
        }
    }

    fn message(r: Result<OptionFileData, AppError>) -> String {
        match r {
            Err(AppError::Unprocessable(m)) => m,
            other => panic!("expected 422, got {other:?}"),
        }
    }

    #[test]
    fn accepts_and_trims() {
        let ok = validate(data(vec![team(1, "  Boca  ")], vec![player(7, Some(1))])).unwrap();
        assert_eq!(ok.teams[0].name, "Boca");
    }

    #[test]
    fn rejects_duplicates_and_unknown_team() {
        assert!(
            message(validate(data(vec![team(1, "A"), team(1, "B")], vec![])))
                .contains("team index 1")
        );
        let dup = data(vec![team(1, "A")], vec![player(2, None), player(2, None)]);
        assert!(message(validate(dup)).contains("player index 2"));
        let bad = data(vec![team(1, "A")], vec![player(3, Some(9))]);
        let m = message(validate(bad));
        assert!(m.contains("player 3") && m.contains("team 9"));
    }

    #[test]
    fn rejects_bad_text_and_empty_and_caps() {
        assert!(validate(data(vec![], vec![])).is_err());
        assert!(validate(data(vec![team(1, "   ")], vec![])).is_err());
        assert!(validate(data(vec![team(1, &"x".repeat(97))], vec![])).is_err());
        let mut long_abbr = team(1, "A");
        long_abbr.abbr = "y".repeat(17);
        assert!(validate(data(vec![long_abbr], vec![])).is_err());
        let many: Vec<_> = (0..1001).map(|i| team(i, "T")).collect();
        assert!(validate(data(many, vec![])).is_err());
        let players: Vec<_> = (0..20_001).map(|i| player(i, None)).collect();
        assert!(validate(data(vec![team(1, "A")], players)).is_err());
    }

    #[test]
    fn name_limit_counts_characters_not_bytes() {
        let name = "ñ".repeat(96);
        assert!(validate(data(vec![team(1, &name)], vec![])).is_ok());
    }

    #[test]
    fn index_range_and_kind() {
        assert_eq!(checked_index(0), Some(0));
        assert_eq!(checked_index(i64::from(i32::MAX)), Some(i32::MAX as u32));
        assert_eq!(checked_index(-1), None);
        assert_eq!(checked_index(i64::from(i32::MAX) + 1), None);
        assert_eq!(parse_kind(" National "), Some(TeamKind::National));
        assert_eq!(parse_kind("classic"), None);
    }

    #[test]
    fn warnings_are_capped_and_unknown_teams_cleared() {
        let mut w: Vec<String> = (0..60).map(|i| i.to_string()).collect();
        cap_warnings(&mut w);
        assert_eq!(w.len(), MAX_WARNINGS + 1);
        assert!(w.last().unwrap().contains("10 more"));
        let mut d = data(
            vec![team(1, "A")],
            vec![player(1, Some(99)), player(2, Some(1))],
        );
        clear_unknown_player_teams(&mut d);
        assert_eq!(d.players[0].team_index, None);
        assert_eq!(d.players[1].team_index, Some(1));
        assert_eq!(d.warnings.len(), 1);
    }
}
