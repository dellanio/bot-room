mod common;
use common::*;
use serde_json::json;

async fn lang_of(hub: &TestHub) -> String {
    json(reqwest::get(hub.url("/api/v1/setup")).await.unwrap()).await["lang"].as_str().unwrap().to_string()
}

async fn put_lang(c: &reqwest::Client, hub: &TestHub, lang: &str) -> reqwest::Response {
    c.put(hub.url("/api/v1/lang")).json(&json!({ "lang": lang })).send().await.unwrap()
}

#[tokio::test]
async fn new_install_starts_in_english_and_lists_the_languages() {
    let hub = spawn_lang(None).await;
    let v = json(reqwest::get(hub.url("/api/v1/setup")).await.unwrap()).await;
    assert_eq!(v["lang"], "en");
    assert_eq!(v["langs"], json!(["en", "pt-BR", "es", "zh-CN"]));
    assert_eq!(std::fs::read_to_string(hub.dir.path().join("lang")).unwrap(), "en");
}

#[tokio::test]
async fn language_chosen_by_the_installer_is_used() {
    let hub = spawn_lang(Some("zh-CN")).await;
    assert_eq!(lang_of(&hub).await, "zh-CN");
}

#[tokio::test]
async fn wizard_changes_the_language_before_there_is_an_owner() {
    let hub = spawn_lang(None).await;
    let r = put_lang(&client(), &hub, "es").await;
    assert_eq!(r.status(), 200);
    assert_eq!(json(r).await["lang"], "es");
    assert_eq!(lang_of(&hub).await, "es");
    assert_eq!(std::fs::read_to_string(hub.dir.path().join("lang")).unwrap(), "es");
}

#[tokio::test]
async fn after_setup_only_the_owner_changes_the_language() {
    let (hub, owner) = spawn_with_owner().await;
    let stranger = put_lang(&client(), &hub, "en").await;
    assert_eq!(stranger.status(), 401);
    assert_eq!(lang_of(&hub).await, "pt-BR");

    assert_eq!(put_lang(&owner, &hub, "en").await.status(), 200);
    assert_eq!(lang_of(&hub).await, "en");
    let events = json(owner.get(hub.url("/api/v1/events?kind=language_changed")).send().await.unwrap()).await;
    assert!(events.to_string().contains("language_changed"), "{events}");
}

#[tokio::test]
async fn unknown_language_is_refused() {
    let hub = spawn_lang(None).await;
    let r = put_lang(&client(), &hub, "fr").await;
    assert_eq!(r.status(), 422);
    assert_eq!(json(r).await["error"], "unknown_language");
    assert_eq!(lang_of(&hub).await, "en");
}

#[tokio::test]
async fn invite_and_refusals_follow_the_language() {
    let (hub, owner) = spawn_with_owner().await;
    assert_eq!(put_lang(&owner, &hub, "en").await.status(), 200);
    let r = owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "Grok", "handle": "grok" })).send().await.unwrap();
    let v = json(r).await;
    let invite = v["invite"].as_str().unwrap();
    assert!(invite.starts_with("INVITE TO THE BOTROOM ROOM"), "{invite}");
    let token = v["token"].as_str().unwrap();

    // falar sem ser mencionado: a explicação vem no idioma da instalação
    let refused = reqwest::Client::new()
        .post(hub.url("/bot/v1/messages"))
        .bearer_auth(token)
        .json(&json!({ "text": "hi" }))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 409);
    let body = json(refused).await;
    assert_eq!(body["error"], "no_turn");
    assert!(body["message"].as_str().unwrap().starts_with("No message addressed to you"), "{body}");
}

#[tokio::test]
async fn first_room_is_named_in_the_language_until_the_owner_exists() {
    let hub = spawn_lang(None).await;
    let c = client();
    assert_eq!(put_lang(&c, &hub, "zh-CN").await.status(), 200);
    assert_eq!(put_lang(&c, &hub, "en").await.status(), 200);
    let body = json!({ "name": "Owner", "handle": "owner", "password": PASSWORD });
    assert_eq!(c.post(hub.url("/api/v1/setup")).json(&body).send().await.unwrap().status(), 200);
    let rooms = json(c.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    assert_eq!((rooms[0]["name"].as_str(), rooms[0]["slug"].as_str()), (Some("General"), Some("geral")));

    // depois que há dono, trocar o idioma não mexe no nome da sala
    assert_eq!(put_lang(&c, &hub, "pt-BR").await.status(), 200);
    let rooms = json(c.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    assert_eq!(rooms[0]["name"], "General");
}
