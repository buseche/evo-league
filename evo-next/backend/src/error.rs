use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    /// InnoDB lock wait timeout (1205): already waited ~50 s, so it is reported, not retried.
    #[error("concurrent update in progress, please retry")]
    Contended,
    /// InnoDB deadlock victim (1213): rolled back immediately, safe to rerun the transaction.
    #[error("concurrent update in progress, please retry")]
    Deadlocked,
    #[error("{0}")]
    Unprocessable(String),
    #[error("{0}")]
    UnsupportedMediaType(String),
    #[error("{0}")]
    PayloadTooLarge(String),
    #[error("{0}")]
    TooManyRequests(String),
    #[error("{0}")]
    NotImplemented(String),
    #[error("{0}")]
    BadGateway(String),
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) | Self::Contended | Self::Deadlocked => StatusCode::CONFLICT,
            Self::Unprocessable(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::UnsupportedMediaType(_) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::PayloadTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::TooManyRequests(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::NotImplemented(_) => StatusCode::NOT_IMPLEMENTED,
            Self::BadGateway(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    fn detail(&self) -> String {
        match self {
            // Internals stay in the server log; clients get a generic message.
            Self::Internal(_) => "internal server error".to_string(),
            other => other.to_string(),
        }
    }

    /// Service unavailable is not part of the public variant set; used by health only.
    pub fn problem_response(status: StatusCode, detail: &str) -> Response {
        let title = status.canonical_reason().unwrap_or("Error");
        let body = json!({
            "type": "about:blank",
            "title": title,
            "status": status.as_u16(),
            "detail": detail,
        });
        (
            status,
            [(header::CONTENT_TYPE, "application/problem+json")],
            body.to_string(),
        )
            .into_response()
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let Self::Internal(msg) = &self {
            tracing::error!(error = %msg, "internal error");
        }
        Self::problem_response(self.status(), &self.detail())
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        match crate::db::contention_code(&e) {
            Some(1213) => return Self::Deadlocked,
            Some(_) => return Self::Contended,
            None => {}
        }
        Self::Internal(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    async fn render(e: AppError) -> (StatusCode, String, serde_json::Value) {
        let res = e.into_response();
        let status = res.status();
        let ct = res.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .to_string();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, ct, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn maps_variants_to_status_and_problem_json() {
        let cases = [
            (AppError::BadRequest("b".into()), 400),
            (AppError::Unauthorized("u".into()), 401),
            (AppError::Forbidden("f".into()), 403),
            (AppError::NotFound("n".into()), 404),
            (AppError::Conflict("c".into()), 409),
            (AppError::Contended, 409),
            (AppError::Deadlocked, 409),
            (AppError::Unprocessable("p".into()), 422),
            (AppError::UnsupportedMediaType("m".into()), 415),
            (AppError::PayloadTooLarge("l".into()), 413),
            (AppError::TooManyRequests("t".into()), 429),
            (AppError::NotImplemented("i".into()), 501),
            (AppError::BadGateway("g".into()), 502),
        ];
        for (err, code) in cases {
            let msg = err.to_string();
            let (status, ct, body) = render(err).await;
            assert_eq!(status.as_u16(), code);
            assert_eq!(ct, "application/problem+json");
            assert_eq!(body["status"], code);
            assert_eq!(body["detail"], msg);
            assert!(body["title"].is_string() && body["type"].is_string());
        }
    }

    #[tokio::test]
    async fn internal_never_leaks_detail() {
        let (status, _, body) = render(AppError::Internal("secret db password".into())).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(!body.to_string().contains("secret"));
    }
}
