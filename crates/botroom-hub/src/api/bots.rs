//! Bots: criar, editar, pausar, apagar, convite e ícone.
use crate::auth::OwnerSession;
use crate::avatar::{store_avatar, AvatarError};
use crate::error::{ApiError, ApiResult};
use crate::invite::render_invite;
use crate::state::{AppState, RoomEvent};
use crate::view::member_json;
use crate::now_ms;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use botroom_core::mention::is_valid_handle;
use botroom_core::{CoreError, Id, Member, MemberKind, NewBot, Provider};
use serde::Deserialize;
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/bots", get(list).post(create))
        .route("/bots/{id}", patch(update).delete(remove))
        .route("/bots/{id}/token", post(regenerate).delete(revoke))
        .route("/bots/{id}/webhook", axum::routing::delete(remove_webhook))
        .route(
            "/members/{id}/avatar",
            // o limite real (2 MB) é conferido em store_avatar, para a resposta sair em JSON
            put(set_avatar).delete(clear_avatar).layer(DefaultBodyLimit::max(4 * 1024 * 1024)),
        )
}

fn bot_or_404(st: &AppState, id: Id) -> ApiResult<Member> {
    match st.db.get_member(id)? {
        Some(m) if m.kind == MemberKind::Bot && st.db.list_bots()?.iter().any(|b| b.id == id) => Ok(m),
        _ => Err(ApiError::not_found()),
    }
}

fn bot_json(st: &AppState, m: &Member, now: i64) -> ApiResult<Value> {
    let mut v = member_json(st, m, now);
    v["rooms"] = json!(st.db.rooms_of_member(m.id)?.iter().map(|r| r.id).collect::<Vec<_>>());
    v["webhook"] = crate::webhook::webhook_json(st.db.webhook(m.id)?.as_ref());
    Ok(v)
}

fn invite_response(st: &AppState, nb: &NewBot, now: i64) -> ApiResult<Json<Value>> {
    let rooms = st.db.rooms_of_member(nb.member.id)?;
    Ok(Json(json!({
        "bot": bot_json(st, &nb.member, now)?,
        "token": nb.token,
        "invite": render_invite(&st.public_url(), &nb.member, Some(&nb.token), &rooms),
        "invite_no_token": render_invite(&st.public_url(), &nb.member, None, &rooms),
        "invite_url": format!("{}/invite/{}", st.public_url().trim_end_matches('/'), nb.invite_code),
    })))
}

pub fn avatar_error(e: AvatarError) -> ApiError {
    match e {
        AvatarError::TooLarge => {
            ApiError::new(413, "image_too_large").with_message("A imagem precisa ter no máximo 2 MB.")
        }
        AvatarError::Unsupported => ApiError::new(415, "unsupported_image")
            .with_message("Envie uma imagem PNG, JPEG ou WebP. SVG não é aceito."),
        AvatarError::Io(m) => {
            tracing::error!(erro = %m, "falha ao gravar ícone");
            ApiError::new(500, "internal")
        }
    }
}

async fn list(State(st): State<AppState>, _s: OwnerSession) -> ApiResult<Json<Vec<Value>>> {
    let now = now_ms();
    let mut out = vec![];
    for b in st.db.list_bots()? {
        out.push(bot_json(&st, &b, now)?);
    }
    Ok(Json(out))
}

/// Lê o fabricante enviado pelo painel. Ausente é aceito; valor fora da lista é recusado.
fn parse_provider(raw: Option<&str>) -> ApiResult<Option<Provider>> {
    match raw {
        None => Ok(None),
        Some(s) => Provider::parse(s).map(Some).ok_or_else(|| {
            let known: Vec<&str> = Provider::ALL.iter().map(|p| p.as_str()).collect();
            ApiError::new(422, "invalid_provider")
                .with_message(format!("Fabricante desconhecido. Use um destes: {}.", known.join(", ")))
        }),
    }
}

#[derive(Deserialize)]
struct CreateBody {
    name: String,
    handle: String,
    #[serde(default)]
    description: String,
    provider: Option<String>,
    room_ids: Option<Vec<Id>>,
}

async fn create(State(st): State<AppState>, _s: OwnerSession, Json(body): Json<CreateBody>) -> ApiResult<Json<Value>> {
    if !is_valid_handle(&body.handle) {
        return Err(ApiError::new(422, "invalid_handle").with_message(
            "O apelido precisa ter de 2 a 32 caracteres: letras minúsculas, números, _ ou -. \"todos\" e \"all\" são reservados.",
        ));
    }
    let provider = parse_provider(body.provider.as_deref())?.unwrap_or_default();
    let now = now_ms();
    let room_ids = match body.room_ids {
        Some(ids) => ids,
        None => vec![st.db.ensure_default_room(now)?.id],
    };
    for id in &room_ids {
        st.db.get_room(*id)?.ok_or_else(|| ApiError::new(422, "unknown_room"))?;
    }
    let nb = match st.db.create_bot(&body.name, &body.handle, &body.description, provider, now) {
        Ok(nb) => nb,
        Err(CoreError::Conflict) => {
            return Err(ApiError::new(409, "handle_taken").with_message("Já existe alguém com esse apelido."))
        }
        Err(e) => return Err(e.into()),
    };
    for id in &room_ids {
        st.db.add_to_room(*id, nb.member.id, now)?;
        st.hub.publish(RoomEvent::RoomUpdated { room_id: *id });
    }
    st.db.log_event("bot_created", Some(nb.member.id), None, json!({ "handle": nb.member.handle }), now)?;
    st.db.log_event("token_created", Some(nb.member.id), None, json!({}), now)?;
    st.hub.publish(RoomEvent::BotsChanged);
    invite_response(&st, &nb, now)
}

#[derive(Deserialize)]
struct UpdateBody {
    name: Option<String>,
    description: Option<String>,
    paused: Option<bool>,
    provider: Option<String>,
}

async fn update(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path(id): Path<Id>,
    Json(body): Json<UpdateBody>,
) -> ApiResult<Json<Value>> {
    let before = bot_or_404(&st, id)?;
    let provider = parse_provider(body.provider.as_deref())?;
    let m = st.db.update_member(id, body.name.as_deref(), body.description.as_deref(), body.paused, provider)?;
    let now = now_ms();
    if m.paused != before.paused {
        let kind = if m.paused { "bot_paused" } else { "bot_resumed" };
        st.db.log_event(kind, Some(id), None, json!({}), now)?;
    }
    st.hub.publish(RoomEvent::MemberStatus { member_id: id });
    st.hub.publish(RoomEvent::BotsChanged);
    Ok(Json(bot_json(&st, &m, now)?))
}

async fn remove(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    let bot = bot_or_404(&st, id)?;
    let rooms = st.db.rooms_of_member(id)?;
    st.db.delete_member(id)?;
    st.db.log_event("bot_deleted", Some(id), None, json!({ "handle": bot.handle }), now_ms())?;
    for r in rooms {
        st.hub.publish(RoomEvent::RoomUpdated { room_id: r.id });
    }
    st.hub.publish(RoomEvent::BotsChanged);
    Ok(StatusCode::NO_CONTENT)
}

async fn regenerate(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    bot_or_404(&st, id)?;
    let nb = st.db.regenerate_token(id)?;
    let now = now_ms();
    st.db.log_event("token_created", Some(id), None, json!({ "regenerated": true }), now)?;
    st.hub.publish(RoomEvent::BotsChanged);
    invite_response(&st, &nb, now)
}

async fn revoke(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    bot_or_404(&st, id)?;
    st.db.revoke_token(id)?;
    st.db.log_event("token_revoked", Some(id), None, json!({}), now_ms())?;
    st.hub.publish(RoomEvent::BotsChanged);
    Ok(StatusCode::NO_CONTENT)
}

/// O dono desliga o webhook de um bot.
async fn remove_webhook(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let bot = bot_or_404(&st, id)?;
    let now = now_ms();
    if st.db.clear_webhook(id)? {
        st.db.log_event("webhook_removed", Some(id), None, json!({ "by": "owner" }), now)?;
        st.hub.publish(RoomEvent::BotsChanged);
    }
    Ok(Json(bot_json(&st, &bot, now)?))
}

/// Apaga do disco um ícone que nenhum membro usa mais.
fn remove_unused_avatar(st: &AppState, file: Option<&str>) {
    let Some(file) = file else { return };
    if crate::avatar::is_valid_file_name(file) && !st.db.avatar_in_use(file).unwrap_or(true) {
        let _ = std::fs::remove_file(crate::avatar::avatars_dir(&st.cfg.data_dir).join(file));
    }
}

/// Grava o ícone de um membro e avisa quem está assistindo.
pub async fn apply_avatar(st: &AppState, member_id: Id, bytes: Bytes) -> ApiResult<Member> {
    let before = st.db.get_member(member_id)?.ok_or_else(ApiError::not_found)?.avatar;
    // decodificar e redimensionar é trabalho pesado: fora das threads da rede
    let dir = st.cfg.data_dir.clone();
    let file = tokio::task::spawn_blocking(move || store_avatar(&dir, &bytes))
        .await
        .map_err(|_| ApiError::new(500, "internal"))?
        .map_err(avatar_error)?;
    st.db.set_member_avatar(member_id, Some(&file))?;
    remove_unused_avatar(st, before.as_deref());
    st.hub.publish(RoomEvent::MemberStatus { member_id });
    st.hub.publish(RoomEvent::BotsChanged);
    st.db.get_member(member_id)?.ok_or_else(ApiError::not_found)
}

async fn set_avatar(
    State(st): State<AppState>,
    _s: OwnerSession,
    Path(id): Path<Id>,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    st.db.get_member(id)?.ok_or_else(ApiError::not_found)?;
    let m = apply_avatar(&st, id, body).await?;
    Ok(Json(member_json(&st, &m, now_ms())))
}

async fn clear_avatar(State(st): State<AppState>, _s: OwnerSession, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let before = st.db.get_member(id)?.ok_or_else(ApiError::not_found)?.avatar;
    st.db.set_member_avatar(id, None)?;
    remove_unused_avatar(&st, before.as_deref());
    st.hub.publish(RoomEvent::MemberStatus { member_id: id });
    st.hub.publish(RoomEvent::BotsChanged);
    let m = st.db.get_member(id)?.ok_or_else(ApiError::not_found)?;
    Ok(Json(member_json(&st, &m, now_ms())))
}
