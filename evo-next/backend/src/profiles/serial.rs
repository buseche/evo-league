//! Game serial replacement. hash6 mixes serial, name and password, so the password is required
//! to recompute it. The serial is shown only in the owner's own profile, never to other members.
use serde::Deserialize;
use sqlx::MySqlPool;

use super::service;
use super::views::OwnerProfile;
use crate::auth::hash6;
use crate::auth::limiter::{now_secs, LoginLimiter};
use crate::auth::{repo, service as auth_service};
use crate::error::AppError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SerialBody {
    pub serial: String,
    pub password: String,
}

/// Groups of four, the way the game prints it. Anything that is not 20 ASCII characters is
/// returned unchanged rather than guessed at.
pub fn display(raw: &str) -> String {
    if raw.len() != 20 || !raw.is_ascii() {
        return raw.to_string();
    }
    raw.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

/// Normalizes the serial before any password work so malformed input fails cheaply.
pub fn validate(body: &SerialBody) -> Result<String, AppError> {
    hash6::normalize_serial(&body.serial).map_err(|e| AppError::Unprocessable(e.to_string()))
}

pub async fn change_serial(
    pool: &MySqlPool,
    limiter: &LoginLimiter,
    id: i32,
    body: SerialBody,
) -> Result<OwnerProfile, AppError> {
    let serial = validate(&body)?;
    let key = format!("sr|{id}");
    if limiter.is_blocked(&key, now_secs()) {
        return Err(AppError::TooManyRequests(
            "too many failed attempts, try again later".into(),
        ));
    }
    let player = repo::find_player_by_id(pool, id)
        .await?
        .ok_or_else(|| AppError::Unauthorized("authentication required".into()))?;
    if !auth_service::verify_password_async(body.password.clone(), player.pwd.clone()).await? {
        limiter.record_failure(&key, now_secs());
        return Err(AppError::Forbidden("current password is incorrect".into()));
    }
    let new_hash6 = hash6::compute_hash6(&serial, &player.name, &body.password)
        .map_err(|e| AppError::Unprocessable(e.to_string()))?;
    // A hash6 owned by the caller's own row is the same serial again, so it stays idempotent.
    if repo::hash6_owner(pool, &new_hash6)
        .await?
        .is_some_and(|owner| owner != id)
    {
        return Err(AppError::Conflict(
            "this serial is already registered for that name".into(),
        ));
    }
    repo::update_serial(pool, id, &serial, &new_hash6).await?;
    limiter.clear(&key);
    service::owner_profile(pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(serial: &str) -> SerialBody {
        SerialBody {
            serial: serial.into(),
            password: "pw".into(),
        }
    }

    #[test]
    fn displays_five_groups_of_four() {
        assert_eq!(display("ABCDEFGHIJKLMNOPQRST"), "ABCD-EFGH-IJKL-MNOP-QRST");
        assert_eq!(display("short"), "short");
    }

    #[test]
    fn normalizes_case_and_dashes() {
        assert_eq!(
            validate(&body("abcd-efgh-ijkl-mnop-qrst")).unwrap(),
            "ABCDEFGHIJKLMNOPQRST"
        );
    }

    #[test]
    fn rejects_malformed_serials() {
        for s in [
            "",
            "123",
            "ABCD-EFGH-IJKL-MNOP-QR!T",
            "ABCDEFGHIJKLMNOPQRSTU",
        ] {
            assert!(
                matches!(validate(&body(s)), Err(AppError::Unprocessable(_))),
                "{s}"
            );
        }
    }

    #[test]
    fn body_rejects_unknown_and_missing_fields() {
        assert!(serde_json::from_str::<SerialBody>(r#"{"serial":"a"}"#).is_err());
        assert!(
            serde_json::from_str::<SerialBody>(r#"{"serial":"a","password":"b","x":1}"#).is_err()
        );
        assert!(serde_json::from_str::<SerialBody>(r#"{"serial":"a","password":"b"}"#).is_ok());
    }
}
