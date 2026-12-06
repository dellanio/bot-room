//! Hub do BotRoom: servidor HTTP que atende o painel do dono e os bots.
pub mod api;
pub mod assets;
pub mod auth;
pub mod config;
pub mod error;
pub mod net;
pub mod state;
pub mod view;

use axum::routing::get;
use axum::{middleware, Json, Router};
use serde_json::json;
use state::AppState;

/// Horário atual em milissegundos Unix.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

async fn healthz() -> Json<serde_json::Value> {
    Json(json!({ "ok": true, "name": "BotRoom", "version": env!("CARGO_PKG_VERSION") }))
}

/// Monta todas as rotas. Usado pelo binário e pelos testes de integração.
pub fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .nest("/api/v1", api::router())
        .fallback(assets::serve)
        .layer(middleware::from_fn_with_state(state.clone(), net::source_filter))
        .with_state(state)
}
