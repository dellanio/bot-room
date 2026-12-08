//! Hub do BotRoom: servidor HTTP que atende o painel do dono e os bots.
pub mod api;
pub mod assets;
pub mod auth;
pub mod avatar;
pub mod botapi;
pub mod config;
pub mod diag;
pub mod error;
pub mod hubfile;
pub mod invite;
pub mod lang;
pub mod listen;
pub mod net;
pub mod nets;
pub mod service;
pub mod state;
pub mod texts;
pub mod view;
pub mod webhook;
pub mod ws;

use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use error::ApiError;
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

/// Instruções do convite, sem o token, para o bot que prefere buscar por URL.
async fn invite_page(State(st): State<AppState>, Path(code): Path<String>) -> Result<Response, ApiError> {
    let bot = st.db.find_bot_by_invite(&code)?.ok_or_else(ApiError::not_found)?;
    let rooms = st.db.rooms_of_member(bot.id)?;
    let text = invite::render_invite(st.lang(), &st.public_url(), &bot, None, &rooms);
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response())
}

/// Ícone de um membro. O nome é o hash do conteúdo, então pode ficar em cache para sempre.
async fn avatar_file(State(st): State<AppState>, Path(file): Path<String>) -> Result<Response, ApiError> {
    if !avatar::is_valid_file_name(&file) {
        return Err(ApiError::not_found());
    }
    let bytes = tokio::fs::read(avatar::avatars_dir(&st.cfg.data_dir).join(&file))
        .await
        .map_err(|_| ApiError::not_found())?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}

/// Monta todas as rotas. Usado pelo binário e pelos testes de integração.
pub fn build_app(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/invite/{code}", get(invite_page))
        .route("/avatars/{file}", get(avatar_file))
        .route("/enter", get(api::ticket::enter))
        .route("/ws", get(ws::handler))
        .nest("/api/v1", api::router())
        .nest("/bot/v1", botapi::router())
        .fallback(assets::serve)
        .layer(middleware::from_fn_with_state(state.clone(), net::same_origin))
        .layer(middleware::from_fn_with_state(state.clone(), net::source_filter))
        .with_state(state)
}
