//! `GET /api/v1/about`: o que a aba Geral mostra sobre esta instalação.
use crate::auth::OwnerSession;
use crate::net::is_loopback;
use crate::state::AppState;
use axum::extract::{ConnectInfo, State};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new().route("/about", get(about))
}

async fn about(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, _s: OwnerSession) -> Json<Value> {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        // o endereço que abre o painel num navegador, de qualquer aparelho da rede
        "web_url": st.public_url(),
        // na própria máquina do hub a troca de senha dispensa a senha em uso
        "local": is_loopback(addr.ip()),
    }))
}
