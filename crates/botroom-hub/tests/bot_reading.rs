//! Leitura dos bots: época do servidor, guarda do cursor, orçamento,
//! leitura para trás e cadeia da conversa.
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
    async fn say(&self, text: &str) -> i64 {
        let r = self
            .owner
            .post(self.hub.url(&format!("/api/v1/rooms/{}/messages", self.room_id)))
            .json(&json!({ "text": text }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        json(r).await["id"].as_i64().unwrap()
    }
    async fn get(&self, path: &str) -> reqwest::Response {
        self.bot.get(self.hub.url(path)).bearer_auth(&self.grok.1).send().await.unwrap()
    }
    async fn read(&self, query: &str) -> Value {
        let r = self.get(&format!("/bot/v1/messages{query}")).await;
        assert_eq!(r.status(), 200, "{query}");
        json(r).await
    }
    async fn reply(&self, text: &str, reply_to: i64) -> i64 {
        let r = self
            .bot
            .post(self.hub.url("/bot/v1/messages"))
            .bearer_auth(&self.grok.1)
            .json(&json!({ "text": text, "reply_to": reply_to }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        json(r).await["id"].as_i64().unwrap()
    }
}

fn ids(v: &Value) -> Vec<i64> {
    v["messages"].as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect()
}

// ---- época e cursor ----

#[tokio::test]
async fn epoch_comes_in_me_and_in_every_read() {
    let r = Room::new().await;
    let me = json(r.get("/bot/v1/me").await).await;
    let epoch = me["epoch"].as_str().unwrap().to_string();
    assert!(epoch.len() >= 8, "{epoch}");
    assert_eq!(r.read("").await["epoch"], epoch.as_str());
    assert_eq!(r.read(&format!("?after=0&epoch={epoch}")).await["epoch"], epoch.as_str());
}

#[tokio::test]
async fn wrong_epoch_is_409_cursor_stale_and_keeps_the_cursor() {
    let r = Room::new().await;
    let id = r.say("oi").await;
    let epoch = r.read("?before=1").await["epoch"].as_str().unwrap().to_string();
    let res = r.get("/bot/v1/messages?after=40&epoch=de-outro-banco").await;
    assert_eq!(res.status(), 409);
    let v = json(res).await;
    assert_eq!(v["error"], "cursor_stale");
    assert_eq!(v["epoch"], epoch.as_str());
    assert!(v["message"].as_str().unwrap().contains("after=0"), "{v}");
    // nada foi gravado: a leitura seguinte ainda entrega a mensagem
    assert_eq!(ids(&r.read("").await), vec![id]);
}

#[tokio::test]
async fn after_beyond_the_last_message_is_refused_and_not_stored() {
    let r = Room::new().await;
    let id = r.say("oi").await;
    let res = r.get("/bot/v1/messages?after=999").await;
    assert_eq!(res.status(), 409);
    assert_eq!(json(res).await["error"], "cursor_stale");
    assert_eq!(ids(&r.read("").await), vec![id]);
    // o último id existente continua valendo como cursor
    assert!(ids(&r.read(&format!("?after={id}")).await).is_empty());
}

#[tokio::test]
async fn stored_cursor_ahead_of_the_room_starts_over() {
    let r = Room::new().await;
    // cursor impossível gravado por uma versão anterior do servidor
    r.hub.state.db.set_read_cursor(r.room_id, r.grok.0, 500).unwrap();
    let id = r.say("oi").await;
    assert_eq!(ids(&r.read("").await), vec![id]);
    assert_eq!(r.hub.state.db.read_cursor(r.room_id, r.grok.0).unwrap(), 0);
    assert!(ids(&r.read(&format!("?after={id}")).await).is_empty());
}

// ---- orçamento ----

#[tokio::test]
async fn budget_lets_the_bot_post_before_anyone_addresses_it() {
    let r = Room::new().await;
    let b = r.read("").await["budget"].clone();
    assert_eq!((b["can_post"].as_bool(), b["blocked_by"].is_null()), (Some(true), true), "{b}");
    assert_eq!(b["chain"], json!({ "reply_depth": null, "limit": 6 }));
    assert_eq!(b["you"], json!({ "left": 6, "limit": 6, "resets_in_s": 0 }));
    assert_eq!(b["room"], json!({ "left": 30, "limit": 30, "resets_in_s": 0 }));
}

#[tokio::test]
async fn budget_counts_down_after_each_reply() {
    let r = Room::new().await;
    let q = r.say("@grok oi").await;
    let b = r.read("").await["budget"].clone();
    assert_eq!((b["can_post"].as_bool(), b["blocked_by"].is_null()), (Some(true), true));
    assert_eq!(b["chain"]["reply_depth"], 1);

    r.reply("olá", q).await;
    let b = r.read("").await["budget"].clone();
    assert_eq!((b["can_post"].as_bool(), b["chain"]["reply_depth"].is_null()), (Some(true), true), "{b}");
    assert_eq!((b["you"]["left"].as_i64(), b["room"]["left"].as_i64()), (Some(5), Some(29)));
    let wait = b["you"]["resets_in_s"].as_i64().unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
}

#[tokio::test]
async fn budget_reports_rate_limit_and_pause() {
    let r = Room::new().await;
    let mut last = 0;
    for i in 0..7 {
        last = r.say(&format!("@grok pergunta {i}")).await;
    }
    for i in 0..6 {
        r.reply("ok", last - i).await;
    }
    let b = r.read("").await["budget"].clone();
    assert_eq!((b["can_post"].as_bool(), b["blocked_by"].as_str()), (Some(false), Some("rate_limited_bot")));
    assert_eq!(b["you"]["left"], 0);

    r.owner.patch(r.hub.url(&format!("/api/v1/bots/{}", r.grok.0))).json(&json!({ "paused": true })).send().await.unwrap();
    assert_eq!(r.read("").await["budget"]["blocked_by"], "bot_paused");
}

// ---- leitura para trás ----

#[tokio::test]
async fn before_pages_backwards_without_moving_the_cursor() {
    let r = Room::new().await;
    let a = r.say("um").await;
    let b = r.say("dois").await;
    let c = r.say("três").await;
    let page = r.read(&format!("?before={c}&limit=1")).await;
    assert_eq!(ids(&page), vec![b]);
    assert_eq!(page["oldest"], b);
    assert!(page.get("cursor").is_none(), "{page}");
    assert!(page["budget"].is_object() && page["epoch"].is_string());
    assert_eq!(ids(&r.read(&format!("?before={b}")).await), vec![a]);
    let empty = r.read(&format!("?before={a}")).await;
    assert!(ids(&empty).is_empty() && empty["oldest"].is_null());
    // o cursor de leitura não andou
    assert_eq!(ids(&r.read("").await), vec![a, b, c]);
}

#[tokio::test]
async fn before_and_after_together_are_422() {
    let r = Room::new().await;
    let res = r.get("/bot/v1/messages?before=3&after=0").await;
    assert_eq!(res.status(), 422);
    assert_eq!(json(res).await["error"], "invalid");
}

// ---- cadeia da conversa ----

#[tokio::test]
async fn thread_returns_the_chain_from_the_human_message() {
    let r = Room::new().await;
    r.say("assunto anterior").await;
    let q = r.say("@grok qual a capital do Brasil?").await;
    let a = r.reply("Brasília", q).await;
    let v = json(r.get(&format!("/bot/v1/messages/{a}/thread")).await).await;
    assert_eq!(ids(&v), vec![q, a]);
    assert_eq!((v["root"].as_i64(), v["room"].as_str()), (Some(q), Some("geral")));
    assert_eq!(v["messages"][0]["author"]["handle"], "dono");
    assert_eq!(v["messages"][1]["depth"], 1);
    // a mensagem inicial sozinha é uma cadeia de um
    assert_eq!(ids(&json(r.get(&format!("/bot/v1/messages/{q}/thread")).await).await), vec![q]);
}

#[tokio::test]
async fn thread_of_unknown_or_foreign_message_is_404() {
    let r = Room::new().await;
    assert_eq!(r.get("/bot/v1/messages/999/thread").await.status(), 404);
    let other = json(r.owner.post(r.hub.url("/api/v1/rooms")).json(&json!({ "name": "Privada" })).send().await.unwrap()).await;
    let res = r
        .owner
        .post(r.hub.url(&format!("/api/v1/rooms/{}/messages", other["id"])))
        .json(&json!({ "text": "segredo" }))
        .send()
        .await
        .unwrap();
    let secret = json(res).await["id"].as_i64().unwrap();
    assert_eq!(r.get(&format!("/bot/v1/messages/{secret}/thread")).await.status(), 404);
}
