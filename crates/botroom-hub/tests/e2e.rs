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

/// Hub escutando em todas as interfaces, como o de verdade, sem endereço fixo.
async fn spawn_on_all_interfaces() -> (TestHub, reqwest::Client) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lang"), "pt-BR").unwrap();
    let listener = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let addr: std::net::SocketAddr = ([127, 0, 0, 1], port).into();
    let base = format!("http://{addr}");
    let cfg = botroom_hub::config::Config {
        data_dir: dir.path().to_path_buf(),
        port,
        public_url: None,
        allow_any_source: false,
        allow_ranges: Vec::new(),
        as_service: false,
    };
    let state = botroom_hub::state::AppState::open(cfg).unwrap();
    let app = botroom_hub::build_app(state.clone());
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap();
    });
    let hub = TestHub { base, addr, state, dir };
    let owner = client();
    let r = owner.post(hub.url("/api/v1/setup")).json(&json!({ "name": "Dono", "handle": "dono", "password": PASSWORD })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    (hub, owner)
}

/// Um bot fora do Tailscale, na rede local desta máquina: só entra enquanto a
/// faixa dele estiver na lista do dono, e a lista só muda na máquina do hub.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bot_from_another_private_network_follows_the_allowed_ranges() {
    let Some(lan) = botroom_hub::nets::local_nets().into_iter().next() else {
        eprintln!("PULADO: esta máquina não tem rede privada além do Tailscale; sem ela não há como chegar ao hub por outra faixa.");
        return;
    };
    let (hub, owner) = spawn_on_all_interfaces().await;
    let (_, token) = create_bot(&hub, &owner, "Bot da LAN", "lanbot").await;
    let via_lan = format!("http://{}:{}", lan.ip, hub.addr.port());
    let bot = reqwest::Client::new();
    let read = || bot.get(format!("{via_lan}/bot/v1/messages?after=0")).bearer_auth(&token).send();
    let save = |ranges: Value| owner.put(hub.url("/api/v1/network")).json(&json!({ "ranges": ranges })).send();

    // instalação que ninguém mexeu: a rede local fica de fora, como sempre
    let r = read().await.unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"], "forbidden_source");

    // o dono libera uma faixa que não é a deste bot: ele continua de fora
    let other = if lan.ip.starts_with("10.213.") { "10.214.0.0/24" } else { "10.213.0.0/24" };
    assert_eq!(save(json!([{ "cidr": other, "label": "outra rede" }])).await.unwrap().status(), 200);
    assert_eq!(read().await.unwrap().status(), 403, "faixa permitida não é a do bot");

    // com a faixa dele na lista, o bot lê e fala
    assert_eq!(save(json!([{ "cidr": other, "label": "outra rede" }, { "cidr": lan.cidr, "label": "rede local" }])).await.unwrap().status(), 200);
    assert_eq!(read().await.unwrap().status(), 200);
    let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
    let room_id = rooms[0]["id"].as_i64().unwrap();
    let said = bot.post(format!("{via_lan}/bot/v1/messages")).bearer_auth(&token).json(&json!({ "text": "cheguei pela rede local" })).send().await.unwrap();
    assert_eq!(said.status(), 201);
    assert_eq!(bot_messages(&hub, &owner, room_id).await.len(), 1);

    // o dono, entrando pelo endereço da rede, usa o painel mas não muda a lista
    let remote_owner = client();
    let login = remote_owner.post(format!("{via_lan}/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap();
    assert_eq!(login.status(), 200);
    let r = remote_owner.put(format!("{via_lan}/api/v1/network")).json(&json!({ "ranges": [] })).send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"], "network_local_only");
    let seen = json(remote_owner.get(format!("{via_lan}/api/v1/network")).send().await.unwrap()).await;
    assert_eq!(seen["can_edit"], false);
    assert_eq!(seen["ranges"].as_array().unwrap().len(), 2);

    // tirada a faixa, o bot volta a ser recusado na hora
    assert_eq!(save(json!([])).await.unwrap().status(), 200);
    assert_eq!(read().await.unwrap().status(), 403);
}
