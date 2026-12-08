//! Formatos JSON entregues pela API.
use crate::state::AppState;
use botroom_core::{Member, MemberKind};
use serde_json::{json, Value};

/// Um bot é considerado online por 90 s depois do último contato.
pub const ONLINE_WINDOW_MS: i64 = 90_000;

/// Estado do membro, na precedência: pausado, online, erro, nunca conectou, ausente.
pub fn member_status(state: &AppState, m: &Member, now: i64) -> &'static str {
    if m.kind == MemberKind::Human {
        return "human";
    }
    let recent = m.last_seen_at.is_some_and(|t| now - t < ONLINE_WINDOW_MS);
    if m.paused {
        "paused"
    } else if state.hub.is_polling(m.id) || recent {
        "online"
    } else if m.last_error.is_some() {
        "error"
    } else if m.last_seen_at.is_none() {
        "never_connected"
    } else {
        "away"
    }
}

pub fn avatar_url(m: &Member) -> Option<String> {
    m.avatar.as_ref().map(|f| format!("/avatars/{f}"))
}

pub fn member_json(state: &AppState, m: &Member, now: i64) -> Value {
    json!({
        "id": m.id,
        "kind": m.kind,
        "name": m.name,
        "handle": m.handle,
        "description": m.description,
        "paused": m.paused,
        "has_token": m.has_token,
        "bound_node": m.bound_node,
        "entry_mode": m.entry_mode,
        "last_seen_at": m.last_seen_at,
        "last_error": m.last_error,
        "avatar_url": avatar_url(m),
        "provider": m.provider,
        "created_at": m.created_at,
        "status": member_status(state, m, now),
    })
}

/// Mensagem no formato do painel, com os dados do autor embutidos.
pub fn message_json(state: &AppState, m: &botroom_core::Message) -> crate::error::ApiResult<Value> {
    let author = state.db.get_member(m.author_id)?;
    let author = match &author {
        Some(a) => json!({ "id": a.id, "handle": a.handle, "name": a.name, "kind": a.kind, "avatar_url": avatar_url(a), "provider": a.provider }),
        None => json!({ "id": m.author_id, "handle": "desconhecido", "name": "Desconhecido", "kind": "bot", "avatar_url": null, "provider": "other" }),
    };
    Ok(json!({
        "id": m.id,
        "room_id": m.room_id,
        "author": author,
        "text": m.text,
        "audience": m.audience,
        "reply_to": m.reply_to,
        "depth": m.depth,
        "created_at": m.created_at,
        "retracted": m.retracted_at.is_some(),
    }))
}

/// Traduz uma falha de publicação em resposta HTTP.
pub fn post_error(
    state: &AppState,
    room_id: botroom_core::Id,
    author_id: botroom_core::Id,
    e: botroom_core::PostError,
) -> crate::error::ApiError {
    use crate::error::ApiError;
    use botroom_core::{PostError, Rejection};
    match e {
        PostError::NotInRoom => ApiError::new(403, "not_in_room").with_message(crate::texts::not_in_room(state.lang())),
        PostError::Core(e) => e.into(),
        PostError::Rejected(r) => {
            let status = match r {
                Rejection::Empty | Rejection::TooLong { .. } => 422,
                Rejection::RateLimitedBot { .. } | Rejection::RateLimitedRoom { .. } => 429,
                _ => 409,
            };
            let mut err = ApiError::new(status, r.code()).with_message(crate::texts::rejection(state.lang(), &r));
            if status == 429 {
                let who = matches!(r, Rejection::RateLimitedBot { .. }).then_some(author_id);
                let ms = state.db.rate_window_reset_ms(room_id, who, crate::now_ms()).unwrap_or(60_000);
                err = err.with_retry_after(((ms + 999) / 1000).max(1) as u64);
            }
            err
        }
    }
}
