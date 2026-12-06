mod common;
use common::*;
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

async fn setup() -> (TestHub, reqwest::Client, i64, i64, String) {
    let (hub, owner) = spawn_with_owner().await;
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    let room_id = rooms[0]["id"].as_i64().unwrap();
    let (bot_id, token) = create_bot(&hub, &owner, "Grok Bot", "grok").await;
    (hub, owner, room_id, bot_id, token)
}

async fn say(hub: &TestHub, owner: &reqwest::Client, room_id: i64, text: &str) -> Value {
    let r = owner.post(hub.url(&format!("/api/v1/rooms/{room_id}/messages"))).json(&json!({ "text": text })).send().await.unwrap();
    assert_eq!(r.status(), 201);
    json(r).await
}

async fn poll(hub: &TestHub, token: &str, query: &str) -> Value {
    let r = reqwest::Client::new().get(hub.url(&format!("/bot/v1/messages{query}"))).bearer_auth(token).send().await.unwrap();
    assert_eq!(r.status(), 200);
    json(r).await
}

/// Cabeçalho Cookie de uma sessão nova do dono.
async fn owner_cookie(hub: &TestHub) -> String {
    let r = reqwest::Client::new().post(hub.url("/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap();
    r.headers()["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_string()
}

async fn ws_connect(hub: &TestHub, cookie: Option<&str>) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>, tokio_tungstenite::tungstenite::Error> {
    let mut req = format!("ws://{}/ws", hub.addr).into_client_request().unwrap();
    if let Some(c) = cookie {
        req.headers_mut().insert("cookie", c.parse().unwrap());
    }
    tokio_tungstenite::connect_async(req).await.map(|(s, _)| s)
}

#[tokio::test]
async fn wait_returns_when_message_arrives() {
    let (hub, owner, room_id, _bot, token) = setup().await;
    let started = Instant::now();
    let waiting = poll(&hub, &token, "?wait=10");
    let speak = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        say(&hub, &owner, room_id, "chegou").await
    };
    let (got, _) = tokio::join!(waiting, speak);
    assert!(started.elapsed() < Duration::from_secs(2), "demorou {:?}", started.elapsed());
    assert_eq!(got["messages"][0]["text"], "chegou");
}

#[tokio::test]
async fn wait_times_out_empty() {
    let (hub, _owner, _room, _bot, token) = setup().await;
    let started = Instant::now();
    let got = poll(&hub, &token, "?wait=1").await;
    let took = started.elapsed();
    assert!(got["messages"].as_array().unwrap().is_empty());
    assert!(took >= Duration::from_millis(900) && took < Duration::from_secs(3), "{took:?}");
}

#[tokio::test]
async fn wait_is_capped_and_bad_values_are_tolerated() {
    let (hub, _owner, _room, _bot, token) = setup().await;
    let r = reqwest::Client::new().get(hub.url("/bot/v1/messages?wait=abc")).bearer_auth(&token).send().await.unwrap();
    assert_eq!(r.status(), 400);
    // wait enorme é reduzido para o teto; aqui só conferimos que a chamada é aceita e termina quando chega mensagem
    let started = Instant::now();
    let (got, _) = tokio::join!(poll(&hub, &token, "?wait=99999"), async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        say(&hub, &_owner, _room, "oi").await
    });
    assert_eq!(got["messages"].as_array().unwrap().len(), 1);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn no_message_lost_between_polls() {
    let (hub, owner, room_id, _bot, token) = setup().await;
    let reader = async {
        let mut seen: Vec<i64> = vec![];
        let mut cursor = 0;
        let deadline = Instant::now() + Duration::from_secs(20);
        while seen.len() < 50 && Instant::now() < deadline {
            let got = poll(&hub, &token, &format!("?after={cursor}&wait=1")).await;
            for m in got["messages"].as_array().unwrap() {
                seen.push(m["id"].as_i64().unwrap());
            }
            cursor = got["cursor"].as_i64().unwrap();
        }
        seen
    };
    let writer = async {
        let mut ids = vec![];
        for i in 0..50 {
            ids.push(say(&hub, &owner, room_id, &format!("m{i}")).await["id"].as_i64().unwrap());
        }
        ids
    };
    let (seen, sent) = tokio::join!(reader, writer);
    assert_eq!(seen, sent, "o bot precisa receber as 50, em ordem e sem repetição");
}

#[tokio::test]
async fn dropped_poll_releases_presence() {
    let (hub, _owner, _room, bot_id, token) = setup().await;
    let url = hub.url("/bot/v1/messages?wait=30");
    let t = token.clone();
    let task = tokio::spawn(async move { reqwest::Client::new().get(url).bearer_auth(t).send().await });
    let mut entered = false;
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        if hub.state.hub.is_polling(bot_id) {
            entered = true;
            break;
        }
    }
    assert!(entered, "a espera longa não marcou presença");
    task.abort();
    let mut left = false;
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        if !hub.state.hub.is_polling(bot_id) {
            left = true;
            break;
        }
    }
    assert!(left, "a presença não foi liberada depois de o cliente desconectar");
}

#[tokio::test]
async fn polling_bot_is_online_in_members() {
    let (hub, owner, room_id, bot_id, token) = setup().await;
    let before = json(owner.get(hub.url(&format!("/api/v1/rooms/{room_id}/members"))).send().await.unwrap()).await;
    let status = |v: &Value| v.as_array().unwrap().iter().find(|m| m["id"] == bot_id).unwrap()["status"].clone();
    assert_eq!(status(&before), "never_connected");
    let (_, during) = tokio::join!(poll(&hub, &token, "?wait=1"), async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        json(owner.get(hub.url(&format!("/api/v1/rooms/{room_id}/members"))).send().await.unwrap()).await
    });
    assert_eq!(status(&during), "online");
}

#[tokio::test]
async fn ws_requires_session_and_streams_messages() {
    let (hub, owner, room_id, _bot, token) = setup().await;
    assert!(ws_connect(&hub, None).await.is_err(), "sem sessão o WebSocket é recusado");
    assert!(ws_connect(&hub, Some("botroom_session=inventado")).await.is_err());

    let cookie = owner_cookie(&hub).await;
    let mut ws = ws_connect(&hub, Some(&cookie)).await.unwrap();
    say(&hub, &owner, room_id, "@grok ao vivo").await;
    reqwest::Client::new().post(hub.url("/bot/v1/messages")).bearer_auth(&token).json(&json!({ "text": "resposta" })).send().await.unwrap();

    let mut texts = vec![];
    let mut saw_status = false;
    while texts.len() < 2 {
        let frame = tokio::time::timeout(Duration::from_secs(3), ws.next()).await.expect("evento não chegou").unwrap().unwrap();
        let v: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        match v["type"].as_str().unwrap() {
            "message" => {
                assert_eq!(v["room_id"], room_id);
                texts.push(v["message"]["text"].as_str().unwrap().to_string());
            }
            "member_status" => saw_status = true,
            _ => {}
        }
    }
    assert_eq!(texts, ["@grok ao vivo", "resposta"]);
    assert!(saw_status, "a primeira chamada do bot avisa que ele ficou online");
}

#[tokio::test]
async fn chain_stop_publishes_notice() {
    let (hub, owner, room_id, _grok, grok) = setup().await;
    let (_muse_id, muse) = create_bot(&hub, &owner, "Muse", "muse").await;
    // limite curto para a cadeia parar logo
    let mut settings = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await[0]["settings"].clone();
    settings["max_chain_depth"] = json!(2);
    owner.patch(hub.url(&format!("/api/v1/rooms/{room_id}"))).json(&json!({ "settings": settings })).send().await.unwrap();

    let cookie = owner_cookie(&hub).await;
    let mut ws = ws_connect(&hub, Some(&cookie)).await.unwrap();
    say(&hub, &owner, room_id, "@grok comecem").await;
    let c = reqwest::Client::new();
    let post = |token: String, text: &'static str| c.post(hub.url("/bot/v1/messages")).bearer_auth(token).json(&json!({ "text": text })).send();
    assert_eq!(post(grok.clone(), "@muse vai").await.unwrap().status(), 201);
    assert_eq!(post(muse.clone(), "@grok volta").await.unwrap().status(), 201);
    let stopped = post(grok.clone(), "@muse de novo").await.unwrap();
    assert_eq!(stopped.status(), 409);
    assert_eq!(json(stopped).await["error"], "chain_too_deep");

    loop {
        let frame = tokio::time::timeout(Duration::from_secs(3), ws.next()).await.expect("aviso não chegou").unwrap().unwrap();
        let v: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        if v["type"] == "notice" {
            assert_eq!(v["code"], "chain_too_deep");
            assert!(v["text"].as_str().unwrap().contains("Cadeia interrompida"));
            break;
        }
    }
}
