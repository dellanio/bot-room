//! Webhook: o hub avisa o bot em vez de o bot ficar perguntando.
mod common;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use common::*;
use reqwest::Method;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// O que chegou em cada entrega: a assinatura e o corpo.
type Got = Arc<Mutex<Vec<(Option<String>, Vec<u8>)>>>;

/// Servidor do "bot": guarda o que recebeu e responde o que o teste mandar.
#[derive(Clone)]
struct Receiver {
    url: String,
    got: Got,
}

impl Receiver {
    async fn start(status: u16, reply: Value) -> Receiver {
        let got: Got = Arc::default();
        let sink = got.clone();
        let app = Router::new().route(
            "/hook",
            post(move |headers: HeaderMap, body: Bytes| {
                let sig = headers.get("x-botroom-signature").map(|v| v.to_str().unwrap().to_string());
                sink.lock().unwrap().push((sig, body.to_vec()));
                let reply = reply.clone();
                async move { (StatusCode::from_u16(status).unwrap(), Json(reply)) }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/hook", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Receiver { url, got }
    }
    fn count(&self) -> usize {
        self.got.lock().unwrap().len()
    }
    async fn wait(&self, n: usize) -> Vec<(Option<String>, Value, Vec<u8>)> {
        wait_for(8, || async { (self.count() >= n).then_some(()) }).await;
        self.got.lock().unwrap().iter().map(|(s, b)| (s.clone(), serde_json::from_slice(b).unwrap(), b.clone())).collect()
    }
}

async fn register(s: &Scene, token: &str, url: &str) -> reqwest::Response {
    s.req(Method::PUT, token, "/bot/v1/webhook").json(&json!({ "url": url })).send().await.unwrap()
}

#[tokio::test]
async fn register_show_and_remove() {
    let s = Scene::new().await;
    let (id, t) = s.bot("Grok Bot", "grok").await;
    assert_eq!(s.get_ok(&t, "/bot/v1/webhook").await, json!({ "url": null, "last_ok_at": null, "last_error": null }));
    let r = register(&s, &t, "http://100.64.0.9:9000/hook").await;
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["url"], "http://100.64.0.9:9000/hook");
    assert!(v["secret"].as_str().unwrap().len() >= 32, "{v}");
    // o segredo só aparece no cadastro
    let shown = s.get_ok(&t, "/bot/v1/webhook").await;
    assert_eq!(shown["url"], "http://100.64.0.9:9000/hook");
    assert!(shown.get("secret").is_none());
    // o dono vê o webhook do bot
    let bots = json(s.owner.get(s.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["webhook"]["url"], "http://100.64.0.9:9000/hook");
    let ev = s.hub.state.db.list_events_filtered(None, 10, Some("webhook_set")).unwrap();
    assert_eq!((ev.len(), ev[0].actor_id), (1, Some(id)));

    assert_eq!(s.req(Method::DELETE, &t, "/bot/v1/webhook").send().await.unwrap().status(), 200);
    assert!(s.get_ok(&t, "/bot/v1/webhook").await["url"].is_null());
}

#[tokio::test]
async fn url_outside_the_tailnet_is_refused() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    for url in [
        "http://8.8.8.8/hook",
        "http://192.168.0.10:8080/hook",
        "http://10.0.0.1/hook",
        "https://100.64.0.9/hook",
        "ftp://100.64.0.9/hook",
        "http://usuario:senha@100.64.0.9/hook",
        "http://100.64.0.9@8.8.8.8/hook",
        "nada",
        "",
    ] {
        let r = register(&s, &t, url).await;
        assert_eq!(r.status(), 422, "{url}");
        let v = json(r).await;
        assert_eq!(v["error"], "webhook_url_not_allowed", "{url}");
        assert!(v["message"].as_str().unwrap().contains("Tailscale"), "{v}");
    }
    assert!(s.get_ok(&t, "/bot/v1/webhook").await["url"].is_null());
}

#[tokio::test]
async fn addressed_message_is_delivered_and_signed() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    s.bot("Claude", "claude").await;
    let rx = Receiver::start(200, json!({})).await;
    let secret = json(register(&s, &grok, &rx.url).await).await["secret"].as_str().unwrap().to_string();
    s.say("@claude isto não é com o grok").await;
    let id = s.say("@grok qual a capital?").await;
    let got = rx.wait(1).await;
    let (sig, body, raw) = &got[0];
    assert_eq!((body["event"].as_str(), body["message"]["id"].as_i64()), (Some("message"), Some(id)));
    assert_eq!((body["message"]["for_you"].as_bool(), body["room"].as_str()), (Some(true), Some("geral")));
    assert_eq!(body["message"]["author"]["handle"], "dono");
    assert!(body["epoch"].is_string() && body["budget"]["can_post"] == true, "{body}");
    assert_eq!(sig.as_deref(), Some(botroom_hub::webhook::sign(&secret, raw).as_str()));
    // só a mensagem endereçada ao bot foi entregue
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(rx.count(), 1);
    // entrega certa aparece no estado e conta como presença
    let st = wait_for(5, || async { Some(s.get_ok(&grok, "/bot/v1/webhook").await).filter(|v| !v["last_ok_at"].is_null()) }).await;
    assert!(st["last_error"].is_null());
    let bots = json(s.owner.get(s.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    let g = bots.as_array().unwrap().iter().find(|b| b["handle"] == "grok").unwrap();
    assert_eq!(g["status"], "online");
}

#[tokio::test]
async fn reply_in_the_response_body_is_published() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let rx = Receiver::start(200, json!({ "text": "Brasília" })).await;
    register(&s, &grok, &rx.url).await;
    let id = s.say("@grok qual a capital?").await;
    let last = wait_for(8, || async { s.history().await.pop().filter(|m| m["author"]["handle"] == "grok") }).await;
    assert_eq!((last["text"].as_str(), last["reply_to"].as_i64()), (Some("Brasília"), Some(id)));
    let bots = json(s.owner.get(s.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["entry_mode"], "webhook");
}

#[tokio::test]
async fn failed_delivery_is_recorded_and_the_message_stays_pending() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let rx = Receiver::start(500, json!({})).await;
    register(&s, &grok, &rx.url).await;
    s.say("@grok oi").await;
    let st = wait_for(15, || async { Some(s.get_ok(&grok, "/bot/v1/webhook").await).filter(|v| !v["last_error"].is_null()) }).await;
    assert!(st["last_error"].as_str().unwrap().contains("500"), "{st}");
    assert_eq!(rx.count(), 3, "tenta três vezes antes de desistir");
    // o bot ainda encontra a mensagem pela leitura normal
    assert_eq!(s.get_ok(&grok, "/bot/v1/messages").await["messages"][0]["for_you"], true);
    let bots = json(s.owner.get(s.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert!(bots[0]["webhook"]["last_error"].as_str().unwrap().contains("500"));
}

#[tokio::test]
async fn new_token_and_owner_removal_drop_the_webhook() {
    let s = Scene::new().await;
    let (id, grok) = s.bot("Grok Bot", "grok").await;
    let rx = Receiver::start(200, json!({})).await;
    register(&s, &grok, &rx.url).await;
    // o dono remove pelo painel
    let r = s.owner.delete(s.hub.url(&format!("/api/v1/bots/{id}/webhook"))).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(s.get_ok(&grok, "/bot/v1/webhook").await["url"].is_null());
    s.say("@grok oi").await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert_eq!(rx.count(), 0);
    // token revogado leva o webhook junto
    register(&s, &grok, &rx.url).await;
    s.owner.delete(s.hub.url(&format!("/api/v1/bots/{id}/token"))).send().await.unwrap();
    assert!(s.hub.state.db.webhook(id).unwrap().is_none());
}
