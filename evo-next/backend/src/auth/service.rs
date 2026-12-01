use std::net::IpAddr;
use std::sync::OnceLock;

use axum::http::HeaderMap;

use crate::error::AppError;

pub const BCRYPT_COST: u32 = 10;
const MAX_NAME_LEN: usize = 20;
const MAX_EMAIL_LEN: usize = 50;
// Same password the player types in PES6 and the legacy site had no minimum: only reject empty.
const MIN_PASSWORD_BYTES: usize = 1;
/// bcrypt silently ignores bytes past 72, so longer inputs would be a false sense of entropy.
const MAX_PASSWORD_BYTES: usize = 72;

pub fn validate_name(name: &str) -> Result<(), AppError> {
    let ok = (1..=MAX_NAME_LEN).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(AppError::Unprocessable(
            "name must be 1-20 characters: letters, digits, '_', '.' or '-'".into(),
        ))
    }
}

pub fn validate_password(password: &str) -> Result<(), AppError> {
    let len = password.len();
    if !(MIN_PASSWORD_BYTES..=MAX_PASSWORD_BYTES).contains(&len) || password.contains('\0') {
        return Err(AppError::Unprocessable(
            "password must be 1-72 bytes and contain no NUL".into(),
        ));
    }
    Ok(())
}

/// Returns the trimmed address, or None when the field is absent or blank.
pub fn validate_email(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(email) = raw.map(str::trim).filter(|e| !e.is_empty()) else {
        return Ok(None);
    };
    let well_formed = email.len() <= MAX_EMAIL_LEN
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && email.split_once('@').is_some_and(|(l, d)| {
            !l.is_empty()
                && !d.contains('@')
                && d.contains('.')
                && !d.starts_with('.')
                && !d.ends_with('.')
        });
    if well_formed {
        Ok(Some(email.to_string()))
    } else {
        Err(AppError::Unprocessable("email address is not valid".into()))
    }
}

/// `$2y$` so legacy PHP `password_verify` accepts rows written by this service.
pub fn hash_password(password: &str) -> Result<Vec<u8>, AppError> {
    let parts = bcrypt::hash_with_result(password, BCRYPT_COST)
        .map_err(|e| AppError::Internal(format!("bcrypt hash failed: {e}")))?;
    Ok(parts.format_for_version(bcrypt::Version::TwoY).into_bytes())
}

pub fn verify_password(password: &str, stored: &[u8]) -> bool {
    std::str::from_utf8(stored)
        .ok()
        .and_then(|h| bcrypt::verify(password, h).ok())
        .unwrap_or(false)
}

/// Verifies against a throwaway hash so unknown users cost the same as wrong passwords.
pub fn dummy_verify(password: &str) {
    static DUMMY: OnceLock<Vec<u8>> = OnceLock::new();
    let hash = DUMMY.get_or_init(|| hash_password("dummy-password-for-timing").unwrap_or_default());
    let _ = verify_password(password, hash);
}

// bcrypt at cost 10 is ~50ms of CPU; keeping it off the async workers protects other requests.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Internal(format!("blocking task failed: {e}")))
}

pub async fn hash_password_async(password: String) -> Result<Vec<u8>, AppError> {
    blocking(move || hash_password(&password)).await?
}

pub async fn verify_password_async(password: String, stored: Vec<u8>) -> Result<bool, AppError> {
    blocking(move || verify_password(&password, &stored)).await
}

pub async fn dummy_verify_async(password: String) -> Result<(), AppError> {
    blocking(move || dummy_verify(&password)).await
}

/// First X-Forwarded-For hop if it parses as an IP; spoofable without a trusted proxy,
/// so it feeds rate limiting and bookkeeping only, never authorization.
pub fn client_ip(headers: &HeaderMap) -> Option<IpAddr> {
    headers
        .get("x-forwarded-for")?
        .to_str()
        .ok()?
        .split(',')
        .next()?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_rules() {
        for ok in ["a", "Bryan_1", "x.y-z", &"a".repeat(20)] {
            assert!(validate_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", &"a".repeat(21), "has space", "ni\u{f1}o", "a'b", "a;b"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn password_rules_are_byte_based() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password(&"a".repeat(72)).is_ok());
        // Same password the player types in PES6; the legacy site had no minimum.
        assert!(validate_password("pes2006").is_ok());
        assert!(validate_password("a").is_ok());
        assert!(validate_password("").is_err());
        assert!(validate_password(&"a".repeat(73)).is_err());
        // 37 two-byte chars = 74 bytes: short in chars, over the bcrypt limit in bytes.
        assert!(validate_password(&"\u{f1}".repeat(37)).is_err());
        assert!(validate_password("abcdefg\0h").is_err());
    }

    #[test]
    fn email_rules() {
        assert_eq!(validate_email(None).unwrap(), None);
        assert_eq!(validate_email(Some("  ")).unwrap(), None);
        assert_eq!(
            validate_email(Some(" a@b.co ")).unwrap().as_deref(),
            Some("a@b.co")
        );
        for bad in [
            "nope",
            "a@b",
            "@b.co",
            "a@@b.co",
            "a b@c.co",
            "a@.co",
            &format!("{}@b.co", "a".repeat(50)),
        ] {
            assert!(validate_email(Some(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn hash_is_2y_and_verifies() {
        let h = hash_password("correct horse").unwrap();
        assert_eq!(h.len(), 60);
        assert!(h.starts_with(b"$2y$10$"));
        assert!(verify_password("correct horse", &h));
        assert!(!verify_password("wrong", &h));
        assert!(!verify_password("x", b"garbage"));
    }

    #[test]
    fn verifies_legacy_php_hash() {
        // Generated by PHP: password_hash('secret123', PASSWORD_DEFAULT) (cost 12).
        let legacy = b"$2y$12$85jXJvrmvXxN659SIIXBqOpLjFaq5nt1bj7McqazQ3MCjjkkmy1QC";
        assert!(verify_password("secret123", legacy));
        assert!(!verify_password("secret124", legacy));
    }

    #[test]
    fn client_ip_takes_first_valid_hop() {
        let mut h = HeaderMap::new();
        assert_eq!(client_ip(&h), None);
        h.insert("x-forwarded-for", "203.0.113.7, 10.0.0.1".parse().unwrap());
        assert_eq!(client_ip(&h), Some("203.0.113.7".parse().unwrap()));
        h.insert("x-forwarded-for", "not-an-ip, 10.0.0.1".parse().unwrap());
        assert_eq!(client_ip(&h), None);
        h.insert("x-forwarded-for", "2001:db8::1".parse().unwrap());
        assert_eq!(client_ip(&h), Some("2001:db8::1".parse().unwrap()));
    }
}
