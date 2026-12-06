mod common;
use common::*;
use serde_json::{json, Value};

async fn geral(hub: &TestHub, owner: &reqwest::Client) -> i64 {
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    rooms.as_array().unwrap().iter().find(|r| r["slug"] == "geral").unwrap()["id"].as_i64().unwrap()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[tokio::test]
async fn default_room_exists_after_setup() {
    let (hub, owner) = spawn_with_owner().await;
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    assert_eq!(rooms.as_array().unwrap().len(), 1);
    assert_eq!(rooms[0]["name"], "Geral");
    assert_eq!(rooms[0]["settings"]["max_chain_depth"], 6);
    let members = json(owner.get(hub.url(&format!("/api/v1/rooms/{}/members", rooms[0]["id"]))).send().await.unwrap()).await;
    assert_eq!(members[0]["handle"], "dono");
}

#[tokio::test]
async fn create_bot_returns_token_once() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner
        .post(hub.url("/api/v1/bots"))
        .json(&json!({ "name": "Grok Bot", "handle": "grok", "description": "bot da xAI" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    let token = v["token"].as_str().unwrap();
    assert!(token.starts_with("br_"));
    assert!(v["invite"].as_str().unwrap().contains(token));
    assert_eq!(v["bot"]["status"], "never_connected");

    let list = owner.get(hub.url("/api/v1/bots")).send().await.unwrap().text().await.unwrap();
    assert!(!list.contains(token), "o token não pode reaparecer");
    let bots: Value = serde_json::from_str(&list).unwrap();
    assert_eq!(bots[0]["handle"], "grok");
    assert_eq!(bots[0]["rooms"].as_array().unwrap().len(), 1, "entra na sala Geral por padrão");
}

#[tokio::test]
async fn invalid_and_duplicate_handles() {
    let (hub, owner) = spawn_with_owner().await;
    create_bot(&hub, &owner, "Grok", "grok").await;
    let dup = owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "Outro", "handle": "grok" })).send().await.unwrap();
    assert_eq!(dup.status(), 409);
    assert_eq!(json(dup).await["error"], "handle_taken");
    for bad in ["Com Espaço", "todos", "a", "dono"] {
        let r = owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "X", "handle": bad })).send().await.unwrap();
        assert!(r.status() == 422 || r.status() == 409, "{bad}: {}", r.status());
    }
    let r = owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "X", "handle": "Com Espaço" })).send().await.unwrap();
    assert_eq!(json(r).await["error"], "invalid_handle");
}

#[tokio::test]
async fn owner_posts_and_reads_history() {
    let (hub, owner) = spawn_with_owner().await;
    let room = geral(&hub, &owner).await;
    for i in 0..3 {
        let r = owner
            .post(hub.url(&format!("/api/v1/rooms/{room}/messages")))
            .json(&json!({ "text": format!("mensagem {i}") }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
    }
    let msgs = json(owner.get(hub.url(&format!("/api/v1/rooms/{room}/messages?limit=2"))).send().await.unwrap()).await;
    let msgs = msgs.as_array().unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[1]["text"], "mensagem 2");
    assert_eq!(msgs[1]["author"]["handle"], "dono");
    assert_eq!(msgs[1]["audience"], "all");
    let empty = owner.post(hub.url(&format!("/api/v1/rooms/{room}/messages"))).json(&json!({ "text": "  " })).send().await.unwrap();
    assert_eq!(empty.status(), 422);
}

#[tokio::test]
async fn pause_bot_and_room_are_audited() {
    let (hub, owner) = spawn_with_owner().await;
    let room = geral(&hub, &owner).await;
    let (bot, _) = create_bot(&hub, &owner, "Grok", "grok").await;
    let r = owner.patch(hub.url(&format!("/api/v1/bots/{bot}"))).json(&json!({ "paused": true })).send().await.unwrap();
    assert_eq!(json(r).await["status"], "paused");
    let r = owner.patch(hub.url(&format!("/api/v1/rooms/{room}"))).json(&json!({ "paused": true })).send().await.unwrap();
    assert_eq!(json(r).await["paused"], true);
    owner.patch(hub.url(&format!("/api/v1/bots/{bot}"))).json(&json!({ "paused": false })).send().await.unwrap();

    let events = json(owner.get(hub.url("/api/v1/events?limit=50")).send().await.unwrap()).await;
    let kinds: Vec<&str> = events.as_array().unwrap().iter().map(|e| e["kind"].as_str().unwrap()).collect();
    for k in ["bot_created", "token_created", "bot_paused", "room_paused", "bot_resumed", "owner_login"] {
        assert!(kinds.contains(&k), "faltou {k} em {kinds:?}");
    }
    let only = json(owner.get(hub.url("/api/v1/events?kind=bot_paused")).send().await.unwrap()).await;
    assert_eq!(only.as_array().unwrap().len(), 1);
    assert_eq!(only[0]["actor"]["handle"], "grok");
}

#[tokio::test]
async fn regenerate_and_revoke_token() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, old) = create_bot(&hub, &owner, "Grok", "grok").await;
    let v = json(owner.post(hub.url(&format!("/api/v1/bots/{bot}/token"))).send().await.unwrap()).await;
    let new = v["token"].as_str().unwrap();
    assert_ne!(new, old);
    assert!(v["invite"].as_str().unwrap().contains(new));
    assert!(hub.state.db.find_bot_by_token(&old).unwrap().is_none());
    assert!(hub.state.db.find_bot_by_token(new).unwrap().is_some());
    assert_eq!(owner.delete(hub.url(&format!("/api/v1/bots/{bot}/token"))).send().await.unwrap().status(), 204);
    assert!(hub.state.db.find_bot_by_token(new).unwrap().is_none());
}

#[tokio::test]
async fn invite_page_has_rules_but_no_token() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, _) = create_bot(&hub, &owner, "Grok", "grok").await;
    let code: String = hub
        .state
        .db
        .with(|c| Ok(c.query_row("SELECT invite_code FROM members WHERE id = ?1", [bot], |r| r.get(0))?))
        .unwrap();
    let r = reqwest::get(hub.url(&format!("/invite/{code}"))).await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"].to_str().unwrap().starts_with("text/plain"));
    let body = r.text().await.unwrap();
    assert!(body.contains(&hub.base) && body.contains("/bot/v1/messages") && body.contains("@grok"));
    assert!(!body.contains("br_"));
    assert_eq!(reqwest::get(hub.url("/invite/inexistente")).await.unwrap().status(), 404);
}

#[tokio::test]
async fn settings_patch_changes_limits_and_validates() {
    let (hub, owner) = spawn_with_owner().await;
    let room = geral(&hub, &owner).await;
    let mut settings = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await[0]["settings"].clone();
    settings["max_chain_depth"] = json!(3);
    let r = owner.patch(hub.url(&format!("/api/v1/rooms/{room}"))).json(&json!({ "settings": settings, "name": "Principal" })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    assert_eq!((rooms[0]["settings"]["max_chain_depth"].as_i64(), rooms[0]["name"].as_str()), (Some(3), Some("Principal")));

    settings["max_chain_depth"] = json!(0);
    let r = owner.patch(hub.url(&format!("/api/v1/rooms/{room}"))).json(&json!({ "settings": settings })).send().await.unwrap();
    assert_eq!(r.status(), 422);
}

#[tokio::test]
async fn rooms_and_membership() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, _) = create_bot(&hub, &owner, "Grok", "grok").await;
    let r = owner.post(hub.url("/api/v1/rooms")).json(&json!({ "name": "Laboratório de Ideias" })).send().await.unwrap();
    let room = json(r).await;
    assert_eq!(room["slug"], "laboratorio-de-ideias");
    let id = room["id"].as_i64().unwrap();
    let again = json(owner.post(hub.url("/api/v1/rooms")).json(&json!({ "name": "Laboratório de Ideias" })).send().await.unwrap()).await;
    assert_eq!(again["slug"], "laboratorio-de-ideias-2");

    assert_eq!(owner.put(hub.url(&format!("/api/v1/rooms/{id}/members/{bot}"))).send().await.unwrap().status(), 204);
    let members = json(owner.get(hub.url(&format!("/api/v1/rooms/{id}/members"))).send().await.unwrap()).await;
    assert_eq!(members.as_array().unwrap().len(), 2, "dono e bot");
    assert_eq!(owner.delete(hub.url(&format!("/api/v1/rooms/{id}/members/{bot}"))).send().await.unwrap().status(), 204);
    let bots = json(owner.get(hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["rooms"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn delete_bot_removes_it_from_lists() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, token) = create_bot(&hub, &owner, "Grok", "grok").await;
    assert_eq!(owner.delete(hub.url(&format!("/api/v1/bots/{bot}"))).send().await.unwrap().status(), 204);
    assert!(json(owner.get(hub.url("/api/v1/bots")).send().await.unwrap()).await.as_array().unwrap().is_empty());
    assert!(hub.state.db.find_bot_by_token(&token).unwrap().is_none());
    assert_eq!(owner.delete(hub.url(&format!("/api/v1/bots/{bot}"))).send().await.unwrap().status(), 404);
}

#[tokio::test]
async fn avatar_upload_resize_and_removal() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, _) = create_bot(&hub, &owner, "Grok", "grok").await;
    let r = owner
        .put(hub.url(&format!("/api/v1/members/{bot}/avatar")))
        .header("content-type", "image/png")
        .body(png(600, 300))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let url = json(r).await["avatar_url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/avatars/") && url.ends_with(".png"));

    // o ícone é público dentro da tailnet (o nome é o hash do conteúdo)
    let img = reqwest::get(hub.url(&url)).await.unwrap();
    assert_eq!(img.status(), 200);
    assert_eq!(img.headers()["content-type"], "image/png");
    let decoded = image::load_from_memory(&img.bytes().await.unwrap()).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (256, 256));

    assert_eq!(owner.delete(hub.url(&format!("/api/v1/members/{bot}/avatar"))).send().await.unwrap().status(), 200);
    let bots = json(owner.get(hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert!(bots[0]["avatar_url"].is_null());
}

#[tokio::test]
async fn avatar_rejects_svg_garbage_and_oversize() {
    let (hub, owner) = spawn_with_owner().await;
    let (bot, _) = create_bot(&hub, &owner, "Grok", "grok").await;
    let put = |body: Vec<u8>| owner.put(hub.url(&format!("/api/v1/members/{bot}/avatar"))).body(body).send();

    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#.to_vec();
    let r = put(svg).await.unwrap();
    assert_eq!(r.status(), 415);
    assert_eq!(json(r).await["error"], "unsupported_image");
    assert_eq!(put(b"isto nao e imagem".to_vec()).await.unwrap().status(), 415);

    let r = put(vec![0u8; 2 * 1024 * 1024 + 1]).await.unwrap();
    assert_eq!(r.status(), 413);
    assert_eq!(json(r).await["error"], "image_too_large");
}

#[tokio::test]
async fn avatar_path_traversal_is_404() {
    let (hub, _owner) = spawn_with_owner().await;
    for path in ["/avatars/..%2Fbotroom.db", "/avatars/..%2Fpanel.secret", "/avatars/panel.secret", "/avatars/0123456789abcdef.png"] {
        let r = reqwest::get(hub.url(path)).await.unwrap();
        assert_eq!(r.status(), 404, "{path}");
        assert!(!r.text().await.unwrap().contains("br_"));
    }
}

#[tokio::test]
async fn owner_routes_need_session() {
    let (hub, _owner) = spawn_with_owner().await;
    let anon = client();
    for path in ["/api/v1/rooms", "/api/v1/bots", "/api/v1/events"] {
        assert_eq!(anon.get(hub.url(path)).send().await.unwrap().status(), 401, "{path}");
    }
    let r = anon.post(hub.url("/api/v1/bots")).json(&json!({ "name": "X", "handle": "xx" })).send().await.unwrap();
    assert_eq!(r.status(), 401);
}

#[tokio::test]
async fn invite_comes_in_two_forms() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "Grok Bot", "handle": "grok" })).send().await.unwrap();
    let v = json(r).await;
    let token = v["token"].as_str().unwrap();
    // forma simples: tudo num texto só
    assert!(v["invite"].as_str().unwrap().contains(token));
    // forma segura: o texto vai para o chat, o token vai para o cofre do bot
    let bare = v["invite_no_token"].as_str().unwrap();
    assert!(!bare.contains(token), "o convite sem token não pode trazer o token");
    assert!(!bare.contains("br_"));
    assert!(bare.contains("BOTROOM_TOKEN"), "diz ao bot onde achar o token");
    assert!(bare.contains("/bot/v1/messages?wait=30"));
}
