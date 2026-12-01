//! JSON upload: `{"teams": [...], "players": [...]}` (players optional).
use serde::Deserialize;

use super::validate::{checked_index, invalid, parse_kind};
use crate::error::AppError;
use crate::patches::option_file::{OptionFileData, ParsedPlayer, ParsedTeam, TeamKind};

#[derive(Deserialize)]
struct Body {
    teams: Vec<JsonTeam>,
    #[serde(default)]
    players: Vec<JsonPlayer>,
}

#[derive(Deserialize)]
struct JsonTeam {
    index: i64,
    name: String,
    abbr: Option<String>,
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct JsonPlayer {
    index: i64,
    name: String,
    shirt_name: Option<String>,
    team_index: Option<i64>,
}

fn team_index(v: i64) -> Result<u32, AppError> {
    checked_index(v)
        .ok_or_else(|| invalid("team and player indexes must be integers from 0 to 2147483647"))
}

fn convert_team(t: JsonTeam) -> Result<ParsedTeam, AppError> {
    let kind = match t.kind.as_deref() {
        None => TeamKind::Club,
        Some(raw) => {
            parse_kind(raw).ok_or_else(|| invalid("team kind must be club or national"))?
        }
    };
    Ok(ParsedTeam {
        index: team_index(t.index)?,
        name: t.name,
        abbr: t.abbr.unwrap_or_default(),
        kind,
    })
}

fn convert_player(p: JsonPlayer) -> Result<ParsedPlayer, AppError> {
    Ok(ParsedPlayer {
        index: team_index(p.index)?,
        name: p.name,
        shirt_name: p.shirt_name.unwrap_or_default(),
        team_index: p.team_index.map(team_index).transpose()?,
    })
}

pub fn parse_json(bytes: &[u8]) -> Result<OptionFileData, AppError> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let body: Body = serde_json::from_slice(bytes).map_err(|_| {
        invalid("body is not valid JSON of the form {\"teams\": [...], \"players\": [...]}")
    })?;
    Ok(OptionFileData {
        teams: body
            .teams
            .into_iter()
            .map(convert_team)
            .collect::<Result<_, _>>()?,
        players: body
            .players
            .into_iter()
            .map(convert_player)
            .collect::<Result<_, _>>()?,
        warnings: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_teams_and_players_with_defaults() {
        let raw = br#"{"teams":[{"index":5,"name":"A"},{"index":6,"name":"B","abbr":"BB","kind":"national"}],
            "players":[{"index":1,"name":"P","shirtName":"PP","teamIndex":5},{"index":2,"name":"Q"}]}"#;
        let d = parse_json(raw).unwrap();
        assert_eq!(d.teams[0].kind, TeamKind::Club);
        assert_eq!(d.teams[1].kind, TeamKind::National);
        assert_eq!(d.teams[1].abbr, "BB");
        assert_eq!(d.players[0].team_index, Some(5));
        assert_eq!(d.players[1].shirt_name, "");
    }

    #[test]
    fn players_are_optional_and_bom_is_stripped() {
        let mut raw = vec![0xEF, 0xBB, 0xBF];
        raw.extend_from_slice(br#"{"teams":[{"index":0,"name":"A"}]}"#);
        assert!(parse_json(&raw).unwrap().players.is_empty());
    }

    #[test]
    fn rejects_bad_shapes_without_leaking_serde_text() {
        let cases: [&[u8]; 7] = [
            b"",
            b"[]",
            br#"{"players":[]}"#,
            br#"{"teams":[{"index":"x","name":"A"}]}"#,
            br#"{"teams":[{"index":-1,"name":"A"}]}"#,
            br#"{"teams":[{"index":1,"name":"A","kind":"classic"}]}"#,
            br#"{"teams":[{"index":1,"name":"A"}],"players":[{"index":1,"name":"P","teamIndex":4294967296}]}"#,
        ];
        for raw in cases {
            match parse_json(raw) {
                Err(AppError::Unprocessable(m)) => {
                    assert!(!m.contains("serde") && !m.contains("line 1"))
                }
                other => panic!("expected 422, got {other:?}"),
            }
        }
    }
}
