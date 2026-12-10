//! API do dono (`/api/v1`).
pub mod about;
pub mod bots;
pub mod diag;
pub mod events;
pub mod network;
pub mod rooms;
pub mod setup;
pub mod ticket;

use crate::error::ApiError;
use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(setup::routes())
        .merge(rooms::routes())
        .merge(bots::routes())
        .merge(events::routes())
        .merge(diag::routes())
        .merge(about::routes())
        .merge(network::routes())
        .fallback(|| async { ApiError::not_found() })
}
