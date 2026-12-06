//! Ponta a ponta: três bots falsos seguem o laço do convite só com HTTP e a
//! sala precisa parar a conversa sozinha.

mod common;
use common::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// O que um bot de verdade faria ao receber o convite: ler com espera longa e,
/// para cada mensagem endereçada a ele, responder uma vez mencionando o próximo.
async fn bot_loop(base: String, token: String, next: &'static str, stop: Arc<AtomicBool>, unauthorized: Arc<AtomicUsize>) {
    let http = reqwest::Client::new();
    let mut cursor = 0i64;
    while !stop.load(Ordering::Relaxed) {
        let res = http
            .get(format!("{base}/bot/v1/messages?wait=5&after={cursor}"))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        if res.status() == 401 {
            unauthorized.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let body: Value = res.json().await.unwrap();
        cursor = body["cursor"].as_i64().unwrap();
        for m in body["messages"].as_array().unwrap() {
            if m["for_you"] != true {
                continue;
            }
            let res = http
                .post(format!("{base}/bot/v1/messages"))
                .bearer_auth(&token)
                .json(&json!({ "text": format!("@{next} sua vez"), "reply_to": m["id"] }))
                .send()
                .await
                .unwrap();
            if res.status() == 401 {
                unauthorized.fetch_add(1, Ordering::Relaxed);
                return;
            }
        }
    }
}

async fn bot_messages(hub: &TestHub, owner: &reqwest::Client, room_id: i64) -> Vec<Value> {
    let all = json(owner.get(hub.url(&format!("/api/v1/rooms/{room_id}/messages?limit=100"))).send().await.unwrap()).await;
    all.as_array().unwrap().iter().filter(|m| m["author"]["kind"] == "bot").cloned().collect()
}

fn chain_stops(hub: &TestHub) -> usize {
    hub.state.db.list_events_filtered(None, 100, Some("chain_stopped")).unwrap().len()
}

/// Espera a condição ficar verdadeira, até 20 s.
async fn until(what: &str, mut cond: impl FnMut() -> bool) {
    for _ in 0..200 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("não aconteceu em 20 s: {what}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_bots_converse_and_stop() {
    let (hub, owner) = spawn_with_owner().await;
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    let room_id = rooms[0]["id"].as_i64().unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let unauthorized = Arc::new(AtomicUsize::new(0));
    let mut tasks = Vec::new();
    for (name, handle, next) in [("Bot Um", "bot1", "bot2"), ("Bot Dois", "bot2", "bot3"), ("Bot Três", "bot3", "bot1")] {
        let (_, token) = create_bot(&hub, &owner, name, handle).await;
        tasks.push(tokio::spawn(bot_loop(hub.base.clone(), token, next, stop.clone(), unauthorized.clone())));
    }

    let say = |text: &'static str| {
        let req = owner.post(hub.url(&format!("/api/v1/rooms/{room_id}/messages"))).json(&json!({ "text": text }));
        async move { assert_eq!(req.send().await.unwrap().status(), 201) }
    };

    // primeira rodada: a conversa anda em círculo e para sozinha no limite
    say("@bot1 comecem").await;
    until("a cadeia ser interrompida", || chain_stops(&hub) == 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await; // ninguém fala depois da parada
    let msgs = bot_messages(&hub, &owner, room_id).await;
    let depths: Vec<i64> = msgs.iter().map(|m| m["depth"].as_i64().unwrap()).collect();
    assert_eq!(depths, vec![1, 2, 3, 4, 5, 6], "seis respostas de bot, uma por nível");
    let authors: Vec<&str> = msgs.iter().map(|m| m["author"]["handle"].as_str().unwrap()).collect();
    assert_eq!(authors, vec!["bot1", "bot2", "bot3", "bot1", "bot2", "bot3"]);
    assert_eq!(chain_stops(&hub), 1);

    // o dono fala de novo: a cadeia recomeça do nível 1
    say("@bot1 mais uma rodada").await;
    until("a segunda cadeia ser interrompida", || chain_stops(&hub) == 2).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let msgs = bot_messages(&hub, &owner, room_id).await;
    let depths: Vec<i64> = msgs.iter().map(|m| m["depth"].as_i64().unwrap()).collect();
    assert_eq!(depths, vec![1, 2, 3, 4, 5, 6, 1, 2, 3, 4, 5, 6]);

    stop.store(true, Ordering::Relaxed);
    assert_eq!(unauthorized.load(Ordering::Relaxed), 0, "nenhum bot recebeu 401");
    for t in tasks {
        t.abort();
    }
}
