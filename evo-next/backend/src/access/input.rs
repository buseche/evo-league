use std::collections::BTreeSet;

use serde::Deserialize;

use crate::auth::roles::Role;
use crate::error::AppError;

#[derive(Deserialize)]
pub struct AssignBody {
    pub roles: Vec<String>,
}

/// Unknown keys are 422 (never silently dropped); duplicates collapse; result is sorted by key.
pub fn parse_roles(raw: &[String]) -> Result<Vec<Role>, AppError> {
    let mut set = BTreeSet::new();
    for key in raw {
        let role = Role::parse(key)
            .ok_or_else(|| AppError::Unprocessable("unknown role key".to_string()))?;
        set.insert(role.as_str());
    }
    Ok(set.into_iter().filter_map(Role::parse).collect())
}

/// Raw query strings parsed by hand: malformed values are 422, never defaulted, so a client bug
/// surfaces instead of replaying page one forever.
pub fn parse_page(
    cursor: Option<&str>,
    limit: Option<&str>,
    default_limit: i64,
    max_limit: i64,
) -> Result<(Option<i64>, i64), AppError> {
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
        None => default_limit,
        Some(raw) => match raw.parse::<i64>() {
            Ok(n) if (1..=max_limit).contains(&n) => n,
            _ => {
                return Err(AppError::Unprocessable(format!(
                    "limit must be an integer between 1 and {max_limit}"
                )))
            }
        },
    };
    Ok((cursor, limit))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn roles_are_deduplicated_sorted_and_validated() {
        let ok = parse_roles(&strs(&["organizer", "admin", "organizer"])).unwrap();
        assert_eq!(ok, vec![Role::Admin, Role::Organizer]);
        assert!(parse_roles(&[]).unwrap().is_empty());
        assert!(parse_roles(&strs(&["admin", "root"])).is_err());
        assert!(parse_roles(&strs(&["Admin"])).is_err());
    }

    #[test]
    fn page_params_bounds() {
        assert_eq!(parse_page(None, None, 20, 50).unwrap(), (None, 20));
        assert_eq!(
            parse_page(Some("7"), Some("50"), 20, 50).unwrap(),
            (Some(7), 50)
        );
        for (c, l) in [
            (Some("0"), None),
            (Some("x"), None),
            (None, Some("0")),
            (None, Some("51")),
        ] {
            assert!(parse_page(c, l, 20, 50).is_err());
        }
    }
}
