//! `GET /api/v1/diag`: estado da rede e do servidor para o assistente.
use crate::auth::session_from_headers;
use crate::diag::{read_server, read_tailscale};
use crate::error::{ApiError, ApiResult};
use crate::net::is_loopback;
use crate::now_ms;
use crate::state::AppState;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::time::Duration;

pub fn routes() -> Router<AppState> {
    Router::new().route("/diag", get(diag))
}

async fn diag(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let has_session = match session_from_headers(&headers) {
        Some(token) => st.db.verify_session(&token, now_ms())?,
        None => false,
    };
    // antes da primeira configuração ainda não existe dono: o assistente,
    // aberto na própria máquina, precisa enxergar a rede para começar
    let first_run = is_loopback(addr.ip()) && !st.db.is_setup_done()?;
    if !has_session && !first_run {
        return Err(ApiError::unauthorized());
    }
    let cfg = st.cfg.clone();
    let lang_now = st.lang();
    let state = st.clone();
    let work = tokio::task::spawn_blocking(move || {
        let tailscale = read_tailscale();
        // o dono pode ter acabado de ligar o Tailscale: o convite já sai com o nome novo
        state.set_tailnet_name(tailscale.dns_name.clone());
        let extra = state.allowed_ranges().map(|r| r.len()).unwrap_or(0) + state.cli_ranges().len();
        let server = read_server(&cfg, state.public_url(), &tailscale, extra);
        (tailscale, server)
    });
    let (tailscale, server) = tokio::time::timeout(Duration::from_secs(8), work)
        .await
        .map_err(|_| ApiError::new(504, "diag_timeout").with_message(crate::texts::diag_timeout(lang_now)))?
        .map_err(|_| ApiError::new(500, "internal"))?;
    Ok(Json(json!({ "tailscale": tailscale, "server": server })))
}
