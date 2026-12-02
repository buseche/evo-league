//! Validation of the editable personal data. Limits mirror the legacy weblm_players columns
//! (alias varchar(20), message varchar(40)); an absent field clears the value (full replace).
use serde::Deserialize;

use super::countries::is_known;
use crate::error::AppError;

const MAX_ALIAS_CHARS: usize = 20;
const MAX_MESSAGE_CHARS: usize = 40;

/// Full replace: every omitted field is cleared. Unknown keys are rejected so a typo in a
/// field name cannot silently wipe the stored value.
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileBody {
    pub alias: Option<String>,
    pub message: Option<String>,
    pub nationality: Option<String>,
    pub country: Option<String>,
    pub fav_team_1: Option<u32>,
    pub fav_team_2: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ProfileUpdate {
    pub alias: String,
    pub message: String,
    pub nationality: String,
    pub country: String,
    pub fav_teams: [Option<u32>; 2],
}

fn text(raw: Option<String>, field: &str, max: usize) -> Result<String, AppError> {
    let value = raw.unwrap_or_default().trim().to_string();
    if value.chars().count() > max {
        return Err(AppError::Unprocessable(format!(
            "{field} must be at most {max} characters"
        )));
    }
    if let Some(reason) = value.chars().find_map(forbidden_reason) {
        return Err(AppError::Unprocessable(format!(
            "{field} must not contain {reason}"
        )));
    }
    Ok(value)
}

/// The legacy site echoes alias and message without escaping, so markup characters are
/// refused outright; weblm_players is 3-byte utf8, so astral characters cannot be stored; and
/// invisible format/bidi characters would allow alias spoofing.
fn forbidden_reason(c: char) -> Option<&'static str> {
    if c.is_control() {
        Some("control characters")
    } else if matches!(c, '<' | '>' | '&' | '"' | '\'' | '`') {
        Some("the characters < > & \" ' `")
    } else if u32::from(c) > 0xFFFF {
        Some("characters outside the Basic Multilingual Plane (such as emoji)")
    } else if is_format_char(c) {
        Some("invisible or bidirectional-control characters")
    } else {
        None
    }
}

/// Unicode category Cf within the BMP (the astral ones are already refused above).
fn is_format_char(c: char) -> bool {
    matches!(u32::from(c),
        0x00AD | 0x0600..=0x0605 | 0x061C | 0x06DD | 0x070F | 0x0890..=0x0891 | 0x08E2
        | 0x180E | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2064 | 0x2066..=0x206F
        | 0xFEFF | 0xFFF9..=0xFFFB)
}

fn place(raw: Option<String>, field: &str) -> Result<String, AppError> {
    let value = raw.unwrap_or_default().trim().to_string();
    if !value.is_empty() && !is_known(&value) {
        return Err(AppError::Unprocessable(format!(
            "{field} must be one of GET /api/countries"
        )));
    }
    Ok(value)
}

pub fn validate(body: ProfileBody) -> Result<ProfileUpdate, AppError> {
    if body.fav_team_1.is_some() && body.fav_team_1 == body.fav_team_2 {
        return Err(AppError::Unprocessable(
            "favTeam1 and favTeam2 must differ".into(),
        ));
    }
    Ok(ProfileUpdate {
        alias: text(body.alias, "alias", MAX_ALIAS_CHARS)?,
        message: text(body.message, "message", MAX_MESSAGE_CHARS)?,
        nationality: place(body.nationality, "nationality")?,
        country: place(body.country, "country")?,
        fav_teams: [body.fav_team_1, body.fav_team_2],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(alias: &str, message: &str) -> ProfileBody {
        ProfileBody {
            alias: Some(alias.into()),
            message: Some(message.into()),
            ..Default::default()
        }
    }

    #[test]
    fn trims_and_clears_absent_fields() {
        let u = validate(body("  Zizou ", "")).unwrap();
        assert_eq!(u.alias, "Zizou");
        assert_eq!(u.nationality, "");
        assert_eq!(u.fav_teams, [None, None]);
    }

    #[test]
    fn length_limits_count_characters() {
        assert!(validate(body(&"ñ".repeat(20), &"ñ".repeat(40))).is_ok());
        assert!(validate(body(&"x".repeat(21), "")).is_err());
        assert!(validate(body("", &"x".repeat(41))).is_err());
    }

    #[test]
    fn rejects_html_significant_characters() {
        for c in ['<', '>', '&', '"', '\'', '`'] {
            assert!(validate(body(&format!("a{c}b"), "")).is_err(), "alias {c}");
            assert!(
                validate(body("", &format!("a{c}b"))).is_err(),
                "message {c}"
            );
        }
        assert!(validate(body("O.Neil-7_x", "hola, que tal?")).is_ok());
    }

    #[test]
    fn rejects_non_bmp_and_format_characters() {
        for bad in [
            "a\u{1F600}",
            "a\u{202E}b",
            "a\u{200B}",
            "a\u{200D}",
            "\u{FEFF}a",
            "a\u{00AD}",
        ] {
            assert!(validate(body(bad, "")).is_err(), "alias {bad:?}");
            assert!(validate(body("", bad)).is_err(), "message {bad:?}");
        }
        assert!(validate(body("Jos\u{e9} \u{4e2d}\u{6587}", "")).is_ok());
    }

    #[test]
    fn rejects_control_chars_unknown_places_and_duplicate_teams() {
        assert!(validate(body("a\nb", "")).is_err());
        let mut b = body("", "");
        b.nationality = Some("Narnia".into());
        assert!(validate(b).is_err());
        let mut b = body("", "");
        b.country = Some("Spain".into());
        assert_eq!(validate(b).unwrap().country, "Spain");
        let mut b = body("", "");
        (b.fav_team_1, b.fav_team_2) = (Some(3), Some(3));
        assert!(validate(b).is_err());
    }
}
