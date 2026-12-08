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

/// Hub em português, o idioma em que os testes antigos conferem os textos.
pub async fn spawn() -> TestHub {
    spawn_lang(Some("pt-BR")).await
}

/// Hub com o idioma já gravado na pasta de dados, ou sem nenhum (instalação nova).
pub async fn spawn_lang(lang: Option<&str>) -> TestHub {
    let dir = tempfile::tempdir().unwrap();
    if let Some(code) = lang {
        std::fs::write(dir.path().join("lang"), code).unwrap();
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base = format!("http://{addr}");
    let cfg = Config {
        data_dir: dir.path().to_path_buf(),
        port: addr.port(),
        public_url: Some(base.clone()),
        allow_any_source: false,
        allow_ranges: Vec::new(),
        as_service: false,
    };
    let state = AppState::open(cfg).unwrap();
    let app = botroom_hub::build_app(state.clone());
    botroom_hub::webhook::start(state.clone());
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

/// Hub com dono, a sala Geral e bots criados sob demanda.
pub struct Scene {
    pub hub: TestHub,
    pub owner: reqwest::Client,
    pub http: reqwest::Client,
    pub room_id: i64,
}

impl Scene {
    pub async fn new() -> Scene {
        let (hub, owner) = spawn_with_owner().await;
        let rooms = json(owner.get(hub.url("/api/v1/rooms")).send().await.unwrap()).await;
        let room_id = rooms[0]["id"].as_i64().unwrap();
        Scene { hub, owner, http: reqwest::Client::new(), room_id }
    }
    /// Cria um bot na sala Geral e devolve (id, token).
    pub async fn bot(&self, name: &str, handle: &str) -> (i64, String) {
        create_bot(&self.hub, &self.owner, name, handle).await
    }
    /// O dono fala na sala Geral; devolve o id da mensagem.
    pub async fn say(&self, text: &str) -> i64 {
        self.say_in(self.room_id, text).await
    }
    pub async fn say_in(&self, room_id: i64, text: &str) -> i64 {
        let r = self
            .owner
            .post(self.hub.url(&format!("/api/v1/rooms/{room_id}/messages")))
            .json(&serde_json::json!({ "text": text }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        json(r).await["id"].as_i64().unwrap()
    }
    pub async fn history(&self) -> Vec<serde_json::Value> {
        let r = self.owner.get(self.hub.url(&format!("/api/v1/rooms/{}/messages", self.room_id))).send().await.unwrap();
        json(r).await.as_array().unwrap().clone()
    }
    pub fn req(&self, method: reqwest::Method, token: &str, path: &str) -> reqwest::RequestBuilder {
        self.http.request(method, self.hub.url(path)).bearer_auth(token)
    }
    pub async fn get(&self, token: &str, path: &str) -> reqwest::Response {
        self.req(reqwest::Method::GET, token, path).send().await.unwrap()
    }
    pub async fn get_ok(&self, token: &str, path: &str) -> serde_json::Value {
        let r = self.get(token, path).await;
        assert_eq!(r.status(), 200, "{path}");
        json(r).await
    }
    /// O bot publica; devolve o id da mensagem aceita.
    pub async fn post(&self, token: &str, text: &str, reply_to: Option<i64>) -> i64 {
        let r = self
            .req(reqwest::Method::POST, token, "/bot/v1/messages")
            .json(&serde_json::json!({ "text": text, "reply_to": reply_to }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201, "{text}");
        json(r).await["id"].as_i64().unwrap()
    }
}

pub fn ids(v: &serde_json::Value) -> Vec<i64> {
    v["messages"].as_array().unwrap().iter().map(|m| m["id"].as_i64().unwrap()).collect()
}

/// Espera até `f` devolver algo, por no máximo `secs` segundos.
pub async fn wait_for<T, F, Fut>(secs: u64, mut f: F) -> T
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        if let Some(v) = f().await {
            return v;
        }
        assert!(std::time::Instant::now() < deadline, "esperei {secs} s e não aconteceu");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
