//! Filtro de origem: o hub só conversa com a própria máquina e com a tailnet.

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::{ConnectInfo, Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::net::{IpAddr, SocketAddr};

/// IPv4 embrulhado em IPv6 (`::ffff:a.b.c.d`) vira IPv4 de novo.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

pub fn is_loopback(ip: IpAddr) -> bool {
    canonical(ip).is_loopback()
}

/// Verdadeiro para a própria máquina e para endereços Tailscale
/// (`100.64.0.0/10` e `fd7a:115c:a1e0::/48`).
pub fn is_allowed_source(ip: IpAddr) -> bool {
    match canonical(ip) {
        ip if ip.is_loopback() => true,
        IpAddr::V4(v4) => {
            let o = v4.octets();
            o[0] == 100 && (o[1] & 0xC0) == 64
        }
        IpAddr::V6(v6) => v6.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// Middleware global: recusa quem não vem da máquina nem da tailnet.
pub async fn source_filter(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    if state.cfg.allow_any_source || is_allowed_source(addr.ip()) {
        next.run(req).await
    } else {
        tracing::warn!(origem = %addr.ip(), "conexão recusada: origem fora da tailnet");
        ApiError::new(403, "forbidden_source")
            .with_message("O BotRoom só aceita conexões desta máquina ou da rede Tailscale.")
            .into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_filter() {
        for ok in ["127.0.0.1", "::1", "100.64.0.1", "100.127.255.254", "fd7a:115c:a1e0::1", "::ffff:100.64.0.5"] {
            assert!(is_allowed_source(ok.parse().unwrap()), "{ok}");
        }
        for no in ["192.168.0.30", "10.0.0.1", "100.63.255.255", "100.128.0.0", "8.8.8.8", "fd00::1", "::ffff:192.168.0.1"] {
            assert!(!is_allowed_source(no.parse().unwrap()), "{no}");
        }
    }

    #[test]
    fn loopback_detection() {
        assert!(is_loopback("127.0.0.1".parse().unwrap()));
        assert!(is_loopback("::1".parse().unwrap()));
        assert!(is_loopback("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!is_loopback("100.64.0.1".parse().unwrap()));
    }
}

/// Abre a porta do hub em todas as interfaces, mas só depois de conferir que
/// ela está livre no loopback. No Windows, `0.0.0.0:P` abre mesmo com outro
/// programa em `127.0.0.1:P`; o painel local cairia nesse outro programa.
pub fn bind_hub(port: u16) -> std::io::Result<std::net::TcpListener> {
    let busy = |e: std::io::Error| {
        std::io::Error::new(
            e.kind(),
            format!("a porta {port} já está em uso nesta máquina ({e}). Feche o outro programa ou escolha outra porta com --port."),
        )
    };
    drop(std::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port))).map_err(busy)?);
    let listener = std::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).map_err(busy)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}
