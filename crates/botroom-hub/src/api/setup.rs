//! Primeira execução e sessão do dono.
use crate::auth::{clear_session_cookie, set_session_cookie, OwnerSession};
use crate::error::{ApiError, ApiResult};
use crate::net::is_loopback;
use crate::state::AppState;
use crate::view::member_json;
use crate::now_ms;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use botroom_core::store::constant_time_eq;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/setup", get(setup_status).post(setup))
        .route("/session", post(login).delete(logout))
        .route("/session/local", post(login_local))
        .route("/session/ticket", post(super::ticket::issue))
        .route("/me", get(me))
}

async fn setup_status(State(st): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({ "needs_setup": !st.db.is_setup_done()?, "public_url": st.cfg.public_url })))
}

#[derive(Deserialize)]
struct SetupBody {
    name: String,
    handle: String,
    password: String,
}

pub(crate) fn open_session(st: &AppState, ip: IpAddr, how: &str) -> ApiResult<HeaderMap> {
    let now = now_ms();
    let token = st.db.create_session(now)?;
    st.db.log_event("owner_login", None, None, json!({ "from": ip.to_string(), "how": how }), now)?;
    st.hub.login_succeeded(ip, how);
    let mut headers = HeaderMap::new();
    set_session_cookie(&mut headers, &token);
    Ok(headers)
}

async fn setup(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<SetupBody>,
) -> ApiResult<(HeaderMap, Json<Value>)> {
    // quem define a primeira senha precisa estar na própria máquina do hub
    if !is_loopback(addr.ip()) {
        return Err(ApiError::new(403, "setup_local_only")
            .with_message("A primeira configuração só pode ser feita na própria máquina do BotRoom."));
    }
    if st.db.is_setup_done()? {
        return Err(ApiError::new(409, "already_setup"));
    }
    if body.password.chars().count() < 8 {
        return Err(ApiError::new(422, "weak_password").with_message("A senha precisa ter pelo menos 8 caracteres."));
    }
    let now = now_ms();
    let owner = st.db.setup_owner(&body.name, &body.handle, &body.password, now)?;
    let headers = open_session(&st, addr.ip(), "setup")?;
    Ok((headers, Json(member_json(&st, &owner, now))))
}

pub(crate) fn throttled() -> ApiError {
    ApiError::new(429, "too_many_attempts")
        .with_message("Muitas tentativas erradas. Aguarde um minuto e tente de novo.")
        .with_retry_after(60)
}

pub(crate) fn failed(st: &AppState, ip: IpAddr, how: &str) -> ApiResult<ApiError> {
    let now = now_ms();
    st.hub.login_failed(ip, how, now);
    st.db.log_event("owner_login_failed", None, None, json!({ "from": ip.to_string(), "how": how }), now)?;
    Ok(ApiError::unauthorized())
}

#[derive(Deserialize)]
struct LoginBody {
    password: String,
}

async fn login(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginBody>,
) -> ApiResult<(HeaderMap, Json<Value>)> {
    if st.hub.login_blocked(addr.ip(), "password", now_ms()) {
        return Err(throttled());
    }
    // a derivação da senha é cara de propósito: fora das threads que atendem a rede
    let db = st.db.clone();
    let ok = tokio::task::spawn_blocking(move || db.verify_owner_password(&body.password))
        .await
        .map_err(|_| ApiError::new(500, "internal"))??;
    if !ok {
        return Err(failed(&st, addr.ip(), "password")?);
    }
    Ok((open_session(&st, addr.ip(), "password")?, Json(json!({ "ok": true }))))
}

#[derive(Deserialize)]
struct LocalBody {
    secret: String,
}

/// Entrada do painel desktop: prova que consegue ler o arquivo de segredo
/// gravado pelo instalador.
async fn login_local(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<LocalBody>,
) -> ApiResult<(HeaderMap, Json<Value>)> {
    if st.hub.login_blocked(addr.ip(), "local_secret", now_ms()) {
        return Err(throttled());
    }
    let ok = is_loopback(addr.ip())
        && st.db.is_setup_done()?
        && constant_time_eq(body.secret.trim().as_bytes(), st.panel_secret.as_bytes());
    if !ok {
        return Err(failed(&st, addr.ip(), "local_secret")?);
    }
    Ok((open_session(&st, addr.ip(), "local_secret")?, Json(json!({ "ok": true }))))
}

async fn logout(State(st): State<AppState>, session: OwnerSession) -> ApiResult<(StatusCode, HeaderMap)> {
    st.db.delete_session(&session.token)?;
    let mut headers = HeaderMap::new();
    clear_session_cookie(&mut headers);
    Ok((StatusCode::NO_CONTENT, headers))
}

async fn me(State(st): State<AppState>, _s: OwnerSession) -> ApiResult<Json<Value>> {
    let owner = st.db.owner()?.ok_or_else(ApiError::not_found)?;
    Ok(Json(member_json(&st, &owner, now_ms())))
}
