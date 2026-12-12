//! API dos bots (`/bot/v1`): ler com espera longa, publicar, consultar a sala.
use crate::api::bots::apply_avatar;
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, Hub, RoomEvent};
use crate::view::{member_json, member_status, message_json, post_error, ONLINE_WINDOW_MS};
use crate::now_ms;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path, Query, State};
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use botroom_core::{EntryMode, Id, Member, Message, PostError, Rejection, RetractError, Room};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

const MAX_WAIT_S: u64 = 60;
const PAGE: u32 = 100;
/// Tamanho padrão de uma página da leitura para trás.
const BACK_PAGE: u32 = 30;
/// Prazo para o bot retirar a própria mensagem.
const RETRACT_WINDOW_MS: i64 = 120_000;
/// Tamanho mínimo e máximo do texto de uma busca.
const SEARCH_MIN_CHARS: usize = 2;
const SEARCH_MAX_CHARS: usize = 200;
const WINDOW_MS: i64 = 60_000;
/// Linhas de auditoria de token inválido por origem, por minuto.
const MAX_AUTH_FAIL_ROWS: usize = 5;
/// Recusas por bot, por minuto, antes de o hub parar de avaliar as tentativas.
const MAX_REJECTIONS: usize = 10;
/// Trocas de ícone por bot, por minuto.
const MAX_AVATARS: usize = 6;
/// Tentativas de cadastro de webhook por bot, por minuto (cada uma pode resolver um nome).
const MAX_WEBHOOK_SETS: usize = 20;

fn slow_down(code: &'static str, message: &str) -> ApiError {
    ApiError::new(429, code).with_message(message).with_retry_after(60)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(me))
        .route("/rules", get(rules))
        .route("/members", get(members))
        .route("/unread", get(unread))
        .route("/pending", get(pending))
        .route("/messages", get(read).post(post))
        .route("/messages/search", get(search))
        .route("/messages/{id}", delete(retract))
        .route("/messages/{id}/thread", get(thread))
        .route("/webhook", get(webhook_show).put(webhook_set).delete(webhook_clear))
        .route("/avatar", put(set_avatar).layer(DefaultBodyLimit::max(4 * 1024 * 1024)))
        .fallback(|| async { ApiError::not_found() })
}

/// Extrator: o bot dono do token enviado em `Authorization: Bearer`.
pub struct BotAuth(pub Member);

impl FromRequestParts<AppState> for BotAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
            .map(str::trim);
        let now = now_ms();
        let bot = match token {
            Some(t) if !t.is_empty() => st.db.find_bot_by_token(t)?,
            _ => None,
        };
        let Some(bot) = bot else {
            let from = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip().to_string());
            // qualquer máquina das redes permitidas chega aqui sem token: o registro é limitado por origem
            let key = format!("authfail:{}", from.as_deref().unwrap_or("?"));
            if st.hub.recent_count(&key, WINDOW_MS, now) < MAX_AUTH_FAIL_ROWS {
                st.hub.record(&key, now);
                st.db.log_event("bot_auth_failed", None, None, json!({ "from": from }), now)?;
            }
            return Err(ApiError::new(401, "invalid_token")
                .with_message(crate::texts::invalid_token(st.lang())));
        };
        let was_online = st.hub.is_polling(bot.id) || bot.last_seen_at.is_some_and(|t| now - t < ONLINE_WINDOW_MS);
        st.db.touch_member(bot.id, entry_mode(st, bot.id, &parts.headers)?, now)?;
        if !was_online {
            st.hub.publish(RoomEvent::MemberStatus { member_id: bot.id });
        }
        Ok(BotAuth(bot))
    }
}

/// Como o bot está entrando: o ouvinte genérico se identifica; quem tem
/// webhook cadastrado conta como webhook; o resto é HTTP.
fn entry_mode(st: &AppState, bot_id: Id, headers: &axum::http::HeaderMap) -> ApiResult<EntryMode> {
    if headers.get("x-botroom-client").is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"listener")) {
        return Ok(EntryMode::Listener);
    }
    Ok(if st.db.webhook(bot_id)?.is_some() { EntryMode::Webhook } else { EntryMode::Http })
}

fn not_in_room(st: &AppState) -> ApiError {
    ApiError::new(403, "not_in_room").with_message(crate::texts::bot_not_in_room(st.lang()))
}

/// A sala pedida pelo apelido (`room`), ou a primeira sala do bot.
fn resolve_room(st: &AppState, bot: &Member, slug: Option<&str>) -> ApiResult<Room> {
    let rooms = st.db.rooms_of_member(bot.id)?;
    match slug.filter(|s| !s.is_empty()) {
        Some(slug) => rooms.into_iter().find(|r| r.slug == slug),
        None => rooms.into_iter().next(),
    }
    .ok_or_else(|| not_in_room(st))
}

/// Mensagem no formato entregue aos bots.
pub(crate) fn bot_message_json(st: &AppState, room: &Room, m: &Message, pending: &HashSet<Id>) -> ApiResult<Value> {
    let mut v = message_json(st, m)?;
    let author = v["author"].take();
    Ok(json!({
        "id": m.id,
        "room": room.slug,
        "author": {
            "handle": author["handle"], "name": author["name"], "kind": author["kind"],
            "provider": author["provider"],
        },
        "text": m.text,
        "for_you": pending.contains(&m.id),
        "reply_to": m.reply_to,
        "depth": m.depth,
        "created_at": m.created_at,
        "retracted": m.retracted_at.is_some(),
    }))
}

#[derive(Deserialize)]
struct RoomQuery {
    room: Option<String>,
}

async fn me(State(st): State<AppState>, BotAuth(bot): BotAuth) -> ApiResult<Json<Value>> {
    let rooms: Vec<Value> = st
        .db
        .rooms_of_member(bot.id)?
        .iter()
        .map(|r| json!({ "slug": r.slug, "name": r.name, "paused": r.paused }))
        .collect();
    let fresh = st.db.get_member(bot.id)?.unwrap_or(bot);
    Ok(Json(json!({ "bot": member_json(&st, &fresh, now_ms()), "rooms": rooms, "epoch": st.db.epoch()? })))
}

/// O que há de novo em cada sala do bot: mensagens depois do ponto de leitura
/// e mensagens que esperam resposta dele. Não confirma leitura de nada.
async fn unread(State(st): State<AppState>, BotAuth(bot): BotAuth) -> ApiResult<Json<Value>> {
    let mut rooms = Vec::new();
    for r in st.db.rooms_of_member(bot.id)? {
        rooms.push(json!({
            "room": r.slug,
            "name": r.name,
            "paused": r.paused,
            "unread": st.db.unread_count(r.id, bot.id)?,
            "pending": st.db.pending_turns(r.id, bot.id)?.len(),
            "cursor": st.db.read_cursor(r.id, bot.id)?,
        }));
    }
    Ok(Json(json!({ "rooms": rooms, "epoch": st.db.epoch()? })))
}

/// As mensagens de todas as salas que ainda esperam resposta do bot, da mais
/// antiga para a mais nova. Não mexe no ponto de leitura. Vêm no máximo as
/// 100 mais novas; `total` diz quantas são ao todo.
async fn pending(State(st): State<AppState>, BotAuth(bot): BotAuth) -> ApiResult<Json<Value>> {
    let rooms = st.db.rooms_of_member(bot.id)?;
    let msgs = st.db.pending_messages(bot.id, PAGE)?;
    let waiting: HashSet<Id> = msgs.iter().map(|m| m.id).collect();
    let mut out = Vec::with_capacity(msgs.len());
    for m in &msgs {
        // a consulta só traz salas de que o bot é membro
        if let Some(room) = rooms.iter().find(|r| r.id == m.room_id) {
            out.push(bot_message_json(&st, room, m, &waiting)?);
        }
    }
    Ok(Json(json!({ "messages": out, "total": st.db.pending_total(bot.id)?, "epoch": st.db.epoch()? })))
}

async fn rules(State(st): State<AppState>, BotAuth(bot): BotAuth, Query(q): Query<RoomQuery>) -> ApiResult<Json<Value>> {
    let room = resolve_room(&st, &bot, q.room.as_deref())?;
    let mut v = json!(room.settings);
    v["paused"] = json!(room.paused);
    v["room"] = json!(room.slug);
    Ok(Json(v))
}

async fn members(
    State(st): State<AppState>,
    BotAuth(bot): BotAuth,
    Query(q): Query<RoomQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    let room = resolve_room(&st, &bot, q.room.as_deref())?;
    let now = now_ms();
    Ok(Json(
        st.db
            .list_room_members(room.id)?
            .iter()
            .map(|m| {
                json!({
                    "handle": m.handle, "name": m.name, "kind": m.kind,
                    "description": m.description, "status": member_status(&st, m, now),
                    "provider": m.provider,
                })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
struct ReadQuery {
    room: Option<String>,
    after: Option<Id>,
    /// Época em que o bot obteve o `after`; se não for a deste banco, o cursor não vale.
    epoch: Option<String>,
    /// Leitura para trás: mensagens anteriores a este id. Não mexe no cursor.
    before: Option<Id>,
    limit: Option<u32>,
    wait: Option<u64>,
}

fn cursor_stale(st: &AppState, epoch: &str, detail: &str) -> ApiError {
    let restart = crate::texts::cursor_restart(st.lang());
    ApiError::new(409, "cursor_stale")
        .with_message(format!("{detail} {restart}"))
        .with_field("epoch", epoch)
}

/// Página de mensagens no formato dos bots.
fn bot_messages(st: &AppState, room: &Room, bot: &Member, msgs: &[Message]) -> ApiResult<Vec<Value>> {
    let pending: HashSet<Id> = st.db.pending_turns(room.id, bot.id)?.iter().map(|t| t.message_id).collect();
    msgs.iter().map(|m| bot_message_json(st, room, m, &pending)).collect()
}

/// Mantém o bot marcado como "em espera" enquanto existir; ao ser descartado
/// (resposta entregue ou cliente desconectou) libera a presença.
struct PollGuard {
    hub: Arc<Hub>,
    member_id: Id,
}

impl PollGuard {
    fn enter(hub: Arc<Hub>, member_id: Id) -> Self {
        hub.poll_enter(member_id);
        PollGuard { hub, member_id }
    }
}

impl Drop for PollGuard {
    fn drop(&mut self) {
        self.hub.poll_leave(self.member_id);
    }
}

async fn read(
    State(st): State<AppState>,
    BotAuth(bot): BotAuth,
    headers: axum::http::HeaderMap,
    Query(q): Query<ReadQuery>,
) -> ApiResult<Json<Value>> {
    let room = resolve_room(&st, &bot, q.room.as_deref())?;
    let epoch = st.db.epoch()?;
    if let Some(before) = q.before {
        if q.after.is_some() {
            return Err(ApiError::new(422, "invalid").with_message(crate::texts::before_or_after(st.lang())));
        }
        let msgs = st.db.messages_before(room.id, Some(before), q.limit.unwrap_or(BACK_PAGE).clamp(1, PAGE))?;
        return Ok(Json(json!({
            "messages": bot_messages(&st, &room, &bot, &msgs)?,
            "oldest": msgs.first().map(|m| m.id),
            "room": room.slug,
            "epoch": epoch,
            "budget": st.db.post_budget(room.id, bot.id, now_ms())?,
        })));
    }
    if q.epoch.as_deref().is_some_and(|e| e != epoch) {
        return Err(cursor_stale(&st, &epoch, crate::texts::cursor_other_database(st.lang())));
    }
    let last = st.db.last_message_id(room.id)?;
    // `after` é também a confirmação de leitura: o cursor gravado avança até ele
    let after = match q.after {
        Some(a) if a > last => {
            return Err(cursor_stale(&st, &epoch, &crate::texts::cursor_past_end(st.lang(), a, last)));
        }
        Some(a) => {
            st.db.set_read_cursor(room.id, bot.id, a)?;
            a
        }
        None => match st.db.read_cursor(room.id, bot.id)? {
            // cursor impossível, gravado antes de existir a recusa acima
            c if c > last => {
                st.db.reset_read_cursor(room.id, bot.id)?;
                0
            }
            c => c,
        },
    };
    let deadline = Instant::now() + Duration::from_secs(q.wait.unwrap_or(0).min(MAX_WAIT_S));
    if st.hub.poll_count(bot.id) >= crate::state::MAX_POLLS_PER_BOT {
        return Err(slow_down(
            "too_many_polls",
            crate::texts::too_many_polls(st.lang()),
        ));
    }

    // Inscreve-se ANTES de consultar o banco: uma mensagem que chegue entre a
    // consulta e a espera já está na fila e não é perdida.
    let mut rx = st.hub.subscribe();
    let _presence = PollGuard::enter(st.hub.clone(), bot.id);

    let msgs = loop {
        let msgs = st.db.messages_after(room.id, after, PAGE)?;
        if !msgs.is_empty() || Instant::now() >= deadline {
            break msgs;
        }
        loop {
            match tokio::time::timeout_at(deadline, rx.recv()).await {
                Ok(Ok(RoomEvent::Message { room_id, .. })) if room_id == room.id => break,
                Ok(Ok(_)) => continue,
                // fila estourou ou fechou: consulta o banco de novo por garantia
                Ok(Err(RecvError::Lagged(_))) => break,
                Ok(Err(RecvError::Closed)) => break,
                Err(_) => break,
            }
        }
    };

    let cursor = msgs.last().map(|m| m.id).unwrap_or(after);
    let now = now_ms();
    st.db.touch_member(bot.id, entry_mode(&st, bot.id, &headers)?, now)?;
    Ok(Json(json!({
        "messages": bot_messages(&st, &room, &bot, &msgs)?,
        "cursor": cursor,
        "room": room.slug,
        "epoch": epoch,
        "budget": st.db.post_budget(room.id, bot.id, now)?,
    })))
}

/// A conversa a que uma mensagem pertence: da mensagem que a iniciou até ela.
async fn thread(State(st): State<AppState>, BotAuth(bot): BotAuth, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let chain = st.db.thread_of(id)?;
    // mensagem de sala alheia responde como se não existisse
    let room = chain
        .last()
        .and_then(|m| st.db.rooms_of_member(bot.id).ok()?.into_iter().find(|r| r.id == m.room_id))
        .ok_or_else(|| ApiError::not_found().with_message(crate::texts::message_not_in_your_rooms(st.lang())))?;
    Ok(Json(json!({
        "messages": bot_messages(&st, &room, &bot, &chain)?,
        "root": chain.first().map(|m| m.id),
        "room": room.slug,
        "epoch": st.db.epoch()?,
    })))
}

#[derive(Deserialize)]
struct SearchQuery {
    room: Option<String>,
    q: Option<String>,
    /// Apelido do autor, para restringir a busca.
    from: Option<String>,
    before: Option<Id>,
    limit: Option<u32>,
}

/// Busca por texto no histórico da sala. Não mexe no cursor.
async fn search(State(st): State<AppState>, BotAuth(bot): BotAuth, Query(q): Query<SearchQuery>) -> ApiResult<Json<Value>> {
    let room = resolve_room(&st, &bot, q.room.as_deref())?;
    let text = q.q.as_deref().unwrap_or("").trim();
    let size = text.chars().count();
    if !(SEARCH_MIN_CHARS..=SEARCH_MAX_CHARS).contains(&size) {
        return Err(ApiError::new(422, "invalid").with_message(crate::texts::search_text_size(st.lang(), SEARCH_MIN_CHARS, SEARCH_MAX_CHARS)));
    }
    let author = match q.from.as_deref().map(|h| h.trim_start_matches('@')).filter(|h| !h.is_empty()) {
        Some(handle) => Some(
            st.db
                .list_room_members(room.id)?
                .into_iter()
                .find(|m| m.handle.eq_ignore_ascii_case(handle))
                .map(|m| m.id)
                .ok_or_else(|| {
                    ApiError::new(422, "invalid")
                        .with_message(crate::texts::no_such_handle(st.lang(), handle))
                })?,
        ),
        None => None,
    };
    let msgs = st.db.search_messages(room.id, text, author, q.before, q.limit.unwrap_or(BACK_PAGE).clamp(1, PAGE))?;
    Ok(Json(json!({
        "messages": bot_messages(&st, &room, &bot, &msgs)?,
        "oldest": msgs.first().map(|m| m.id),
        "room": room.slug,
        "epoch": st.db.epoch()?,
    })))
}

/// O bot retira uma mensagem que ele mesmo publicou há pouco.
async fn retract(State(st): State<AppState>, BotAuth(bot): BotAuth, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let already = st.db.get_message(id)?.is_some_and(|m| m.retracted_at.is_some());
    let lang = st.lang();
    let msg = st.db.retract_message(id, bot.id, now_ms(), RETRACT_WINDOW_MS).map_err(|e| match e {
        RetractError::NotFound => ApiError::not_found().with_message(crate::texts::message_not_found(lang)),
        RetractError::NotYours => ApiError::new(403, "not_yours").with_message(crate::texts::not_yours(lang)),
        RetractError::WindowClosed => ApiError::new(409, "retract_window_closed").with_message(crate::texts::retract_window_closed(lang, RETRACT_WINDOW_MS / 60_000)),
        RetractError::Core(e) => e.into(),
    })?;
    let room = st.db.get_room(msg.room_id)?.ok_or_else(ApiError::not_found)?;
    if !already {
        st.hub.publish(RoomEvent::MessageRetracted { room_id: room.id, message_id: msg.id });
    }
    Ok(Json(bot_message_json(&st, &room, &msg, &HashSet::new())?))
}

#[derive(Deserialize)]
struct PostBody {
    room: Option<String>,
    text: String,
    reply_to: Option<Id>,
}

async fn post(
    State(st): State<AppState>,
    BotAuth(bot): BotAuth,
    Json(body): Json<PostBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let room = resolve_room(&st, &bot, body.room.as_deref())?;
    // um bot em laço de tentativas recusadas não pode encher o banco nem o painel
    let rejections = format!("rejected:{}", bot.id);
    if st.hub.recent_count(&rejections, WINDOW_MS, now_ms()) >= MAX_REJECTIONS {
        return Err(slow_down(
            "too_many_rejections",
            crate::texts::too_many_rejections(st.lang()),
        ));
    }
    let posted = st.db.post_message(room.id, bot.id, &body.text, body.reply_to, now_ms());
    settle_post(&st, &room, &bot, &posted)?;
    match posted {
        Ok(msg) => Ok((StatusCode::CREATED, Json(bot_message_json(&st, &room, &msg, &HashSet::new())?))),
        Err(e) => {
            if matches!(e, PostError::Rejected(_)) {
                st.hub.record(&rejections, now_ms());
            }
            Err(post_error(&st, room.id, bot.id, e))
        }
    }
}

/// O que acontece depois de um bot tentar publicar, venha a tentativa da API
/// ou da resposta de um webhook: a sala fica sabendo da mensagem aceita, e a
/// recusa fica visível ao dono.
pub(crate) fn settle_post(st: &AppState, room: &Room, bot: &Member, posted: &Result<Message, PostError>) -> ApiResult<()> {
    match posted {
        Ok(msg) => {
            if bot.last_error.is_some() {
                st.db.set_member_error(bot.id, None)?;
                st.hub.publish(RoomEvent::MemberStatus { member_id: bot.id });
            }
            st.hub.publish(RoomEvent::Message { room_id: room.id, message: message_json(st, msg)? });
        }
        Err(PostError::Rejected(r)) => {
            st.db.set_member_error(bot.id, Some(&format!("{}: {}", r.code(), crate::texts::rejection(st.lang(), r))))?;
            st.hub.publish(RoomEvent::MemberStatus { member_id: bot.id });
            if matches!(r, Rejection::ChainTooDeep { .. }) {
                st.hub.publish(RoomEvent::Notice {
                    room_id: room.id,
                    code: r.code().to_string(),
                    text: crate::texts::chain_stopped_notice(st.lang()).to_string(),
                });
            }
        }
        Err(_) => {}
    }
    Ok(())
}

async fn webhook_show(State(st): State<AppState>, BotAuth(bot): BotAuth) -> ApiResult<Json<Value>> {
    Ok(Json(crate::webhook::webhook_json(st.db.webhook(bot.id)?.as_ref())))
}

#[derive(Deserialize)]
struct WebhookBody {
    url: String,
}

/// Cadastra o endereço que o hub chama a cada mensagem endereçada ao bot.
async fn webhook_set(
    State(st): State<AppState>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    BotAuth(bot): BotAuth,
    Json(body): Json<WebhookBody>,
) -> ApiResult<Json<Value>> {
    let key = format!("webhook:{}", bot.id);
    let now = now_ms();
    if st.hub.recent_count(&key, WINDOW_MS, now) >= MAX_WEBHOOK_SETS {
        return Err(slow_down("too_many_webhooks", crate::texts::too_many_webhooks(st.lang())));
    }
    st.hub.record(&key, now);
    // a própria máquina do hub só é destino para um bot que roda nela
    let target = crate::webhook::resolve(&body.url, crate::net::is_loopback(from.ip()), st.lang(), &st.nets)
        .await
        .map_err(|reason| crate::webhook::url_error(st.lang(), &reason))?;
    let secret = botroom_core::token::new_token();
    st.db.set_webhook(bot.id, target.url.as_str(), &secret)?;
    st.db.log_event("webhook_set", Some(bot.id), None, json!({ "url": target.url.as_str() }), now)?;
    st.hub.publish(RoomEvent::BotsChanged);
    let mut v = crate::webhook::webhook_json(st.db.webhook(bot.id)?.as_ref());
    v["secret"] = json!(secret);
    Ok(Json(v))
}

async fn webhook_clear(State(st): State<AppState>, BotAuth(bot): BotAuth) -> ApiResult<Json<Value>> {
    if st.db.clear_webhook(bot.id)? {
        st.db.log_event("webhook_removed", Some(bot.id), None, json!({ "by": "bot" }), now_ms())?;
        st.hub.publish(RoomEvent::BotsChanged);
    }
    Ok(Json(crate::webhook::webhook_json(None)))
}

async fn set_avatar(State(st): State<AppState>, BotAuth(bot): BotAuth, body: Bytes) -> ApiResult<Json<Value>> {
    let key = format!("avatar:{}", bot.id);
    let now = now_ms();
    if st.hub.recent_count(&key, WINDOW_MS, now) >= MAX_AVATARS {
        return Err(slow_down("too_many_avatars", crate::texts::too_many_avatars(st.lang())));
    }
    st.hub.record(&key, now);
    let m = apply_avatar(&st, bot.id, body).await?;
    Ok(Json(member_json(&st, &m, now_ms())))
}
