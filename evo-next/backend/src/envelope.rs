use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// Success envelope `{ "ok": true, "data": T }`. Errors do NOT use this type:
/// they are RFC 7807 `application/problem+json` produced by `AppError`.
#[derive(Debug, Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub ok: bool,
    pub data: T,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn new(data: T) -> Self {
        Self { ok: true, data }
    }
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        Json(self).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_ok_and_data() {
        let v = serde_json::to_value(ApiResponse::new(json!({"a": 1}))).unwrap();
        assert_eq!(v, json!({"ok": true, "data": {"a": 1}}));
    }
}
