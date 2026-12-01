//! Body of PUT /entries. Accepts the current shape `{entries:[{playerId, teamIndex?}]}` and the
//! legacy `{playerIds:[..]}` (no teams). Pure validation; failures are 422.
use std::collections::HashSet;

use serde::Deserialize;

use crate::error::AppError;

const MAX_ENTRIES: usize = 256;

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::Unprocessable(msg.into())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryBody {
    pub player_id: i64,
    pub team_index: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntriesBody {
    pub entries: Option<Vec<EntryBody>>,
    pub player_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryInput {
    pub player_id: i32,
    pub team_index: Option<i32>,
}

fn player_id(raw: i64) -> Result<i32, AppError> {
    i32::try_from(raw)
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| invalid("entries contain an invalid player id"))
}

fn team_index(raw: i64) -> Result<i32, AppError> {
    i32::try_from(raw)
        .ok()
        .filter(|v| *v >= 0)
        .ok_or_else(|| invalid("entries contain an invalid team index"))
}

fn to_inputs(b: EntriesBody) -> Result<Vec<EntryBody>, AppError> {
    match (b.entries, b.player_ids) {
        (Some(_), Some(_)) => Err(invalid("send either entries or playerIds, not both")),
        (Some(entries), None) => Ok(entries),
        (None, Some(ids)) => Ok(ids
            .into_iter()
            .map(|player_id| EntryBody {
                player_id,
                team_index: None,
            })
            .collect()),
        (None, None) => Err(invalid("entries is required")),
    }
}

pub fn validate_entries(b: EntriesBody) -> Result<Vec<EntryInput>, AppError> {
    let raw = to_inputs(b)?;
    if raw.len() > MAX_ENTRIES {
        return Err(invalid("too many players"));
    }
    let (mut players, mut teams) = (HashSet::new(), HashSet::new());
    let mut out = Vec::with_capacity(raw.len());
    for e in raw {
        let pid = player_id(e.player_id)?;
        if !players.insert(pid) {
            return Err(invalid("entries contain duplicate players"));
        }
        let team = e.team_index.map(team_index).transpose()?;
        if let Some(t) = team.filter(|t| !teams.insert(*t)) {
            return Err(invalid(format!(
                "team {t} is assigned to more than one player"
            )));
        }
        out.push(EntryInput {
            player_id: pid,
            team_index: team,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy(ids: Vec<i64>) -> EntriesBody {
        EntriesBody {
            entries: None,
            player_ids: Some(ids),
        }
    }

    fn with_teams(pairs: &[(i64, Option<i64>)]) -> EntriesBody {
        let entries = pairs
            .iter()
            .map(|(p, t)| EntryBody {
                player_id: *p,
                team_index: *t,
            })
            .collect();
        EntriesBody {
            entries: Some(entries),
            player_ids: None,
        }
    }

    #[test]
    fn legacy_ids_keep_order_and_have_no_teams() {
        let ok = validate_entries(legacy(vec![3, 1, 2])).unwrap();
        let ids: Vec<i32> = ok.iter().map(|e| e.player_id).collect();
        assert_eq!(ids, vec![3, 1, 2]);
        assert!(ok.iter().all(|e| e.team_index.is_none()));
    }

    #[test]
    fn legacy_rejects_duplicates_and_bad_ids() {
        for bad in [vec![1, 1], vec![0], vec![-4], vec![i64::MAX]] {
            assert!(validate_entries(legacy(bad)).is_err());
        }
    }

    #[test]
    fn entries_carry_optional_teams() {
        let ok = validate_entries(with_teams(&[(1, Some(7)), (2, None), (3, Some(0))])).unwrap();
        assert_eq!(ok[0].team_index, Some(7));
        assert_eq!(ok[1].team_index, None);
        assert_eq!(ok[2].team_index, Some(0));
    }

    #[test]
    fn duplicate_team_is_named_and_bad_teams_rejected() {
        let err = validate_entries(with_teams(&[(1, Some(7)), (2, Some(7))])).unwrap_err();
        assert!(err.to_string().contains("team 7"));
        for bad in [-1, i64::from(i32::MAX) + 1] {
            assert!(validate_entries(with_teams(&[(1, Some(bad))])).is_err());
        }
        assert!(validate_entries(with_teams(&[(1, None), (1, None)])).is_err());
    }

    #[test]
    fn shape_rules() {
        assert!(validate_entries(EntriesBody {
            entries: None,
            player_ids: None
        })
        .is_err());
        let both = EntriesBody {
            entries: Some(vec![]),
            player_ids: Some(vec![]),
        };
        assert!(validate_entries(both).is_err());
        assert!(validate_entries(legacy(vec![])).unwrap().is_empty());
        assert!(validate_entries(legacy((1..=257).collect())).is_err());
    }
}
