//! Redes permitidas e endereço do convite (`/api/v1/network`).
//!
//! Ver a lista exige o dono. Mudá-la exige, além disso, estar na própria
//! máquina do hub: uma sessão do dono aberta de outra rede não consegue abrir
//! mais redes. No assistente, antes de existir um dono, vale estar na máquina.
use crate::auth::session_from_headers;
use crate::error::{ApiError, ApiResult};
use crate::net::is_loopback;
use crate::nets::{self, AllowedRange, CidrError, MAX_RANGES};
use crate::now_ms;
use crate::state::AppState;
use crate::texts;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::SocketAddr;

pub fn routes() -> Router<AppState> {
    Router::new().route("/network", get(show).put(save))
}

fn internal(e: anyhow::Error) -> ApiError {
    tracing::error!(erro = %e, "falha ao ler ou gravar as redes permitidas");
    ApiError::new(500, "internal")
}

/// O que o painel mostra. `firewall` diz quem cuida da regra do Windows:
/// `managed` (o serviço), `manual` (hub iniciado à mão: o dono roda o comando)
/// ou `none` (fora do Windows).
fn view(st: &AppState, local: bool, firewall_error: Option<String>) -> ApiResult<Value> {
    let ranges = st.allowed_ranges().map_err(internal)?;
    let cidrs: Vec<String> = ranges.iter().map(|r| r.cidr.clone()).collect();
    let firewall = if !cfg!(windows) {
        "none"
    } else if st.cfg.as_service {
        "managed"
    } else {
        "manual"
    };
    Ok(json!({
        "ranges": ranges,
        "cli_ranges": st.cli_ranges(),
        "invite_url": st.invite_url_setting(),
        "invite_url_fixed": st.cfg.public_url.is_some(),
        "public_url": st.public_url(),
        "port": st.cfg.port,
        "can_edit": local,
        "local_networks": nets::local_nets(),
        "firewall": firewall,
        "firewall_command": (firewall == "manual").then(|| crate::service::firewall_extra_command(st.cfg.port, &cidrs)),
        "firewall_error": firewall_error,
    }))
}

/// O dono, ou o assistente aberto na própria máquina antes de existir um dono.
fn owner_or_first_run(st: &AppState, addr: SocketAddr, headers: &HeaderMap) -> ApiResult<()> {
    let has_session = match session_from_headers(headers) {
        Some(token) => st.db.verify_session(&token, now_ms())?,
        None => false,
    };
    if has_session || (is_loopback(addr.ip()) && !st.db.is_setup_done()?) {
        Ok(())
    } else {
        Err(ApiError::unauthorized())
    }
}

async fn show(State(st): State<AppState>, ConnectInfo(addr): ConnectInfo<SocketAddr>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    owner_or_first_run(&st, addr, &headers)?;
    Ok(Json(view(&st, is_loopback(addr.ip()), None)?))
}

#[derive(Deserialize)]
struct SaveBody {
    ranges: Vec<AllowedRange>,
    /// Ausente: não mexe. Vazio: volta ao endereço automático.
    invite_url: Option<String>,
}

/// Aceita só `http://máquina[:porta]`, sem usuário, caminho ou consulta.
fn normalize_invite_url(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    let plain = url.scheme() == "http" && url.username().is_empty() && url.password().is_none() && matches!(url.path(), "" | "/") && url.query().is_none() && url.fragment().is_none();
    let host = url.host_str().filter(|h| !h.is_empty())?;
    plain.then(|| match url.port() {
        Some(port) => format!("http://{host}:{port}"),
        None => format!("http://{host}"),
    })
}

async fn save(
    State(st): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SaveBody>,
) -> ApiResult<Json<Value>> {
    owner_or_first_run(&st, addr, &headers)?;
    let lang = st.lang();
    if !is_loopback(addr.ip()) {
        return Err(ApiError::new(403, "network_local_only").with_message(texts::network_local_only(lang)));
    }
    if body.ranges.len() > MAX_RANGES {
        return Err(ApiError::new(422, "too_many_ranges").with_message(texts::too_many_ranges(lang, MAX_RANGES)));
    }
    let ranges = nets::validate(&body.ranges).map_err(|(why, cidr)| match why {
        CidrError::Invalid => ApiError::new(422, "range_invalid").with_message(texts::range_invalid(lang, &cidr)),
        CidrError::NotPrivate => ApiError::new(422, "range_not_private").with_message(texts::range_not_private(lang, &cidr)),
    })?;
    let invite_url = match body.invite_url.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(raw) => Some(Some(
            normalize_invite_url(raw).ok_or_else(|| ApiError::new(422, "invite_url_invalid").with_message(texts::invite_url_invalid(lang)))?,
        )),
    };

    let before = st.allowed_ranges().map_err(internal)?;
    st.set_allowed_ranges(&ranges).map_err(internal)?;
    if let Some(url) = invite_url {
        st.set_invite_url(url).map_err(internal)?;
    }
    let cidrs: Vec<String> = ranges.iter().map(|r| r.cidr.clone()).collect();
    if before != ranges {
        st.db.log_event("networks_changed", None, None, json!({ "ranges": cidrs }), now_ms())?;
    }
    // só o serviço tem permissão para mexer no firewall; à mão, o painel mostra o comando
    let firewall_error = if st.cfg.as_service {
        let port = st.cfg.port;
        tokio::task::spawn_blocking(move || crate::service::sync_extra_firewall(port, &cidrs))
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
            .err()
    } else {
        None
    };
    if let Some(e) = &firewall_error {
        tracing::warn!(erro = %e, "não consegui atualizar a regra de firewall das outras redes");
    }
    Ok(Json(view(&st, true, firewall_error)?))
}

#[cfg(test)]
mod tests {
    use super::normalize_invite_url;

    #[test]
    fn invite_address_is_a_bare_http_origin() {
        assert_eq!(normalize_invite_url("http://192.168.1.10:8780/").as_deref(), Some("http://192.168.1.10:8780"));
        assert_eq!(normalize_invite_url("http://meu-pc.lan").as_deref(), Some("http://meu-pc.lan"));
        assert_eq!(normalize_invite_url("http://[fd00::5]:8780").as_deref(), Some("http://[fd00::5]:8780"));
        for bad in ["https://a", "http://u:p@a", "http://a/x", "http://a?x=1", "a", ""] {
            assert_eq!(normalize_invite_url(bad), None, "{bad}");
        }
    }
}
