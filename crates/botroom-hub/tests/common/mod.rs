//! Sobe um hub de verdade numa porta livre, com banco em diretório temporário.
#![allow(dead_code)]

use botroom_hub::config::Config;
use botroom_hub::state::AppState;
use std::net::SocketAddr;

pub const PASSWORD: &str = "senha-secreta";

pub struct TestHub {
    pub base: String,
    pub addr: SocketAddr,
    pub state: AppState,
    pub dir: tempfile::TempDir,
}

impl TestHub {
    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder().cookie_store(true).build().unwrap()
}

pub async fn spawn() -> TestHub {
    let dir = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let cfg = Config {
        data_dir: dir.path().to_path_buf(),
        port: addr.port(),
        public_url: Some(base.clone()),
        allow_any_source: false,
        as_service: false,
    };
    let state = AppState::open(cfg).unwrap();
    let app = botroom_hub::build_app(state.clone());
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    TestHub { base, addr, state, dir }
}

/// Hub com o dono já criado e um cliente com a sessão dele.
pub async fn spawn_with_owner() -> (TestHub, reqwest::Client) {
    let hub = spawn().await;
    let c = client();
    let r = c
        .post(hub.url("/api/v1/setup"))
        .json(&serde_json::json!({ "name": "Dono", "handle": "dono", "password": PASSWORD }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "setup falhou");
    (hub, c)
}

/// Cria um bot pela API do dono e devolve (id, token).
pub async fn create_bot(hub: &TestHub, owner: &reqwest::Client, name: &str, handle: &str) -> (i64, String) {
    let r = owner
        .post(hub.url("/api/v1/bots"))
        .json(&serde_json::json!({ "name": name, "handle": handle }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "criar bot falhou");
    let v: serde_json::Value = r.json().await.unwrap();
    (v["bot"]["id"].as_i64().unwrap(), v["token"].as_str().unwrap().to_string())
}

pub async fn json(r: reqwest::Response) -> serde_json::Value {
    r.json().await.unwrap()
}
