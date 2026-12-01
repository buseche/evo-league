//! Query-parameter rules for the upload endpoints. Failures are 422 with fixed messages.
use std::collections::HashMap;

use crate::error::AppError;

const MAX_NAME: usize = 100;

fn invalid(msg: &str) -> AppError {
    AppError::Unprocessable(msg.to_string())
}

#[derive(Debug, PartialEq, Eq)]
pub struct ImportParams {
    pub name: String,
    pub six_patch_hash: Option<String>,
}

pub fn validate_name(raw: Option<&str>) -> Result<String, AppError> {
    let name = raw.unwrap_or("").trim();
    if name.is_empty() || name.chars().count() > MAX_NAME {
        return Err(invalid("name must be 1-100 characters"));
    }
    Ok(name.to_string())
}

/// Empty means "not provided"; otherwise exactly 32 hex digits, stored lowercase.
pub fn normalize_hash(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let raw = raw.map(str::trim).unwrap_or("");
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.len() != 32 || !raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid("sixPatchHash must be 32 hexadecimal characters"));
    }
    Ok(Some(raw.to_ascii_lowercase()))
}

pub fn import_params(q: &HashMap<String, String>) -> Result<ImportParams, AppError> {
    Ok(ImportParams {
        name: validate_name(q.get("name").map(String::as_str))?,
        six_patch_hash: normalize_hash(q.get("sixPatchHash").map(String::as_str))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_rules() {
        assert_eq!(validate_name(Some("  PES Patch ")).unwrap(), "PES Patch");
        assert!(validate_name(None).is_err());
        assert!(validate_name(Some("   ")).is_err());
        assert!(validate_name(Some(&"x".repeat(101))).is_err());
        assert!(validate_name(Some(&"x".repeat(100))).is_ok());
    }

    #[test]
    fn hash_rules() {
        let h = "ABCDEF0123456789abcdef0123456789";
        assert_eq!(normalize_hash(Some(h)).unwrap().unwrap(), h.to_lowercase());
        assert_eq!(normalize_hash(None).unwrap(), None);
        assert_eq!(normalize_hash(Some("  ")).unwrap(), None);
        for bad in ["abc", &"g".repeat(32), &"a".repeat(33)] {
            assert!(normalize_hash(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn params_collect_both() {
        let q: HashMap<String, String> = [("name", "P"), ("sixPatchHash", "")]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let p = import_params(&q).unwrap();
        assert_eq!((p.name.as_str(), p.six_patch_hash), ("P", None));
    }
}
