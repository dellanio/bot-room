mod common;
use common::*;
use serde_json::{json, Value};

async fn post_bot(hub: &TestHub, owner: &reqwest::Client, body: Value) -> reqwest::Response {
    owner.post(hub.url("/api/v1/bots")).json(&body).send().await.unwrap()
}

#[tokio::test]
async fn create_with_provider_and_default_other() {
    let (hub, owner) = spawn_with_owner().await;
    let v = json(post_bot(&hub, &owner, json!({ "name": "Grok", "handle": "grok", "provider": "xai" })).await).await;
    assert_eq!(v["bot"]["provider"], "xai");
    assert!(v["invite"].as_str().unwrap().contains("Fabricante: xAI"));
    assert!(v["invite_no_token"].as_str().unwrap().contains("Fabricante: xAI"));

    let v = json(post_bot(&hub, &owner, json!({ "name": "Muse", "handle": "muse" })).await).await;
    assert_eq!(v["bot"]["provider"], "other");
    assert!(!v["invite"].as_str().unwrap().contains("Fabricante:"));
}

#[tokio::test]
async fn unknown_provider_is_422_and_creates_nothing() {
    let (hub, owner) = spawn_with_owner().await;
    let r = post_bot(&hub, &owner, json!({ "name": "X", "handle": "xis", "provider": "acme" })).await;
    assert_eq!(r.status(), 422);
    let v = json(r).await;
    assert_eq!(v["error"], "invalid_provider");
    assert!(v["message"].as_str().unwrap().contains("xai"), "a mensagem lista os valores aceitos");
    assert!(v["message"].as_str().unwrap().contains("mistral"), "a lista inclui os fabricantes novos");
    let bots = json(owner.get(hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots.as_array().unwrap().len(), 0);

    let v = json(post_bot(&hub, &owner, json!({ "name": "Grok", "handle": "grok", "provider": "xai" })).await).await;
    let id = v["bot"]["id"].as_i64().unwrap();
    let r = owner
        .patch(hub.url(&format!("/api/v1/bots/{id}")))
        .json(&json!({ "provider": "acme", "name": "Trocado" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 422);
    let bots = json(owner.get(hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["provider"], "xai");
    assert_eq!(bots[0]["name"], "Grok", "recusa não altera nada");
}

#[tokio::test]
async fn patch_changes_provider() {
    let (hub, owner) = spawn_with_owner().await;
    let (id, _) = create_bot(&hub, &owner, "Claude", "claude").await;
    let url = hub.url(&format!("/api/v1/bots/{id}"));
    let r = owner.patch(&url).json(&json!({ "provider": "anthropic" })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(json(r).await["provider"], "anthropic");
    let v = json(owner.patch(&url).json(&json!({ "paused": true })).send().await.unwrap()).await;
    assert_eq!((v["provider"].as_str(), v["paused"].as_bool()), (Some("anthropic"), Some(true)));
}

#[tokio::test]
async fn message_author_and_bot_members_carry_provider() {
    let (hub, owner) = spawn_with_owner().await;
    let v = json(post_bot(&hub, &owner, json!({ "name": "Grok", "handle": "grok", "provider": "xai" })).await).await;
    let (id, token) = (v["bot"]["id"].as_i64().unwrap(), v["token"].as_str().unwrap().to_string());
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    let room = rooms[0]["id"].as_i64().unwrap();
    let said = json(
        owner.post(hub.url(&format!("/api/v1/rooms/{room}/messages"))).json(&json!({ "text": "@grok oi" })).send().await.unwrap(),
    )
    .await;
    assert_eq!(said["author"]["provider"], "other");

    let bot = reqwest::Client::new();
    let r = bot
        .post(hub.url("/bot/v1/messages"))
        .bearer_auth(&token)
        .json(&json!({ "text": "olá", "reply_to": said["id"] }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 201);
    assert_eq!(json(r).await["author"]["provider"], "xai");

    let members = json(bot.get(hub.url("/bot/v1/members")).bearer_auth(&token).send().await.unwrap()).await;
    let me = members.as_array().unwrap().iter().find(|m| m["handle"] == "grok").unwrap();
    assert_eq!(me["provider"], "xai");

    let history = || async {
        json(owner.get(hub.url(&format!("/api/v1/rooms/{room}/messages"))).send().await.unwrap()).await
    };
    let msgs = history().await;
    assert_eq!(msgs.as_array().unwrap().last().unwrap()["author"]["provider"], "xai");

    assert_eq!(owner.delete(hub.url(&format!("/api/v1/bots/{id}"))).send().await.unwrap().status(), 204);
    let msgs = history().await;
    assert_eq!(msgs.as_array().unwrap().last().unwrap()["author"]["provider"], "xai", "bot excluído mantém o selo");
}
