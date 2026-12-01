use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap};

use super::{repo, session};
use crate::error::AppError;
use crate::state::AppState;

/// Authenticated player resolved from the session cookie on every request.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub id: i32,
    pub name: String,
    pub is_admin: bool,
    pub token_hash: String,
}

/// Same as `CurrentUser` but responds 403 unless the player has admin_full = 'yes'.
#[derive(Debug, Clone)]
pub struct AdminUser(pub CurrentUser);

pub fn token_hash_from_headers(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    session::token_from_cookie_header(raw).map(session::hash_token)
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let unauth = || AppError::Unauthorized("authentication required".into());
        let token_hash = token_hash_from_headers(&parts.headers).ok_or_else(unauth)?;
        match repo::find_live_session(&state.pool, &token_hash).await? {
            Some(row) => Ok(Self {
                id: row.player_id,
                name: row.name,
                is_admin: row.is_admin > 0,
                token_hash,
            }),
            None => {
                // Lazy cleanup of an expired row; a failure here must not mask the 401.
                if let Err(e) = repo::delete_session(&state.pool, &token_hash).await {
                    tracing::warn!(error = %e, "failed to delete stale session");
                }
                Err(unauth())
            }
        }
    }
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?;
        if user.is_admin {
            Ok(Self(user))
        } else {
            Err(AppError::Forbidden("administrator access required".into()))
        }
    }
}
