//! Primeira execução e sessão do dono.
use crate::auth::{clear_session_cookie, set_session_cookie, OwnerSession};
use crate::error::{ApiError, ApiResult};
use crate::net::is_loopback;
use crate::lang::Lang;
use crate::state::AppState;
use crate::texts;
use crate::view::member_json;
use crate::now_ms;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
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
        .route("/password", put(change_password))
        .route("/me", get(me))
        .route("/lang", put(set_lang))
}

async fn setup_status(State(st): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({
        "needs_setup": !st.db.is_setup_done()?,
        "public_url": st.public_url(),
        "lang": st.lang().code(),
        "langs": Lang::ALL.map(Lang::code),
    })))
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
            .with_message(texts::setup_local_only(st.lang())));
    }
    if st.db.is_setup_done()? {
        return Err(ApiError::new(409, "already_setup"));
    }
    if body.password.chars().count() < 8 {
        return Err(ApiError::new(422, "weak_password").with_message(texts::weak_password(st.lang())));
    }
    let now = now_ms();
    let owner = st.db.setup_owner(&body.name, &body.handle, &body.password, now)?;
    let headers = open_session(&st, addr.ip(), "setup")?;
    Ok((headers, Json(member_json(&st, &owner, now))))
}

pub(crate) fn throttled(st: &AppState) -> ApiError {
    ApiError::new(429, "too_many_attempts")
        .with_message(texts::too_many_attempts(st.lang()))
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
        return Err(throttled(&st));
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
struct PasswordBody {
    /// A senha em uso. Dispensada na própria máquina do hub.
    current: Option<String>,
    password: String,
}

/// De outra máquina, trocar a senha exige a senha em uso. Na máquina do hub
/// não: quem está nela já lê o segredo do painel, e é por ali que o dono
/// redefine uma senha esquecida.
pub(crate) fn needs_current_password(ip: IpAddr) -> bool {
    !is_loopback(ip)
}

/// Troca a senha do painel. As outras sessões caem; os bots não são afetados.
async fn change_password(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    session: OwnerSession,
    Json(body): Json<PasswordBody>,
) -> ApiResult<StatusCode> {
    let ip = addr.ip();
    if body.password.chars().count() < 8 {
        return Err(ApiError::new(422, "weak_password").with_message(texts::weak_password(st.lang())));
    }
    let current = body.current.filter(|c| !c.is_empty());
    if current.is_some() || needs_current_password(ip) {
        // conta como tentativa de entrada: a sessão não vira um jeito de adivinhar a senha
        if st.hub.login_blocked(ip, "password", now_ms()) {
            return Err(throttled(&st));
        }
        let db = st.db.clone();
        let given = current.unwrap_or_default();
        let ok = tokio::task::spawn_blocking(move || db.verify_owner_password(&given))
            .await
            .map_err(|_| ApiError::new(500, "internal"))??;
        if !ok {
            let _ = failed(&st, ip, "password")?;
            return Err(ApiError::new(403, "wrong_password").with_message(texts::wrong_password(st.lang())));
        }
    }
    let db = st.db.clone();
    let new = body.password;
    let keep = session.token;
    tokio::task::spawn_blocking(move || db.set_owner_password(&new, &keep))
        .await
        .map_err(|_| ApiError::new(500, "internal"))??;
    st.db.log_event("password_changed", None, None, json!({ "from": ip.to_string() }), now_ms())?;
    Ok(StatusCode::NO_CONTENT)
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
        return Err(throttled(&st));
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

#[derive(Deserialize)]
struct LangBody {
    lang: String,
}

/// Troca o idioma da instalação. No assistente, antes de existir um dono, só
/// a própria máquina pode; depois, só o dono.
async fn set_lang(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<LangBody>,
) -> ApiResult<Json<Value>> {
    let now = now_ms();
    if st.db.is_setup_done()? {
        let session = crate::auth::session_from_headers(&headers).ok_or_else(ApiError::unauthorized)?;
        if !st.db.verify_session(&session, now)? {
            return Err(ApiError::unauthorized());
        }
    } else if !is_loopback(addr.ip()) {
        return Err(ApiError::new(403, "setup_local_only").with_message(texts::setup_local_only(st.lang())));
    }
    let lang = Lang::from_code(&body.lang)
        .ok_or_else(|| ApiError::new(422, "unknown_language").with_message(texts::unknown_language(st.lang())))?;
    if lang != st.lang() {
        st.set_lang(lang).map_err(|e| {
            tracing::error!(erro = %e, "falha ao gravar o idioma");
            ApiError::new(500, "internal")
        })?;
        st.db.log_event("language_changed", None, None, json!({ "lang": lang.code() }), now)?;
        st.hub.publish(crate::state::RoomEvent::RoomUpdated { room_id: st.db.ensure_default_room(now)?.id });
    }
    Ok(Json(json!({ "lang": lang.code() })))
}

#[cfg(test)]
mod tests {
    use super::needs_current_password;

    #[test]
    fn only_the_hub_machine_changes_the_password_without_the_current_one() {
        for local in ["127.0.0.1", "::1", "::ffff:127.0.0.1"] {
            assert!(!needs_current_password(local.parse().unwrap()), "{local}");
        }
        for remote in ["100.64.0.5", "192.168.1.10", "fd7a:115c:a1e0::5"] {
            assert!(needs_current_password(remote.parse().unwrap()), "{remote}");
        }
    }
}
