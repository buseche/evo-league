//! Validation of the editable personal data. Limits mirror the legacy weblm_players columns
//! (alias varchar(20), message varchar(40)); an absent field clears the value (full replace).
use serde::Deserialize;

use super::countries::is_known;
use crate::error::AppError;

const MAX_ALIAS_CHARS: usize = 20;
const MAX_MESSAGE_CHARS: usize = 40;

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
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
    if value.chars().any(char::is_control) {
        return Err(AppError::Unprocessable(format!(
            "{field} must not contain control characters"
        )));
    }
    Ok(value)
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
