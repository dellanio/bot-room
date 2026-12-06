//! Log de auditoria.
use crate::auth::OwnerSession;
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use botroom_core::Id;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new().route("/events", get(list))
}

#[derive(Deserialize)]
struct EventsQuery {
    before: Option<Id>,
    limit: Option<u32>,
    kind: Option<String>,
}

async fn list(State(st): State<AppState>, _s: OwnerSession, Query(q): Query<EventsQuery>) -> ApiResult<Json<Vec<Value>>> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let kind = q.kind.as_deref().filter(|k| !k.is_empty());
    let events = st.db.list_events_filtered(q.before, limit, kind)?;
    let mut actors: HashMap<Id, Value> = HashMap::new();
    let mut out = Vec::with_capacity(events.len());
    for e in events {
        let actor = match e.actor_id {
            Some(id) => {
                if !actors.contains_key(&id) {
                    let v = st
                        .db
                        .get_member(id)?
                        .map(|m| json!({ "id": m.id, "name": m.name, "handle": m.handle, "kind": m.kind }))
                        .unwrap_or(Value::Null);
                    actors.insert(id, v);
                }
                actors[&id].clone()
            }
            None => Value::Null,
        };
        out.push(json!({
            "id": e.id, "at": e.at, "kind": e.kind, "actor": actor, "room_id": e.room_id, "detail": e.detail,
        }));
    }
    Ok(Json(out))
}
