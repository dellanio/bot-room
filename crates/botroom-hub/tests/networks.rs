//! Redes permitidas pelo dono: além da própria máquina e do Tailscale.
mod common;
use botroom_hub::config::Config;
use botroom_hub::state::AppState;
use common::*;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap()
}

async fn put(hub: &TestHub, owner: &reqwest::Client, body: Value) -> reqwest::Response {
    owner.put(hub.url("/api/v1/network")).json(&body).send().await.unwrap()
}

/// Hub sem endereço fixo, para o endereço do convite poder ser escolhido no painel.
async fn spawn_without_fixed_address(allow_ranges: Vec<String>) -> (TestHub, reqwest::Client) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lang"), "pt-BR").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let cfg = Config { data_dir: dir.path().to_path_buf(), port: addr.port(), public_url: None, allow_any_source: false, allow_ranges, as_service: false };
    let state = AppState::open(cfg).unwrap();
    let app = botroom_hub::build_app(state.clone());
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
    });
    let hub = TestHub { base: format!("http://{addr}"), addr, state, dir };
    let owner = client();
    let r = owner.post(hub.url("/api/v1/setup")).json(&json!({ "name": "Dono", "handle": "dono", "password": PASSWORD })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    (hub, owner)
}

#[tokio::test]
async fn without_touching_anything_only_this_machine_and_tailscale_get_in() {
    let (hub, owner) = spawn_with_owner().await;
    let v = json(owner.get(hub.url("/api/v1/network")).send().await.unwrap()).await;
    assert_eq!(v["ranges"], json!([]));
    assert_eq!(v["cli_ranges"], json!([]));
    assert!(v["invite_url"].is_null());
    assert_eq!(v["can_edit"], true);
    assert!(v["local_networks"].is_array());
    for ok in ["127.0.0.1", "100.64.0.5", "fd7a:115c:a1e0::1"] {
        assert!(hub.state.source_allowed(ip(ok)), "{ok}");
    }
    for no in ["192.168.1.20", "10.8.0.2", "172.16.5.5", "8.8.8.8", "fd00::1"] {
        assert!(!hub.state.source_allowed(ip(no)), "{no}");
    }
    // sem sessão do dono, a lista não aparece
    assert_eq!(client().get(hub.url("/api/v1/network")).send().await.unwrap().status(), 401);
}

#[tokio::test]
async fn the_owner_adds_a_private_range_and_it_takes_effect_at_once() {
    let (hub, owner) = spawn_with_owner().await;
    let r = put(&hub, &owner, json!({ "ranges": [{ "cidr": "192.168.1.37/24", "label": "Casa" }, { "cidr": "10.8.0.0/24", "label": "WireGuard" }] })).await;
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["ranges"], json!([{ "cidr": "192.168.1.0/24", "label": "Casa" }, { "cidr": "10.8.0.0/24", "label": "WireGuard" }]));
    assert!(hub.state.source_allowed(ip("192.168.1.20")));
    assert!(hub.state.source_allowed(ip("10.8.0.9")));
    assert!(!hub.state.source_allowed(ip("192.168.2.20")));
    assert!(!hub.state.source_allowed(ip("8.8.8.8")));
    // fica gravado, e a mudança entra no registro de atividade
    let again = json(owner.get(hub.url("/api/v1/network")).send().await.unwrap()).await;
    assert_eq!(again["ranges"], v["ranges"]);
    assert_eq!(hub.state.db.list_events_filtered(None, 20, Some("networks_changed")).unwrap().len(), 1);

    // tirar a faixa fecha de novo
    assert_eq!(put(&hub, &owner, json!({ "ranges": [] })).await.status(), 200);
    assert!(!hub.state.source_allowed(ip("192.168.1.20")));
    assert!(hub.state.source_allowed(ip("100.64.0.5")));
}

#[tokio::test]
async fn public_and_malformed_ranges_are_refused_and_change_nothing() {
    let (hub, owner) = spawn_with_owner().await;
    assert_eq!(put(&hub, &owner, json!({ "ranges": [{ "cidr": "10.8.0.0/24", "label": "" }] })).await.status(), 200);
    for (cidr, code) in [("0.0.0.0/0", "range_not_private"), ("8.8.8.0/24", "range_not_private"), ("10.0.0.0/7", "range_not_private"), ("::/0", "range_not_private"), ("minha rede", "range_invalid"), ("10.0.0.0/40", "range_invalid")] {
        let r = put(&hub, &owner, json!({ "ranges": [{ "cidr": "192.168.1.0/24", "label": "" }, { "cidr": cidr, "label": "" }] })).await;
        assert_eq!(r.status(), 422, "{cidr}");
        let v = json(r).await;
        assert_eq!(v["error"], code, "{cidr}");
        assert!(v["message"].as_str().unwrap().contains(cidr), "{v}");
    }
    let many: Vec<Value> = (0..17).map(|i| json!({ "cidr": format!("10.{i}.0.0/16"), "label": "" })).collect();
    assert_eq!(json(put(&hub, &owner, json!({ "ranges": many })).await).await["error"], "too_many_ranges");
    // nada do que foi recusado entrou
    assert!(!hub.state.source_allowed(ip("192.168.1.20")));
    assert!(!hub.state.source_allowed(ip("8.8.8.8")));
    assert!(hub.state.source_allowed(ip("10.8.0.9")));
    // sem sessão não muda
    assert_eq!(client().put(hub.url("/api/v1/network")).json(&json!({ "ranges": [] })).send().await.unwrap().status(), 401);
}

#[tokio::test]
async fn webhook_follows_the_allowed_ranges() {
    let (hub, owner) = spawn_with_owner().await;
    let (_, token) = create_bot(&hub, &owner, "Bot", "bot").await;
    let register = |url: &'static str| {
        let req = reqwest::Client::new().put(hub.url("/bot/v1/webhook")).bearer_auth(&token).json(&json!({ "url": url }));
        async move { req.send().await.unwrap() }
    };
    let r = register("http://192.168.77.9:9000/hook").await;
    assert_eq!(r.status(), 422);
    assert!(json(r).await["message"].as_str().unwrap().contains("192.168.77.9"));
    assert_eq!(put(&hub, &owner, json!({ "ranges": [{ "cidr": "192.168.77.0/24", "label": "Casa" }] })).await.status(), 200);
    assert_eq!(register("http://192.168.77.9:9000/hook").await.status(), 200);
    // fora da faixa continua recusado, e a internet também
    assert_eq!(register("http://192.168.78.9:9000/hook").await.status(), 422);
    assert_eq!(register("http://8.8.8.8/hook").await.status(), 422);
}

#[tokio::test]
async fn the_invite_address_can_be_chosen_when_there_is_no_fixed_one() {
    let (hub, owner) = spawn_without_fixed_address(vec![]).await;
    let r = put(&hub, &owner, json!({ "ranges": [{ "cidr": "192.168.1.0/24", "label": "Casa" }], "invite_url": " http://192.168.1.10:8780/ " })).await;
    assert_eq!(r.status(), 200);
    assert_eq!(json(r).await["invite_url"], "http://192.168.1.10:8780");
    assert_eq!(hub.state.public_url(), "http://192.168.1.10:8780");
    let v = json(owner.post(hub.url("/api/v1/bots")).json(&json!({ "name": "Bot", "handle": "bot" })).send().await.unwrap()).await;
    assert!(v["invite"].as_str().unwrap().contains("http://192.168.1.10:8780/bot/v1"), "{v}");

    for bad in ["https://192.168.1.10:8780", "http://usuario:senha@192.168.1.10", "http://192.168.1.10:8780/painel", "192.168.1.10", "http://"] {
        let r = put(&hub, &owner, json!({ "ranges": [], "invite_url": bad })).await;
        assert_eq!(r.status(), 422, "{bad}");
        assert_eq!(json(r).await["error"], "invite_url_invalid", "{bad}");
    }
    assert_eq!(hub.state.public_url(), "http://192.168.1.10:8780");
    // vazio volta ao automático (o nome no Tailscale ou o nome da máquina)
    assert_eq!(put(&hub, &owner, json!({ "ranges": [], "invite_url": "" })).await.status(), 200);
    assert_ne!(hub.state.public_url(), "http://192.168.1.10:8780");
}

#[tokio::test]
async fn ranges_from_the_command_line_add_to_the_saved_ones() {
    let (hub, owner) = spawn_without_fixed_address(vec!["10.9.0.0/16".into()]).await;
    assert!(hub.state.source_allowed(ip("10.9.3.3")));
    let v = json(owner.get(hub.url("/api/v1/network")).send().await.unwrap()).await;
    assert_eq!(v["cli_ranges"], json!(["10.9.0.0/16"]));
    assert_eq!(v["ranges"], json!([]));
    // salvar a lista do painel não derruba a faixa da linha de comando
    assert_eq!(put(&hub, &owner, json!({ "ranges": [{ "cidr": "192.168.1.0/24", "label": "" }] })).await.status(), 200);
    assert!(hub.state.source_allowed(ip("10.9.3.3")));
    assert!(hub.state.source_allowed(ip("192.168.1.2")));
}

#[test]
fn a_public_range_on_the_command_line_stops_the_hub_from_starting() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = |ranges: Vec<String>| Config { data_dir: dir.path().to_path_buf(), port: 1, public_url: Some("http://x".into()), allow_any_source: false, allow_ranges: ranges, as_service: false };
    let err = AppState::open(cfg(vec!["0.0.0.0/0".into()])).err().expect("faixa pública precisa ser recusada").to_string();
    assert!(err.contains("0.0.0.0/0"), "{err}");
    assert!(AppState::open(cfg(vec!["casa".into()])).is_err());
    assert!(AppState::open(cfg(vec!["192.168.0.0/16".into()])).is_ok());
}

/// No assistente ainda não existe dono: quem está na própria máquina escolhe a
/// rede antes de criar a senha.
#[tokio::test]
async fn the_first_run_wizard_sets_the_network_before_there_is_an_owner() {
    let hub = spawn().await;
    let c = client();
    let seen = json(c.get(hub.url("/api/v1/network")).send().await.unwrap()).await;
    assert_eq!(seen["can_edit"], true);
    let r = put(&hub, &c, json!({ "ranges": [{ "cidr": "192.168.50.0/24", "label": "casa" }] })).await;
    assert_eq!(r.status(), 200);
    assert!(hub.state.source_allowed("192.168.50.7".parse().unwrap()));

    // criado o dono, a porta do assistente fecha
    let r = c.post(hub.url("/api/v1/setup")).json(&json!({ "name": "Dono", "handle": "dono", "password": PASSWORD })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(client().get(hub.url("/api/v1/network")).send().await.unwrap().status(), 401);
    assert_eq!(client().put(hub.url("/api/v1/network")).json(&json!({ "ranges": [] })).send().await.unwrap().status(), 401);
}
