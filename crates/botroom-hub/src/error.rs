//! Erro HTTP da API: sempre JSON com um `error` em código estável.
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use botroom_core::CoreError;
use serde_json::json;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: Option<String>,
    pub retry_after_s: Option<u64>,
    /// Campos a mais no corpo JSON, ao lado de `error` e `message`.
    pub extra: Vec<(&'static str, serde_json::Value)>,
}

impl ApiError {
    pub fn new(status: u16, code: &'static str) -> Self {
        ApiError {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code,
            message: None,
            retry_after_s: None,
            extra: Vec::new(),
        }
    }
    pub fn with_message(mut self, m: impl Into<String>) -> Self {
        self.message = Some(m.into());
        self
    }
    pub fn with_retry_after(mut self, s: u64) -> Self {
        self.retry_after_s = Some(s);
        self
    }
    pub fn with_field(mut self, key: &'static str, value: impl Into<serde_json::Value>) -> Self {
        self.extra.push((key, value.into()));
        self
    }
    pub fn unauthorized() -> Self {
        ApiError::new(401, "unauthorized")
    }
    pub fn not_found() -> Self {
        ApiError::new(404, "not_found")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = json!({ "error": self.code });
        if let Some(m) = self.message {
            body["message"] = json!(m);
        }
        if let Some(s) = self.retry_after_s {
            body["retry_after_s"] = json!(s);
        }
        for (k, v) in self.extra {
            body[k] = v;
        }
        let mut res = (self.status, Json(body)).into_response();
        if let Some(s) = self.retry_after_s {
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(s));
        }
        res
    }
}

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        match e {
            CoreError::Invalid(m) => ApiError::new(422, "invalid").with_message(m),
            CoreError::Conflict => ApiError::new(409, "conflict"),
            CoreError::NotFound => ApiError::not_found(),
            other => {
                tracing::error!(erro = %other, "falha interna");
                ApiError::new(500, "internal")
            }
        }
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
