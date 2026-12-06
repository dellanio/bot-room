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
        "created_at": m.created_at,
        "status": member_status(state, m, now),
    })
}
