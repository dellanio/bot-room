mod common;
use common::*;
use serde_json::json;

const NEW: &str = "senha-nova-123";

async fn login(hub: &TestHub, password: &str) -> u16 {
    client().post(hub.url("/api/v1/session")).json(&json!({ "password": password })).send().await.unwrap().status().as_u16()
}

#[tokio::test]
async fn owner_changes_the_panel_password() {
    let (hub, owner) = spawn_with_owner().await;
    let other_device = client();
    assert_eq!(other_device.post(hub.url("/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap().status(), 200);

    let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "current": PASSWORD, "password": NEW })).send().await.unwrap();
    assert_eq!(r.status(), 204);

    assert_eq!(login(&hub, PASSWORD).await, 401);
    assert_eq!(login(&hub, NEW).await, 200);
    // quem trocou continua dentro; a sessão do outro aparelho cai
    assert_eq!(owner.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 200);
    assert_eq!(other_device.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 401);
    let events = hub.state.db.list_events_filtered(None, 50, Some("password_changed")).unwrap();
    assert_eq!(events.len(), 1);
    // o registro diz de onde veio a troca e nunca a senha
    let detail = events[0].detail.to_string();
    assert!(detail.contains("127.0.0.1"), "{detail}");
    assert!(!detail.contains(NEW) && !detail.contains(PASSWORD), "{detail}");
}

#[tokio::test]
async fn on_the_hub_machine_the_current_password_is_not_needed() {
    // quem esqueceu a senha redefine pelo painel de desktop, que entra sem ela
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "password": NEW })).send().await.unwrap();
    assert_eq!(r.status(), 204);
    assert_eq!(login(&hub, NEW).await, 200);
}

#[tokio::test]
async fn wrong_current_password_changes_nothing_and_counts_as_a_failed_login() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "current": "errada123", "password": NEW })).send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"], "wrong_password");
    assert_eq!(login(&hub, NEW).await, 401);
    assert_eq!(hub.state.db.list_events_filtered(None, 50, Some("owner_login_failed")).unwrap().len(), 2);
    assert_eq!(login(&hub, PASSWORD).await, 200);
}

#[tokio::test]
async fn guessing_the_current_password_is_throttled() {
    let (hub, owner) = spawn_with_owner().await;
    for _ in 0..5 {
        let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "current": "errada123", "password": NEW })).send().await.unwrap();
        assert_eq!(r.status(), 403);
    }
    let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "current": PASSWORD, "password": NEW })).send().await.unwrap();
    assert_eq!(r.status(), 429);
    assert_eq!(login(&hub, NEW).await, 429);
}

#[tokio::test]
async fn short_password_is_refused() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.put(hub.url("/api/v1/password")).json(&json!({ "current": PASSWORD, "password": "curta" })).send().await.unwrap();
    assert_eq!(r.status(), 422);
    assert_eq!(json(r).await["error"], "weak_password");
}

#[tokio::test]
async fn changing_the_password_needs_the_owner_session() {
    let (hub, _owner) = spawn_with_owner().await;
    let r = client().put(hub.url("/api/v1/password")).json(&json!({ "current": PASSWORD, "password": NEW })).send().await.unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(login(&hub, PASSWORD).await, 200);
}
