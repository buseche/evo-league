//! Request bodies and the pure validation rules for lobbies. Failures are 422 with fixed
//! messages; uniqueness and limits depend on stored state and live in the service.
use std::collections::HashSet;

use serde::Deserialize;

use crate::error::AppError;

pub const MAX_NAME_CHARS: usize = 48;
/// Canonical division order; Sixserver relies on this exact spelling and order.
const DIVISIONS: [&str; 5] = ["A", "3B", "3A", "2", "1"];

fn invalid(msg: &str) -> AppError {
    AppError::Unprocessable(msg.to_string())
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyBody {
    pub name: String,
    #[serde(rename = "type")]
    pub lobby_type: String,
    #[serde(default = "yes")]
    pub show_matches: bool,
    #[serde(default = "yes")]
    pub check_roster_hash: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LobbyInput {
    pub name: String,
    pub lobby_type: String,
    pub show_matches: bool,
    pub check_roster_hash: bool,
}

impl LobbyBody {
    pub fn validate(self) -> Result<LobbyInput, AppError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            return Err(invalid("name must be 1-48 characters"));
        }
        Ok(LobbyInput {
            name: name.to_string(),
            lobby_type: canonical_type(&self.lobby_type)?,
            show_matches: self.show_matches,
            check_roster_hash: self.check_roster_hash,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct OrderBody {
    pub ids: Vec<i64>,
}

#[derive(Debug, Deserialize)]
pub struct RestartBody {
    pub confirm: bool,
}

/// `open`, `noStats`, or a non-empty duplicate-free subset of the divisions, rewritten in
/// canonical order so equal sets always compare equal.
pub fn canonical_type(raw: &str) -> Result<String, AppError> {
    let raw = raw.trim();
    if raw == "open" || raw == "noStats" {
        return Ok(raw.to_string());
    }
    let mut seen = HashSet::new();
    for token in raw.split(',').map(str::trim) {
        if !DIVISIONS.contains(&token) {
            return Err(invalid(
                "type must be open, noStats or divisions A,3B,3A,2,1",
            ));
        }
        if !seen.insert(token) {
            return Err(invalid("type lists a division twice"));
        }
    }
    let ordered: Vec<&str> = DIVISIONS
        .iter()
        .copied()
        .filter(|d| seen.contains(d))
        .collect();
    Ok(ordered.join(","))
}

/// The requested ids must be exactly the stored set, each once.
pub fn validate_order(current: &[i64], requested: &[i64]) -> Result<(), AppError> {
    let wanted: HashSet<i64> = current.iter().copied().collect();
    let got: HashSet<i64> = requested.iter().copied().collect();
    if requested.len() != current.len() || got.len() != requested.len() || got != wanted {
        return Err(invalid("ids must list every lobby exactly once"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(name: &str, ty: &str) -> LobbyBody {
        LobbyBody {
            name: name.into(),
            lobby_type: ty.into(),
            show_matches: true,
            check_roster_hash: true,
        }
    }

    #[test]
    fn keywords_pass_through() {
        assert_eq!(canonical_type("open").unwrap(), "open");
        assert_eq!(canonical_type(" noStats ").unwrap(), "noStats");
    }

    #[test]
    fn divisions_are_reordered_canonically() {
        assert_eq!(canonical_type("1,A,2").unwrap(), "A,2,1");
        assert_eq!(canonical_type("3A, 3B").unwrap(), "3B,3A");
        assert_eq!(canonical_type("2").unwrap(), "2");
    }

    #[test]
    fn invalid_types_are_rejected() {
        for bad in [
            "",
            ",",
            "A,",
            "A,A",
            "a",
            "B",
            "open,A",
            "noStats,A",
            "A;3B",
            "OPEN",
        ] {
            assert!(canonical_type(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn name_is_trimmed_and_bounded() {
        assert_eq!(body("  Pro  ", "open").validate().unwrap().name, "Pro");
        assert!(body("   ", "open").validate().is_err());
        assert!(body(&"x".repeat(49), "open").validate().is_err());
        assert!(body(&"x".repeat(48), "open").validate().is_ok());
        assert!(body(&"ñ".repeat(48), "open").validate().is_ok());
    }

    #[test]
    fn flags_default_to_true() {
        let b: LobbyBody = serde_json::from_str(r#"{"name":"a","type":"open"}"#).unwrap();
        assert!(b.show_matches && b.check_roster_hash);
    }

    #[test]
    fn order_must_match_the_stored_set() {
        assert!(validate_order(&[1, 2, 3], &[3, 1, 2]).is_ok());
        for bad in [
            vec![1, 2],
            vec![1, 2, 2],
            vec![1, 2, 4],
            vec![1, 2, 3, 3],
            vec![],
        ] {
            assert!(validate_order(&[1, 2, 3], &bad).is_err(), "{bad:?}");
        }
    }
}
