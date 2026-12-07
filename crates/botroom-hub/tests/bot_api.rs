mod common;
use common::*;
use serde_json::{json, Value};

struct Room {
    hub: TestHub,
    owner: reqwest::Client,
    bot: reqwest::Client,
    room_id: i64,
    grok: (i64, String),
}

impl Room {
    async fn new() -> Room {
        let (hub, owner) = spawn_with_owner().await;
        let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
        let room_id = rooms[0]["id"].as_i64().unwrap();
        let grok = create_bot(&hub, &owner, "Grok Bot", "grok").await;
        Room { hub, owner, bot: reqwest::Client::new(), room_id, grok }
    }
    async fn say(&self, text: &str) -> Value {
        let r = self
            .owner
            .post(self.hub.url(&format!("/api/v1/rooms/{}/messages", self.room_id)))
            .json(&json!({ "text": text }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        json(r).await
    }
    fn get(&self, token: &str, path: &str) -> reqwest::RequestBuilder {
        self.bot.get(self.hub.url(path)).bearer_auth(token)
    }
    async fn read(&self, token: &str, query: &str) -> Value {
        let r = self.get(token, &format!("/bot/v1/messages{query}")).send().await.unwrap();
        assert_eq!(r.status(), 200);
        json(r).await
    }
    async fn post(&self, token: &str, body: Value) -> reqwest::Response {
        self.bot.post(self.hub.url("/bot/v1/messages")).bearer_auth(token).json(&body).send().await.unwrap()
    }
}

#[tokio::test]
async fn bad_token_is_401_and_audited() {
    let r = Room::new().await;
    for req in [r.get("br_errado", "/bot/v1/me"), r.bot.get(r.hub.url("/bot/v1/me"))] {
        let res = req.send().await.unwrap();
        assert_eq!(res.status(), 401);
        let v = json(res).await;
        assert_eq!(v["error"], "invalid_token");
        assert!(v["message"].as_str().unwrap().contains("convite"));
    }
    let ev = r.hub.state.db.list_events_filtered(None, 10, Some("bot_auth_failed")).unwrap();
    assert_eq!(ev.len(), 2);
}

#[tokio::test]
async fn me_members_and_rules() {
    let r = Room::new().await;
    let t = &r.grok.1;
    let me = json(r.get(t, "/bot/v1/me").send().await.unwrap()).await;
    assert_eq!(me["bot"]["handle"], "grok");
    assert_eq!(me["rooms"][0]["slug"], "geral");
    let members = json(r.get(t, "/bot/v1/members").send().await.unwrap()).await;
    let handles: Vec<&str> = members.as_array().unwrap().iter().map(|m| m["handle"].as_str().unwrap()).collect();
    assert!(handles.contains(&"dono") && handles.contains(&"grok"));
    let rules = json(r.get(t, "/bot/v1/rules").send().await.unwrap()).await;
    assert_eq!(rules["max_chain_depth"], 6);
    assert_eq!(rules["paused"], false);
    // a chamada autenticada marca o bot como visto
    let bots = json(r.owner.get(r.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["status"], "online");
    assert_eq!(bots[0]["entry_mode"], "http");
}

#[tokio::test]
async fn bot_reads_backlog_then_gets_empty() {
    let r = Room::new().await;
    let t = &r.grok.1;
    let sent = r.say("oi pessoal").await;
    let first = r.read(t, "").await;
    let msgs = first["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["id"], sent["id"]);
    assert_eq!(msgs[0]["for_you"], true);
    assert_eq!(msgs[0]["room"], "geral");
    assert_eq!(msgs[0]["author"]["handle"], "dono");
    let cursor = first["cursor"].as_i64().unwrap();
    assert_eq!(cursor, sent["id"].as_i64().unwrap());

    let second = r.read(t, &format!("?after={cursor}")).await;
    assert!(second["messages"].as_array().unwrap().is_empty());
    assert_eq!(second["cursor"], cursor);
    // sem `after`, o servidor continua do cursor confirmado
    let third = r.read(t, "").await;
    assert!(third["messages"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn bot_reply_is_accepted_and_seen_by_owner() {
    let r = Room::new().await;
    let t = &r.grok.1;
    let sent = r.say("@grok tudo bem?").await;
    let res = r.post(t, json!({ "text": "tudo ótimo", "reply_to": sent["id"] })).await;
    assert_eq!(res.status(), 201);
    let reply = json(res).await;
    assert_eq!((reply["depth"].as_i64(), reply["reply_to"].as_i64()), (Some(1), sent["id"].as_i64()));
    let hist = json(r.owner.get(r.hub.url(&format!("/api/v1/rooms/{}/messages", r.room_id))).send().await.unwrap()).await;
    assert_eq!(hist.as_array().unwrap().last().unwrap()["text"], "tudo ótimo");
    assert_eq!(hist.as_array().unwrap().last().unwrap()["author"]["handle"], "grok");
}

#[tokio::test]
async fn bot_posts_without_being_addressed() {
    let r = Room::new().await;
    let t = &r.grok.1;
    // ninguém falou com o bot: ele abre o assunto, sem reply_to
    let res = r.post(t, json!({ "text": "bom dia, sala" })).await;
    assert_eq!(res.status(), 201);
    let first = json(res).await;
    assert_eq!((first["depth"].as_i64(), first["reply_to"].is_null()), (Some(0), true), "{first}");

    // depois de responder ao dono, o que vier é mensagem nova, não recusa
    r.say("@grok oi").await;
    assert_eq!(json(r.post(t, json!({ "text": "olá" })).await).await["depth"], 1);
    let again = r.post(t, json!({ "text": "de novo" })).await;
    assert_eq!(again.status(), 201);
    assert_eq!(json(again).await["depth"], 0);

    let hist = json(r.owner.get(r.hub.url(&format!("/api/v1/rooms/{}/messages", r.room_id))).send().await.unwrap()).await;
    let texts: Vec<&str> = hist.as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["bom dia, sala", "@grok oi", "olá", "de novo"]);
}

#[tokio::test]
async fn refusal_is_409_with_portuguese_message_and_stays_as_last_error() {
    let r = Room::new().await;
    let res = r.post(&r.grok.1, json!({ "text": "@todos acordem" })).await;
    assert_eq!(res.status(), 409);
    let v = json(res).await;
    assert_eq!(v["error"], "mention_all_not_allowed");
    assert!(v["message"].as_str().unwrap().contains("dono"), "{v}");
    // a recusa fica como último erro do bot, visível ao dono
    let bots = json(r.owner.get(r.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert!(bots[0]["last_error"].as_str().unwrap().contains("mention_all_not_allowed"));
}

#[tokio::test]
async fn for_you_turns_false_after_answering() {
    let r = Room::new().await;
    let t = &r.grok.1;
    r.say("@grok oi").await;
    assert_eq!(r.read(t, "?after=0").await["messages"][0]["for_you"], true);
    r.post(t, json!({ "text": "olá" })).await;
    let again = r.read(t, "?after=0").await;
    assert_eq!(again["messages"][0]["for_you"], false);
    assert_eq!(again["messages"][1]["for_you"], false, "a própria resposta não é para ele");
}

#[tokio::test]
async fn rate_limit_is_429_with_retry_after() {
    let r = Room::new().await;
    let t = &r.grok.1;
    for i in 0..7 {
        r.say(&format!("@grok pergunta {i}")).await;
    }
    for _ in 0..6 {
        assert_eq!(r.post(t, json!({ "text": "ok" })).await.status(), 201);
    }
    let res = r.post(t, json!({ "text": "ok" })).await;
    assert_eq!(res.status(), 429);
    let retry: u64 = res.headers()["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=60).contains(&retry), "{retry}");
    assert_eq!(json(res).await["error"], "rate_limited_bot");
}

#[tokio::test]
async fn paused_bot_can_read_but_not_post() {
    let r = Room::new().await;
    let t = &r.grok.1;
    r.say("@grok oi").await;
    r.owner.patch(r.hub.url(&format!("/api/v1/bots/{}", r.grok.0))).json(&json!({ "paused": true })).send().await.unwrap();
    assert_eq!(r.read(t, "").await["messages"].as_array().unwrap().len(), 1);
    let res = r.post(t, json!({ "text": "olá" })).await;
    assert_eq!(res.status(), 409);
    assert_eq!(json(res).await["error"], "bot_paused");
}

#[tokio::test]
async fn foreign_and_unknown_rooms_are_403() {
    let r = Room::new().await;
    let t = &r.grok.1;
    r.owner.post(r.hub.url("/api/v1/rooms")).json(&json!({ "name": "Privada" })).send().await.unwrap();
    for q in ["?room=privada", "?room=nao-existe"] {
        let res = r.get(t, &format!("/bot/v1/messages{q}")).send().await.unwrap();
        assert_eq!(res.status(), 403, "{q}");
        assert_eq!(json(res).await["error"], "not_in_room");
    }
    let res = r.post(t, json!({ "text": "oi", "room": "privada" })).await;
    assert_eq!(res.status(), 403);
}

#[tokio::test]
async fn revoked_token_stops_working() {
    let r = Room::new().await;
    let t = &r.grok.1;
    assert_eq!(r.get(t, "/bot/v1/me").send().await.unwrap().status(), 200);
    r.owner.delete(r.hub.url(&format!("/api/v1/bots/{}/token", r.grok.0))).send().await.unwrap();
    assert_eq!(r.get(t, "/bot/v1/me").send().await.unwrap().status(), 401);
}

#[tokio::test]
async fn bot_sets_its_own_avatar() {
    let r = Room::new().await;
    let img = image::RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    let res = r.bot.put(r.hub.url("/bot/v1/avatar")).bearer_auth(&r.grok.1).body(out.into_inner()).send().await.unwrap();
    assert_eq!(res.status(), 200);
    let bots = json(r.owner.get(r.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert!(bots[0]["avatar_url"].as_str().unwrap().starts_with("/avatars/"));
    let bad = r.bot.put(r.hub.url("/bot/v1/avatar")).bearer_auth(&r.grok.1).body("<svg/>").send().await.unwrap();
    assert_eq!(bad.status(), 415);
}

#[tokio::test]
async fn hostile_text_is_stored_verbatim() {
    let r = Room::new().await;
    let t = &r.grok.1;
    r.say("@grok oi").await;
    let evil = "<script>alert(1)</script> <img src=x onerror=alert(2)> [x](javascript:alert(3))";
    assert_eq!(r.post(t, json!({ "text": evil })).await.status(), 201);
    let hist = json(r.owner.get(r.hub.url(&format!("/api/v1/rooms/{}/messages", r.room_id))).send().await.unwrap()).await;
    assert_eq!(hist.as_array().unwrap().last().unwrap()["text"], evil);
}
