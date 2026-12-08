//! Testes que saíram da revisão final do Plano 3.
mod common;
use botroom_hub::config::Config;
use botroom_hub::service::run_hub;
use botroom_hub::state::AppState;
use serde_json::json;
use std::time::Duration;

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn config(dir: &std::path::Path, port: u16, public_url: Option<&str>) -> Config {
    Config {
        data_dir: dir.to_path_buf(),
        port,
        public_url: public_url.map(str::to_string),
        allow_any_source: false,
        allow_ranges: Vec::new(),
        as_service: false,
    }
}

#[tokio::test]
async fn shutdown_does_not_wait_for_long_polls() {
    let dir = tempfile::tempdir().unwrap();
    let port = free_port();
    let base = format!("http://127.0.0.1:{port}");
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let hub = tokio::spawn(run_hub(config(dir.path(), port, Some(&base)), async {
        let _ = stop_rx.await;
    }));

    let owner = common::client();
    let mut ready = false;
    for _ in 0..50 {
        if owner.get(format!("{base}/healthz")).send().await.is_ok() {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(ready, "o hub não subiu");
    let r = owner
        .post(format!("{base}/api/v1/setup"))
        .json(&json!({ "name": "Dono", "handle": "dono", "password": common::PASSWORD }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let bot: serde_json::Value = owner
        .post(format!("{base}/api/v1/bots"))
        .json(&json!({ "name": "Grok", "handle": "grok" }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let token = bot["token"].as_str().unwrap().to_string();

    // um bot pendurado numa espera longa de 30 s, como o convite ensina
    let poll_url = format!("{base}/bot/v1/messages?wait=30");
    let poll = tokio::spawn(async move { reqwest::Client::new().get(poll_url).bearer_auth(token).send().await });
    tokio::time::sleep(Duration::from_millis(500)).await;

    stop_tx.send(()).unwrap();
    let stopped = tokio::time::timeout(Duration::from_secs(8), hub).await;
    assert!(stopped.is_ok(), "o hub ficou esperando a espera longa do bot para parar");
    poll.abort();
}

#[test]
fn public_url_follows_the_tailnet_name() {
    let dir = tempfile::tempdir().unwrap();
    let st = AppState::open(config(dir.path(), 8780, None)).unwrap();
    st.set_tailnet_name(Some("pc.tail1.ts.net".into()));
    assert_eq!(st.public_url(), "http://pc.tail1.ts.net:8780");
    // o Tailscale saiu do ar: cai no nome da máquina, sem travar no nome antigo
    st.set_tailnet_name(None);
    let fallback = st.public_url();
    assert!(fallback.starts_with("http://") && fallback.ends_with(":8780") && !fallback.contains("tail1"), "{fallback}");
    // voltou: o convite passa a sair com o nome completo, sem reiniciar o serviço
    st.set_tailnet_name(Some("pc.tail1.ts.net".into()));
    assert_eq!(st.public_url(), "http://pc.tail1.ts.net:8780");
}

#[test]
fn explicit_public_url_always_wins() {
    let dir = tempfile::tempdir().unwrap();
    let st = AppState::open(config(dir.path(), 8780, Some("http://fixo:9000"))).unwrap();
    st.set_tailnet_name(Some("pc.tail1.ts.net".into()));
    assert_eq!(st.public_url(), "http://fixo:9000");
}
