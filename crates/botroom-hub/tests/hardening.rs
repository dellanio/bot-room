//! Achados da revisão final: o que um bot ou um processo local mal comportado
//! não pode conseguir.

mod common;
use common::*;
use serde_json::{json, Value};
use std::time::Duration;

fn png(color: u8) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba([color, 120, 200, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

#[tokio::test]
async fn foreign_origin_cannot_mutate_or_listen() {
    let (hub, owner) = spawn_with_owner().await;
    let (id, token) = create_bot(&hub, &owner, "Grok Bot", "grok").await;
    let regen = hub.url(&format!("/api/v1/bots/{id}/token"));

    // página servida de outra porta da mesma máquina: mesmo "site" para o cookie
    let r = owner.post(&regen).header("Origin", "http://127.0.0.1:1").send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"], "bad_origin");
    let me = reqwest::Client::new().get(hub.url("/bot/v1/me")).bearer_auth(&token).send().await.unwrap();
    assert_eq!(me.status(), 200, "o token do bot não foi trocado");

    let ws = |origin: String| {
        owner
            .get(hub.url("/ws"))
            .header("Origin", origin)
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ==")
            .send()
    };
    assert_eq!(ws("http://127.0.0.1:1".into()).await.unwrap().status(), 403);
    assert_eq!(ws("null".into()).await.unwrap().status(), 403);
    assert_eq!(ws(hub.base.clone()).await.unwrap().status(), 101);

    // o próprio painel continua funcionando
    let r = owner.post(&regen).header("Origin", &hub.base).send().await.unwrap();
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn local_secret_failures_do_not_block_password_login() {
    let (hub, _owner) = spawn_with_owner().await;
    let attacker = reqwest::Client::new();
    for _ in 0..8 {
        let r = attacker.post(hub.url("/api/v1/session/local")).json(&json!({ "secret": "errado" })).send().await.unwrap();
        assert!(r.status() == 401 || r.status() == 429);
    }
    let r = client().post(hub.url("/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap();
    assert_eq!(r.status(), 200, "o dono continua conseguindo entrar com a senha");
}

#[tokio::test]
async fn panel_secret_is_private() {
    let hub = spawn().await;
    let path = hub.dir.path().join("panel.secret");
    assert!(path.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "só o dono do arquivo lê o segredo: {mode:o}");
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("icacls").arg(&path).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(!text.contains("(I)"), "o arquivo não herda permissões da pasta: {text}");
    }
    // e o hub continua conseguindo ler o próprio segredo
    assert_eq!(std::fs::read_to_string(&path).unwrap().trim(), hub.state.panel_secret.as_str());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_polls_are_capped() {
    let (hub, owner) = spawn_with_owner().await;
    let (_, token) = create_bot(&hub, &owner, "Grok Bot", "grok").await;
    let http = reqwest::Client::new();
    let mut open = Vec::new();
    for _ in 0..4 {
        let req = http.get(hub.url("/bot/v1/messages?wait=5")).bearer_auth(&token);
        open.push(tokio::spawn(async move { req.send().await.unwrap().status() }));
    }
    tokio::time::sleep(Duration::from_millis(400)).await;
    let r = http.get(hub.url("/bot/v1/messages?wait=5")).bearer_auth(&token).send().await.unwrap();
    assert_eq!(r.status(), 429);
    assert_eq!(json(r).await["error"], "too_many_polls");
    for t in open {
        t.abort();
    }
}

#[tokio::test]
async fn owner_photo_shows_on_the_owner_and_on_their_messages() {
    let (hub, owner) = spawn_with_owner().await;
    let me = json(owner.get(hub.url("/api/v1/me")).send().await.unwrap()).await;
    assert!(me["avatar_url"].is_null(), "{me}");
    let id = me["id"].as_i64().unwrap();

    let r = owner.put(hub.url(&format!("/api/v1/members/{id}/avatar"))).body(png(10)).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let url = json(r).await["avatar_url"].as_str().unwrap().to_string();
    assert!(url.starts_with("/avatars/"), "{url}");
    assert_eq!(json(owner.get(hub.url("/api/v1/me")).send().await.unwrap()).await["avatar_url"], url);
    assert_eq!(owner.get(hub.url(&url)).send().await.unwrap().status(), 200);

    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    let room = rooms[0]["id"].as_i64().unwrap();
    owner.post(hub.url(&format!("/api/v1/rooms/{room}/messages"))).json(&json!({ "text": "oi" })).send().await.unwrap();
    let hist = json(owner.get(hub.url(&format!("/api/v1/rooms/{room}/messages"))).send().await.unwrap()).await;
    assert_eq!(hist[0]["author"]["avatar_url"], url);

    // tirar a foto devolve as iniciais
    assert_eq!(owner.delete(hub.url(&format!("/api/v1/members/{id}/avatar"))).send().await.unwrap().status(), 200);
    assert!(json(owner.get(hub.url("/api/v1/me")).send().await.unwrap()).await["avatar_url"].is_null());
}

#[tokio::test]
async fn rejection_spam_is_bounded() {
    let (hub, owner) = spawn_with_owner().await;
    let (_, token) = create_bot(&hub, &owner, "Grok Bot", "grok").await;
    let http = reqwest::Client::new();
    let mut last: Value = Value::Null;
    for _ in 0..30 {
        let r = http.post(hub.url("/bot/v1/messages")).bearer_auth(&token).json(&json!({ "text": "@todos acordem" })).send().await.unwrap();
        assert!(r.status() == 409 || r.status() == 429);
        last = json(r).await;
    }
    assert_eq!(last["error"], "too_many_rejections");
    let rows = hub.state.db.list_events_filtered(None, 100, Some("message_rejected")).unwrap();
    assert!(rows.len() <= 10, "no máximo 10 recusas registradas por minuto, vieram {}", rows.len());
}

#[tokio::test]
async fn auth_failure_audit_is_bounded() {
    let hub = spawn().await;
    let http = reqwest::Client::new();
    for _ in 0..25 {
        assert_eq!(http.get(hub.url("/bot/v1/me")).bearer_auth("br_errado").send().await.unwrap().status(), 401);
    }
    let rows = hub.state.db.list_events_filtered(None, 100, Some("bot_auth_failed")).unwrap();
    assert!(rows.len() <= 5, "vieram {}", rows.len());
}

#[tokio::test]
async fn replaced_avatar_file_is_removed() {
    let (hub, owner) = spawn_with_owner().await;
    let (_, token) = create_bot(&hub, &owner, "Grok Bot", "grok").await;
    let http = reqwest::Client::new();
    for color in [10u8, 200] {
        let r = http.put(hub.url("/bot/v1/avatar")).bearer_auth(&token).body(png(color)).send().await.unwrap();
        assert_eq!(r.status(), 200);
    }
    let files = std::fs::read_dir(hub.dir.path().join("avatars")).unwrap().count();
    assert_eq!(files, 1, "o ícone antigo foi apagado");
}
