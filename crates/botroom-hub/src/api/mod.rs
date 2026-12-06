//! API do dono (`/api/v1`).
pub mod setup;

use crate::error::ApiError;
use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new().merge(setup::routes()).fallback(|| async { ApiError::not_found() })
}
