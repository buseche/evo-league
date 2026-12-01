use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

pub const COOKIE_NAME: &str = "evo_session";
const TOKEN_BYTES: usize = 32;

/// 32 bytes from the OS CSPRNG, base64url so it is cookie-safe without escaping.
pub fn new_token() -> Result<String, getrandom::Error> {
    let mut buf = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut buf)?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// Only this digest is stored, so a leaked table cannot be replayed as cookies.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn session_cookie(token: &str, ttl_secs: u64, secure: bool) -> String {
    cookie(token, ttl_secs, secure)
}

pub fn clear_cookie(secure: bool) -> String {
    cookie("", 0, secure)
}

fn cookie(value: &str, max_age: u64, secure: bool) -> String {
    let mut c =
        format!("{COOKIE_NAME}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}");
    if secure {
        c.push_str("; Secure");
    }
    c
}

/// Extracts our cookie from a raw `Cookie:` header value, ignoring other cookies.
pub fn token_from_cookie_header(header: &str) -> Option<&str> {
    header
        .split(';')
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, v)| *k == COOKIE_NAME && !v.is_empty())
        .map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unique_urlsafe_and_43_chars() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn hash_is_sha256_hex_and_deterministic() {
        assert_eq!(
            hash_token("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hash_token("x"), hash_token("x"));
    }

    #[test]
    fn cookie_has_required_attributes() {
        let c = session_cookie("tok", 3600, true);
        for part in [
            "evo_session=tok",
            "HttpOnly",
            "SameSite=Strict",
            "Path=/",
            "Max-Age=3600",
            "Secure",
        ] {
            assert!(c.contains(part), "{c} missing {part}");
        }
    }

    #[test]
    fn secure_flag_is_optional() {
        assert!(!session_cookie("tok", 1, false).contains("Secure"));
    }

    #[test]
    fn clear_cookie_expires_immediately() {
        let c = clear_cookie(true);
        assert!(c.starts_with("evo_session=;") && c.contains("Max-Age=0"));
    }

    #[test]
    fn parses_cookie_among_others() {
        assert_eq!(
            token_from_cookie_header("a=1; evo_session=tok; b=2"),
            Some("tok")
        );
        assert_eq!(token_from_cookie_header("a=1"), None);
        assert_eq!(token_from_cookie_header("evo_session="), None);
        assert_eq!(token_from_cookie_header("xevo_session=t"), None);
    }
}
