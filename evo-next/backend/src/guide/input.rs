//! Pure rules for the guide: title and body limits. Image sniffing is reused from branding.
use crate::error::AppError;

pub const MAX_IMAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_TITLE_CHARS: usize = 80;
const MAX_BODY_CHARS: usize = 100_000;

pub fn validate_title(raw: &str) -> Result<String, AppError> {
    let title = raw.trim();
    let len = title.chars().count();
    if len == 0 || len > MAX_TITLE_CHARS {
        return Err(AppError::Unprocessable(
            "title must be 1-80 characters".into(),
        ));
    }
    if title.chars().any(char::is_control) {
        return Err(AppError::Unprocessable(
            "title must not contain control characters".into(),
        ));
    }
    Ok(title.to_string())
}

/// Markdown is stored verbatim (newlines and tabs included); it is rendered escaped client-side.
pub fn validate_body(raw: &str) -> Result<(), AppError> {
    if raw.chars().count() > MAX_BODY_CHARS {
        return Err(AppError::Unprocessable(
            "body must be at most 100000 characters".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_rules() {
        assert_eq!(validate_title("  Como jugar ").unwrap(), "Como jugar");
        assert!(validate_title("  ").is_err());
        assert!(validate_title(&"x".repeat(81)).is_err());
        assert!(validate_title(&"ñ".repeat(80)).is_ok());
        assert!(validate_title("a\nb").is_err());
    }

    #[test]
    fn body_rules() {
        assert!(validate_body("").is_ok());
        assert!(validate_body(&"ñ".repeat(100_000)).is_ok());
        assert!(validate_body(&"x".repeat(100_001)).is_err());
        assert!(validate_body("line\n\tline").is_ok());
    }
}
