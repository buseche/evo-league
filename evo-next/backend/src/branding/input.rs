//! Pure rules for branding input: image sniffing, ETag and site-name validation.
use sha2::{Digest, Sha256};

use crate::error::AppError;

pub const MAX_LOGO_BYTES: usize = 1024 * 1024;
const MAX_NAME_CHARS: usize = 40;

/// The mime comes from the bytes, never from the client header: SVG and HTML can carry scripts,
/// so only raster formats with a known signature are accepted.
pub fn detect_image_mime(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// First 16 hex chars of SHA-256: a cache validator, not a security boundary.
pub fn etag_of(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)[..16].to_string()
}

pub fn validate_site_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    let len = name.chars().count();
    if len == 0 || len > MAX_NAME_CHARS {
        return Err(AppError::Unprocessable(
            "siteName must be 1-40 characters".into(),
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(AppError::Unprocessable(
            "siteName must not contain control characters".into(),
        ));
    }
    Ok(name.to_string())
}

/// Weak/strong tags, lists and `*` all count as a match for the current ETag.
pub fn if_none_match_hits(header: &str, etag: &str) -> bool {
    header.split(',').map(str::trim).any(|t| {
        let t = t.strip_prefix("W/").unwrap_or(t);
        t == "*" || t.trim_matches('"') == etag
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_allowed_formats() {
        let webp = [b"RIFF".as_slice(), &[0; 4], b"WEBPVP8 "].concat();
        assert_eq!(
            detect_image_mime(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0]),
            Some("image/png")
        );
        assert_eq!(
            detect_image_mime(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some("image/jpeg")
        );
        assert_eq!(detect_image_mime(b"GIF89a.."), Some("image/gif"));
        assert_eq!(detect_image_mime(b"GIF87a.."), Some("image/gif"));
        assert_eq!(detect_image_mime(&webp), Some("image/webp"));
    }

    #[test]
    fn rejects_everything_else() {
        let wave = [b"RIFF".as_slice(), &[0; 4], b"WAVEfmt "].concat();
        for bad in [
            b"".as_slice(),
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            b"<html><script>1</script>",
            b"plain text",
            b"RIFF",
            &wave,
            &[0x89, b'P', b'N', b'G'],
        ] {
            assert_eq!(detect_image_mime(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn etag_is_16_hex_and_stable() {
        let e = etag_of(b"abc");
        assert_eq!(e, "ba7816bf8f01cfea");
        assert_eq!(etag_of(b"abc"), e);
        assert_ne!(etag_of(b"abd"), e);
    }

    #[test]
    fn name_rules() {
        assert_eq!(validate_site_name("  My Liga ").unwrap(), "My Liga");
        assert!(validate_site_name("   ").is_err());
        assert!(validate_site_name(&"x".repeat(41)).is_err());
        assert!(validate_site_name(&"x".repeat(40)).is_ok());
        assert!(validate_site_name(&"ñ".repeat(40)).is_ok());
        assert!(validate_site_name("a\nb").is_err());
        assert!(validate_site_name("a\u{0}b").is_err());
    }

    #[test]
    fn if_none_match_forms() {
        assert!(if_none_match_hits("\"abc\"", "abc"));
        assert!(if_none_match_hits("W/\"abc\"", "abc"));
        assert!(if_none_match_hits("\"x\", \"abc\"", "abc"));
        assert!(if_none_match_hits("*", "abc"));
        assert!(!if_none_match_hits("\"abd\"", "abc"));
    }
}
