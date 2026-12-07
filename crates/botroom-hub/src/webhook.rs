//! Webhook: o hub chama o bot quando chega mensagem para ele.
//!
//! O endereço do bot precisa estar no Tailscale ou em uma rede que o dono autorizou. Sem isso, qualquer bot
//! com token poderia usar o hub para alcançar outros destinos.
use crate::botapi::{bot_message_json, settle_post};
use crate::error::ApiError;
use crate::lang::Lang;
use crate::texts;
use crate::net::is_loopback;
use crate::nets::Nets;
use crate::now_ms;
use crate::state::{AppState, RoomEvent};
use botroom_core::{EntryMode, Id, Webhook};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::Semaphore;

/// Espera antes da segunda e da terceira tentativa de uma entrega.
const RETRY_DELAYS_MS: [u64; 2] = [500, 2000];
const TIMEOUT: Duration = Duration::from_secs(10);
/// Entregas simultâneas, somando todos os bots.
const MAX_IN_FLIGHT: usize = 8;
/// Maior resposta que o hub lê de um webhook.
const MAX_REPLY_BYTES: usize = 64 * 1024;
const MAX_URL_CHARS: usize = 500;

/// HMAC-SHA256 do corpo com o segredo do webhook, no formato do cabeçalho
/// `X-BotRoom-Signature`.
pub fn sign(secret: &str, body: &[u8]) -> String {
    const BLOCK: usize = 64;
    let mut key = [0u8; BLOCK];
    if secret.len() > BLOCK {
        key[..32].copy_from_slice(&Sha256::digest(secret.as_bytes()));
    } else {
        key[..secret.len()].copy_from_slice(secret.as_bytes());
    }
    let inner = Sha256::new().chain_update(key.map(|b| b ^ 0x36)).chain_update(body).finalize();
    let outer = Sha256::new().chain_update(key.map(|b| b ^ 0x5c)).chain_update(inner).finalize();
    format!("sha256={}", hex::encode(outer))
}

/// Destino de uma entrega já conferido: para onde conectar e como chamar.
#[derive(Debug)]
pub struct Target {
    pub url: reqwest::Url,
    host: String,
    addr: SocketAddr,
}

/// O endereço tem de ser da tailnet ou de uma rede autorizada. A própria máquina só vale quando está
/// escrita na URL (não por trás de um nome) e, no cadastro, quando o pedido
/// veio dela mesma.
fn ip_allowed(ip: IpAddr, literal_local: bool, nets: &Nets) -> bool {
    if is_loopback(ip) {
        literal_local
    } else {
        nets.allows(ip)
    }
}

/// Confere a URL e resolve o nome dela. `local_ok` diz se a própria máquina
/// é aceita como destino.
pub async fn resolve(url: &str, local_ok: bool, lang: Lang, nets: &Nets) -> Result<Target, String> {
    if url.chars().count() > MAX_URL_CHARS {
        return Err(texts::url_too_long(lang).into());
    }
    let parsed = reqwest::Url::parse(url.trim()).map_err(|_| texts::url_invalid(lang).to_string())?;
    if parsed.scheme() != "http" {
        return Err(texts::url_not_http(lang).into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(texts::url_has_credentials(lang).into());
    }
    let host = parsed.host_str().ok_or_else(|| texts::url_no_host(lang).to_string())?.trim_matches(['[', ']']).to_string();
    let port = parsed.port_or_known_default().unwrap_or(80);
    let literal: Option<IpAddr> = host.parse().ok();
    let named_local = host.eq_ignore_ascii_case("localhost");
    let addrs: Vec<SocketAddr> = match literal {
        Some(ip) => vec![SocketAddr::new(ip, port)],
        None => tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| texts::name_unresolved(lang, &host))?
            .collect(),
    };
    if addrs.is_empty() {
        return Err(texts::name_without_address(lang, &host));
    }
    let literal_local = local_ok && (literal.is_some() || named_local);
    if let Some(bad) = addrs.iter().find(|a| !ip_allowed(a.ip(), literal_local, nets)) {
        return Err(texts::address_not_allowed(lang, bad.ip()));
    }
    Ok(Target { url: parsed, host, addr: addrs[0] })
}

/// Erro de cadastro no formato da API.
pub fn url_error(lang: Lang, reason: &str) -> ApiError {
    ApiError::new(422, "webhook_url_not_allowed").with_message(texts::webhook_refused(lang, reason))
}

pub fn webhook_json(w: Option<&Webhook>) -> Value {
    json!({
        "url": w.map(|w| w.url.as_str()),
        "last_ok_at": w.and_then(|w| w.last_ok_at),
        "last_error": w.and_then(|w| w.last_error.as_deref()),
    })
}

/// Uma tentativa de entrega. Devolve o corpo da resposta, se o bot respondeu 2xx.
async fn attempt(w: &Webhook, body: &[u8], lang: Lang, nets: &Nets) -> Result<Vec<u8>, String> {
    // Resolve de novo a cada entrega e conecta no endereço conferido: o nome
    // não pode passar a apontar para fora das redes permitidas depois do cadastro.
    let target = resolve(&w.url, true, lang, nets).await?;
    let client = reqwest::Client::builder()
        .resolve(&target.host, target.addr)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .timeout(TIMEOUT)
        .build()
        .map_err(|e| e.to_string())?;
    let mut res = client
        .post(target.url)
        .header("content-type", "application/json")
        .header("user-agent", concat!("BotRoom/", env!("CARGO_PKG_VERSION")))
        .header("x-botroom-signature", sign(&w.secret, body))
        .body(body.to_vec())
        .send()
        .await
        .map_err(|e| if e.is_timeout() { texts::bot_timeout(lang).to_string() } else { texts::bot_unreachable(lang).to_string() })?;
    if !res.status().is_success() {
        return Err(texts::bot_answered_status(lang, res.status().as_u16()));
    }
    let mut out = Vec::new();
    while let Ok(Some(chunk)) = res.chunk().await {
        if out.len() + chunk.len() > MAX_REPLY_BYTES {
            return Ok(Vec::new());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Entrega uma mensagem a um bot, com novas tentativas, e publica a resposta
/// que vier no corpo.
async fn deliver(st: AppState, bot_id: Id, room_id: Id, message_id: Id) -> Result<(), ApiError> {
    let (Some(w), Some(bot), Some(room), Some(msg)) =
        (st.db.webhook(bot_id)?, st.db.get_member(bot_id)?, st.db.get_room(room_id)?, st.db.get_message(message_id)?)
    else {
        return Ok(());
    };
    let payload = json!({
        "event": "message",
        "message": bot_message_json(&st, &room, &msg, &HashSet::from([msg.id]))?,
        "room": room.slug,
        "epoch": st.db.epoch()?,
        "budget": st.db.post_budget(room.id, bot.id, now_ms())?,
    });
    let body = payload.to_string().into_bytes();

    let mut result = attempt(&w, &body, st.lang(), &st.nets).await;
    for delay in RETRY_DELAYS_MS {
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(delay)).await;
        result = attempt(&w, &body, st.lang(), &st.nets).await;
    }
    // o webhook pode ter sido trocado ou removido durante a entrega
    if st.db.webhook(bot_id)?.is_none_or(|now| now.url != w.url) {
        return Ok(());
    }
    let now = now_ms();
    match result {
        Err(reason) => {
            tracing::warn!(bot = %bot.handle, motivo = %reason, "entrega do webhook falhou");
            st.db.webhook_result(bot_id, Some(&reason), now)?;
            st.db.log_event("webhook_failed", Some(bot_id), Some(room_id), json!({ "message_id": message_id, "reason": reason }), now)?;
            st.hub.publish(RoomEvent::BotsChanged);
        }
        Ok(reply) => {
            st.db.webhook_result(bot_id, None, now)?;
            st.db.touch_member(bot_id, EntryMode::Webhook, now)?;
            st.hub.publish(RoomEvent::MemberStatus { member_id: bot_id });
            let text = serde_json::from_slice::<Value>(&reply)
                .ok()
                .and_then(|v| v.get("text").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()).map(String::from));
            if let Some(text) = text {
                let posted = st.db.post_message(room.id, bot.id, &text, Some(msg.id), now_ms());
                settle_post(&st, &room, &bot, &posted)?;
            }
        }
    }
    Ok(())
}

/// Liga a entrega: a cada mensagem aceita, chama o webhook dos bots a quem
/// ela dá a vez. Mensagem perdida aqui não se perde de verdade: continua
/// pendente e o bot a encontra na leitura normal.
pub fn start(st: AppState) {
    let slots = Arc::new(Semaphore::new(MAX_IN_FLIGHT));
    tokio::spawn(async move {
        let mut rx = st.hub.subscribe();
        loop {
            let (room_id, message_id) = match rx.recv().await {
                Ok(RoomEvent::Message { room_id, message }) => match message["id"].as_i64() {
                    Some(id) => (room_id, id),
                    None => continue,
                },
                Ok(_) | Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => break,
            };
            let bots = match st.db.webhooks_for_message(message_id) {
                Ok(b) => b,
                Err(e) => {
                    tracing::error!(erro = %e, "não consegui consultar os webhooks");
                    continue;
                }
            };
            for bot_id in bots {
                let (st, slots) = (st.clone(), slots.clone());
                tokio::spawn(async move {
                    let Ok(_slot) = slots.acquire().await else { return };
                    if let Err(e) = deliver(st, bot_id, room_id, message_id).await {
                        tracing::error!(erro = ?e, "falha interna na entrega do webhook");
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_rfc_4231_vector() {
        // caso de teste 2 da RFC 4231
        assert_eq!(
            sign("Jefe", b"what do ya want for nothing?"),
            "sha256=5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // chave maior que o bloco de 64 bytes passa pelo hash antes
        let long = "k".repeat(100);
        assert_ne!(sign(&long, b"x"), sign(&long[..64], b"x"));
        assert_eq!(sign(&long, b"x"), sign(&long, b"x"));
    }

    #[tokio::test]
    async fn local_machine_is_only_a_target_when_written_in_the_url() {
        assert!(resolve("http://127.0.0.1:9/h", true, Lang::PtBr, &Nets::default()).await.is_ok());
        assert!(resolve("http://localhost:9/h", true, Lang::PtBr, &Nets::default()).await.is_ok());
        assert!(resolve("http://127.0.0.1:9/h", false, Lang::PtBr, &Nets::default()).await.is_err());
        assert!(resolve("http://localhost:9/h", false, Lang::PtBr, &Nets::default()).await.is_err());
        assert!(resolve("http://[::1]:9/h", false, Lang::PtBr, &Nets::default()).await.is_err());
        assert!(resolve("http://100.64.0.9:9/h", false, Lang::PtBr, &Nets::default()).await.is_ok());
        assert!(resolve("http://[fd7a:115c:a1e0::9]:9/h", false, Lang::PtBr, &Nets::default()).await.is_ok());
    }
}
