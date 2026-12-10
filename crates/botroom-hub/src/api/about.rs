//! `GET /api/v1/about`: versão instalada e pasta de dados, para a aba Geral.
use crate::auth::OwnerSession;
use crate::state::AppState;
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new().route("/about", get(about))
}

async fn about(State(st): State<AppState>, _s: OwnerSession) -> Json<Value> {
    Json(json!({ "version": env!("CARGO_PKG_VERSION"), "data_dir": st.cfg.data_dir.display().to_string() }))
}
