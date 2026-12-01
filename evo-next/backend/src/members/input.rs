//! Request parsing and validation. Everything malformed is 422 with a fixed message.
use std::collections::HashMap;

use serde::Deserialize;

use crate::access::input::parse_page;
use crate::error::AppError;
use crate::tournaments::input::like_pattern;

const DEFAULT_LIMIT: i64 = 20;
const MAX_LIMIT: i64 = 50;
pub const MAX_REJECT_REASON: usize = 50;
pub const MAX_SANCTION_REASON: usize = 100;
const MAX_FORUM_LINK: usize = 200;
const MAX_DAYS: i64 = 3650;
const SECS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    All,
    Only(&'static str),
}

pub struct ListParams {
    pub status: StatusFilter,
    pub pattern: Option<String>,
    pub cursor: Option<i64>,
    pub limit: i64,
}

fn parse_status(raw: Option<&str>) -> Result<StatusFilter, AppError> {
    match raw {
        None | Some("all") => Ok(StatusFilter::All),
        Some("pending") => Ok(StatusFilter::Only("pending")),
        Some("active") => Ok(StatusFilter::Only("active")),
        Some("banned") => Ok(StatusFilter::Only("banned")),
        Some("rejected") => Ok(StatusFilter::Only("rejected")),
        Some(_) => Err(AppError::Unprocessable(
            "status must be pending, active, banned, rejected or all".into(),
        )),
    }
}

pub fn parse_list(q: &HashMap<String, String>) -> Result<ListParams, AppError> {
    let status = parse_status(q.get("status").map(String::as_str))?;
    let (cursor, limit) = parse_page(
        q.get("cursor").map(String::as_str),
        q.get("limit").map(String::as_str),
        DEFAULT_LIMIT,
        MAX_LIMIT,
    )?;
    Ok(ListParams {
        status,
        pattern: q.get("q").and_then(|v| like_pattern(v)),
        cursor,
        limit,
    })
}

#[derive(Deserialize)]
pub struct RejectBody {
    pub reason: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SanctionBody {
    pub reason: String,
    pub days: Option<i64>,
    pub forum_link: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Sanction {
    pub reason: String,
    pub days: Option<u32>,
    pub forum_link: Option<String>,
}

/// The legacy tables are utf8 (3-byte): a 4-byte character would make strict MySQL fail the
/// insert with a 500, so it is rejected up front.
fn fits_legacy_charset(s: &str) -> bool {
    s.chars().all(|c| (c as u32) <= 0xFFFF)
}

pub fn validate_reason(raw: &str, max: usize) -> Result<String, AppError> {
    let reason = raw.trim();
    let len = reason.chars().count();
    if len == 0 || len > max {
        return Err(AppError::Unprocessable(format!(
            "reason must be 1 to {max} characters"
        )));
    }
    if !fits_legacy_charset(reason) {
        return Err(AppError::Unprocessable(
            "reason contains unsupported characters".into(),
        ));
    }
    Ok(reason.to_string())
}

fn validate_forum_link(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(link) = raw.map(str::trim).filter(|l| !l.is_empty()) else {
        return Ok(None);
    };
    let scheme_ok = link.starts_with("http://") || link.starts_with("https://");
    if !scheme_ok || link.chars().count() > MAX_FORUM_LINK || !fits_legacy_charset(link) {
        return Err(AppError::Unprocessable(
            "forumLink must be an http(s) URL of at most 200 characters".into(),
        ));
    }
    Ok(Some(link.to_string()))
}

pub fn validate_sanction(body: SanctionBody) -> Result<Sanction, AppError> {
    let reason = validate_reason(&body.reason, MAX_SANCTION_REASON)?;
    let days = match body.days {
        None => None,
        Some(d) if (1..=MAX_DAYS).contains(&d) => u32::try_from(d).ok(),
        Some(_) => {
            return Err(AppError::Unprocessable(format!(
                "days must be an integer between 1 and {MAX_DAYS}"
            )))
        }
    };
    let forum_link = validate_forum_link(body.forum_link.as_deref())?;
    Ok(Sanction {
        reason,
        days,
        forum_link,
    })
}

/// Unix expiry for the legacy `expireDate` column; 0 is the legacy marker for permanent.
pub fn expire_date(now: i64, days: Option<u32>) -> i64 {
    days.map_or(0, |d| now + i64::from(d) * SECS_PER_DAY)
}

/// Audit details: the reason plus the duration, never the forum link.
pub fn sanction_details(reason: &str, days: Option<u32>) -> String {
    match days {
        Some(d) => format!("{reason}; {d}d"),
        None => format!("{reason}; permanent"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(reason: &str, days: Option<i64>, link: Option<&str>) -> SanctionBody {
        SanctionBody {
            reason: reason.into(),
            days,
            forum_link: link.map(String::from),
        }
    }

    fn query(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn list_defaults_and_filters() {
        let p = parse_list(&query(&[])).unwrap();
        assert_eq!(
            (p.status, p.limit, p.cursor, p.pattern),
            (StatusFilter::All, 20, None, None)
        );
        let p = parse_list(&query(&[
            ("status", "banned"),
            ("q", "a_b"),
            ("limit", "5"),
        ]))
        .unwrap();
        assert_eq!(p.status, StatusFilter::Only("banned"));
        assert_eq!(p.pattern.as_deref(), Some("%a\\_b%"));
        assert_eq!(p.limit, 5);
    }

    #[test]
    fn list_rejects_bad_params() {
        for (k, v) in [
            ("status", "nope"),
            ("status", "Pending"),
            ("limit", "0"),
            ("limit", "51"),
            ("cursor", "0"),
            ("cursor", "x"),
        ] {
            assert!(parse_list(&query(&[(k, v)])).is_err(), "{k}={v}");
        }
    }

    #[test]
    fn sanction_trims_and_bounds() {
        let s = validate_sanction(body("  cheating ", Some(7), Some(" https://f.org/t "))).unwrap();
        assert_eq!(
            s,
            Sanction {
                reason: "cheating".into(),
                days: Some(7),
                forum_link: Some("https://f.org/t".into())
            }
        );
        assert!(validate_sanction(body("x", Some(1), None)).is_ok());
        assert!(validate_sanction(body("x", Some(3650), None)).is_ok());
        assert_eq!(validate_sanction(body("x", None, None)).unwrap().days, None);
        for d in [0, -1, 3651] {
            assert!(validate_sanction(body("x", Some(d), None)).is_err(), "{d}");
        }
    }

    #[test]
    fn reason_length_counts_characters_after_trim() {
        assert!(validate_reason("   ", 100).is_err());
        assert!(validate_reason(&"ñ".repeat(100), 100).is_ok());
        assert!(validate_reason(&"ñ".repeat(101), 100).is_err());
        assert!(validate_reason(&"a".repeat(51), MAX_REJECT_REASON).is_err());
        assert!(validate_reason("bad \u{1F600}", 100).is_err());
    }

    #[test]
    fn forum_link_needs_http_scheme_and_blank_is_absent() {
        for bad in [
            "ftp://x.org",
            "javascript:alert(1)",
            "x.org",
            "HTTP://x.org",
        ] {
            assert!(
                validate_sanction(body("x", None, Some(bad))).is_err(),
                "{bad}"
            );
        }
        let long = format!("https://x.org/{}", "a".repeat(200));
        assert!(validate_sanction(body("x", None, Some(&long))).is_err());
        let blank = validate_sanction(body("x", None, Some("  "))).unwrap();
        assert_eq!(blank.forum_link, None);
    }

    #[test]
    fn expiry_math_and_details() {
        assert_eq!(expire_date(1_000, None), 0);
        assert_eq!(expire_date(1_000, Some(1)), 1_000 + 86_400);
        assert_eq!(expire_date(0, Some(3650)), 3650 * 86_400);
        assert_eq!(sanction_details("rude", Some(7)), "rude; 7d");
        assert_eq!(sanction_details("rude", None), "rude; permanent");
    }
}
