//! Autenticação: sessão do dono (cookie) e token do bot (bearer).
use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue};

pub const SESSION_COOKIE: &str = "botroom_session";
const SESSION_MAX_AGE_S: i64 = 30 * 86_400;

pub fn session_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == SESSION_COOKIE)
        .map(|(_, v)| v.to_string())
}

pub fn set_session_cookie(headers: &mut HeaderMap, token: &str) {
    let v = format!("{SESSION_COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={SESSION_MAX_AGE_S}");
    if let Ok(v) = HeaderValue::from_str(&v) {
        headers.insert(SET_COOKIE, v);
    }
}

pub fn clear_session_cookie(headers: &mut HeaderMap) {
    headers.insert(
        SET_COOKIE,
        HeaderValue::from_static("botroom_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"),
    );
}

/// Extrator: a requisição só passa se trouxer uma sessão válida do dono.
pub struct OwnerSession {
    pub token: String,
}

impl FromRequestParts<AppState> for OwnerSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = session_from_headers(&parts.headers).ok_or_else(ApiError::unauthorized)?;
        if state.db.verify_session(&token, crate::now_ms())? {
            Ok(OwnerSession { token })
        } else {
            Err(ApiError::unauthorized())
        }
    }
}
