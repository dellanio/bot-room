//! Entrada do painel desktop por bilhete de uso único.
//!
//! O painel lê o segredo local, troca por um bilhete e abre `/enter?ticket=…`
//! na própria janela. Assim o segredo nunca vai numa URL e a janela não
//! precisa de nenhuma ponte com código nativo para receber o cookie.
use super::setup::{failed, open_session, throttled};
use crate::error::ApiResult;
use crate::net::is_loopback;
use crate::now_ms;
use crate::state::{AppState, TICKET_TTL_MS};
use axum::extract::{ConnectInfo, Query, State};
use axum::http::header::{CACHE_CONTROL, LOCATION, REFERRER_POLICY};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::Json;
use botroom_core::store::constant_time_eq;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};

/// Bilhetes só são emitidos e trocados na própria máquina do hub.
pub fn ticket_allowed_from(ip: IpAddr) -> bool {
    is_loopback(ip)
}

#[derive(Deserialize)]
pub struct TicketBody {
    secret: String,
}

pub async fn issue(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Json(body): Json<TicketBody>,
) -> ApiResult<Json<Value>> {
    let now = now_ms();
    if st.hub.login_blocked(addr.ip(), "local_secret", now) {
        return Err(throttled(&st));
    }
    let ok = ticket_allowed_from(addr.ip()) && constant_time_eq(body.secret.trim().as_bytes(), st.panel_secret.as_bytes());
    if !ok {
        return Err(failed(&st, addr.ip(), "local_secret")?);
    }
    Ok(Json(json!({ "ticket": st.hub.issue_ticket(now), "expires_in": TICKET_TTL_MS / 1000 })))
}

#[derive(Deserialize)]
pub struct EnterQuery {
    #[serde(default)]
    ticket: String,
}

/// Troca o bilhete pela sessão e manda para o painel. Qualquer falha também
/// manda para o painel, só que sem sessão: ele mostra a tela de senha.
pub async fn enter(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    Query(q): Query<EnterQuery>,
) -> ApiResult<(StatusCode, HeaderMap)> {
    let valid = ticket_allowed_from(addr.ip()) && st.hub.redeem_ticket(&q.ticket, now_ms());
    let mut headers = if valid && st.db.is_setup_done()? {
        open_session(&st, addr.ip(), "ticket")?
    } else {
        HeaderMap::new()
    };
    headers.insert(LOCATION, HeaderValue::from_static("/"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    Ok((StatusCode::SEE_OTHER, headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tickets_are_local_only() {
        for ok in ["127.0.0.1", "::1", "::ffff:127.0.0.1"] {
            assert!(ticket_allowed_from(ok.parse().unwrap()), "{ok}");
        }
        for no in ["100.64.0.1", "192.168.0.10", "fd7a:115c:a1e0::1"] {
            assert!(!ticket_allowed_from(no.parse().unwrap()), "{no}");
        }
    }
}
