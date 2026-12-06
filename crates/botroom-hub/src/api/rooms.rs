//! Salas: listar, criar, ajustar, histórico, publicar e membros.
use crate::auth::OwnerSession;
use crate::error::{ApiError, ApiResult};
use crate::state::{AppState, RoomEvent};
use crate::view::{member_json, message_json, post_error};
use crate::now_ms;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use botroom_core::{CoreError, Id, Room, RoomSettings};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/rooms", get(list).post(create))
        .route("/rooms/{id}", patch(update))
        .route("/rooms/{id}/messages", get(history).post(post_message))
        .route("/rooms/{id}/members", get(members))
        .route("/rooms/{id}/members/{member_id}", put(add_member).delete(remove_member))
}

fn room_or_404(st: &AppState, id: Id) -> ApiResult<Room> {
    st.db.get_room(id)?.ok_or_else(ApiError::not_found)
}

/// "Laboratório de Ideias" → "laboratorio-de-ideias".
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "sala".into() } else { out }
}

fn validate_settings(s: &RoomSettings) -> ApiResult<()> {
    let ok = (1..=50).contains(&s.max_chain_depth)
        && (1..=120).contains(&s.bot_msgs_per_min)
        && (1..=600).contains(&s.room_msgs_per_min)
        && (100..=32_000).contains(&s.max_message_chars);
    if ok {
        Ok(())
    } else {
        Err(ApiError::new(422, "invalid_settings").with_message(
            "Limites fora da faixa: cadeia de 1 a 50, mensagens por minuto de 1 a 120 por bot e de 1 a 600 por sala, \
             tamanho de 100 a 32000 caracteres.",
        ))
    }
}

async fn list(State(st): State<AppState>, _s: OwnerSession) -> ApiResult<Json<Vec<Room>>> {
    Ok(Json(st.db.list_rooms()?))
}

#[derive(Deserialize)]
struct CreateBody {
    name: String,
}

async fn create(State(st): State<AppState>, _s: OwnerSession, Json(body): Json<CreateBody>) -> ApiResult<Json<Room>> {
    let now = now_ms();
    let base = slugify(&body.name);
    let mut room = None;
    for n in 1..=50 {
        let slug = if n == 1 { base.clone() } else { format!("{base}-{n}") };
        match st.db.create_room(&slug, &body.name, now) {
            Ok(r) => {
                room = Some(r);
                break;
            }
            Err(CoreError::Conflict) => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let room = room.ok_or_else(|| ApiError::new(409, "conflict"))?;
    if let Some(owner) = st.db.owner()? {
        st.db.add_to_room(room.id, owner.id, now)?;
    }
    st.db.log_event("room_created", None, Some(room.id), json!({ "name": room.name }), now)?;
    st.hub.publish(RoomEvent::RoomUpdated { room_id: room.id });
    Ok(Json(room))
}

#[derive(Deserialize)]
struct UpdateBody {
    name: Option<String>,
    settings: Option<RoomSettings>,
    paused: Option<bool>,
}

async fn update(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path(id): Path<Id>,
    Json(body): Json<UpdateBody>,
) -> ApiResult<Json<Room>> {
    let before = room_or_404(&st, id)?;
    if let Some(s) = &body.settings {
        validate_settings(s)?;
    }
    let room = st.db.update_room(id, body.name.as_deref(), body.settings.as_ref(), body.paused)?;
    let now = now_ms();
    if room.paused != before.paused {
        let kind = if room.paused { "room_paused" } else { "room_resumed" };
        st.db.log_event(kind, None, Some(id), json!({}), now)?;
    }
    if body.settings.is_some() && room.settings != before.settings {
        st.db.log_event("room_settings_changed", None, Some(id), json!(room.settings), now)?;
    }
    st.hub.publish(RoomEvent::RoomUpdated { room_id: id });
    Ok(Json(room))
}

#[derive(Deserialize)]
struct HistoryQuery {
    before: Option<Id>,
    limit: Option<u32>,
}

async fn history(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path(id): Path<Id>,
    Query(q): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<Value>>> {
    room_or_404(&st, id)?;
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let msgs = st.db.messages_before(id, q.before, limit)?;
    let mut out = Vec::with_capacity(msgs.len());
    for m in &msgs {
        out.push(message_json(&st, m)?);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
struct PostBody {
    text: String,
    reply_to: Option<Id>,
}

async fn post_message(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path(id): Path<Id>,
    Json(body): Json<PostBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let owner = st.db.owner()?.ok_or_else(ApiError::unauthorized)?;
    let msg = st
        .db
        .post_message(id, owner.id, &body.text, body.reply_to, now_ms())
        .map_err(|e| post_error(&st, id, owner.id, e))?;
    let view = message_json(&st, &msg)?;
    st.hub.publish(RoomEvent::Message { room_id: id, message: view.clone() });
    Ok((StatusCode::CREATED, Json(view)))
}

async fn members(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<Json<Vec<Value>>> {
    room_or_404(&st, id)?;
    let now = now_ms();
    Ok(Json(st.db.list_room_members(id)?.iter().map(|m| member_json(&st, m, now)).collect()))
}

async fn add_member(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path((id, member_id)): Path<(Id, Id)>,
) -> ApiResult<StatusCode> {
    room_or_404(&st, id)?;
    st.db.get_member(member_id)?.ok_or_else(ApiError::not_found)?;
    st.db.add_to_room(id, member_id, now_ms())?;
    st.hub.publish(RoomEvent::RoomUpdated { room_id: id });
    st.hub.publish(RoomEvent::BotsChanged);
    Ok(StatusCode::NO_CONTENT)
}

async fn remove_member(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path((id, member_id)): Path<(Id, Id)>,
) -> ApiResult<StatusCode> {
    room_or_404(&st, id)?;
    if st.db.owner()?.is_some_and(|o| o.id == member_id) {
        return Err(ApiError::new(422, "owner_stays").with_message("O dono não pode sair da própria sala."));
    }
    st.db.remove_from_room(id, member_id)?;
    st.hub.publish(RoomEvent::RoomUpdated { room_id: id });
    st.hub.publish(RoomEvent::BotsChanged);
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Laboratório de Ideias"), "laboratorio-de-ideias");
        assert_eq!(slugify("  Ação & Reação!! "), "acao-reacao");
        assert_eq!(slugify("日本"), "sala");
    }
}
