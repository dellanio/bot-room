mod common;
use common::*;
use serde_json::json;

#[tokio::test]
async fn healthz_is_public() {
    let hub = spawn().await;
    let r = reqwest::get(hub.url("/healthz")).await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(json(r).await["ok"], true);
}

#[tokio::test]
async fn api_requires_session() {
    let hub = spawn().await;
    let r = reqwest::get(hub.url("/api/v1/me")).await.unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(json(r).await["error"], "unauthorized");
}

#[tokio::test]
async fn setup_then_login_flow() {
    let hub = spawn().await;
    let c = client();
    assert_eq!(json(c.get(hub.url("/api/v1/setup")).send().await.unwrap()).await["needs_setup"], true);

    let body = json!({ "name": "Dono", "handle": "dono", "password": PASSWORD });
    assert_eq!(c.post(hub.url("/api/v1/setup")).json(&body).send().await.unwrap().status(), 200);
    assert_eq!(json(c.get(hub.url("/api/v1/setup")).send().await.unwrap()).await["needs_setup"], false);
    let me = json(c.get(hub.url("/api/v1/me")).send().await.unwrap()).await;
    assert_eq!(me["handle"], "dono");

    // o setup só acontece uma vez
    assert_eq!(client().post(hub.url("/api/v1/setup")).json(&body).send().await.unwrap().status(), 409);

    assert_eq!(c.delete(hub.url("/api/v1/session")).send().await.unwrap().status(), 204);
    assert_eq!(c.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 401);

    let wrong = c.post(hub.url("/api/v1/session")).json(&json!({ "password": "errada123" })).send().await.unwrap();
    assert_eq!(wrong.status(), 401);
    let ok = c.post(hub.url("/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap();
    assert_eq!(ok.status(), 200);
    assert_eq!(c.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 200);
}

#[tokio::test]
async fn session_cookie_is_httponly_and_strict() {
    let hub = spawn().await;
    let body = json!({ "name": "Dono", "handle": "dono", "password": PASSWORD });
    let r = reqwest::Client::new().post(hub.url("/api/v1/setup")).json(&body).send().await.unwrap();
    let cookie = r.headers()["set-cookie"].to_str().unwrap().to_string();
    assert!(cookie.starts_with("botroom_session="));
    assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict") && cookie.contains("Path=/"));
}

#[tokio::test]
async fn short_password_and_bad_handle_rejected() {
    let hub = spawn().await;
    let c = client();
    let short = json!({ "name": "Dono", "handle": "dono", "password": "1234567" });
    let r = c.post(hub.url("/api/v1/setup")).json(&short).send().await.unwrap();
    assert_eq!(r.status(), 422);
    assert_eq!(json(r).await["error"], "weak_password");
    let bad = json!({ "name": "Dono", "handle": "Com Espaço", "password": PASSWORD });
    assert_eq!(c.post(hub.url("/api/v1/setup")).json(&bad).send().await.unwrap().status(), 422);
    assert_eq!(json(c.get(hub.url("/api/v1/setup")).send().await.unwrap()).await["needs_setup"], true);
}

#[tokio::test]
async fn local_secret_logs_in() {
    let (hub, _owner) = spawn_with_owner().await;
    let secret = std::fs::read_to_string(hub.dir.path().join("panel.secret")).unwrap();
    let c = client();
    let r = c.post(hub.url("/api/v1/session/local")).json(&json!({ "secret": secret.trim() })).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(c.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 200);
}

#[tokio::test]
async fn wrong_local_secret_rejected() {
    let (hub, _owner) = spawn_with_owner().await;
    let c = client();
    let r = c.post(hub.url("/api/v1/session/local")).json(&json!({ "secret": "chute" })).send().await.unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(c.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 401);
}

#[tokio::test]
async fn login_is_throttled_after_five_failures() {
    let (hub, _owner) = spawn_with_owner().await;
    let c = client();
    for _ in 0..5 {
        let r = c.post(hub.url("/api/v1/session")).json(&json!({ "password": "errada123" })).send().await.unwrap();
        assert_eq!(r.status(), 401);
    }
    // mesmo com a senha certa, a sexta tentativa é barrada
    let r = c.post(hub.url("/api/v1/session")).json(&json!({ "password": PASSWORD })).send().await.unwrap();
    assert_eq!(r.status(), 429);
    let failed = hub.state.db.list_events_filtered(None, 50, Some("owner_login_failed")).unwrap();
    assert_eq!(failed.len(), 5);
}

#[tokio::test]
async fn unknown_api_route_is_json_404_and_ui_fallback_is_html() {
    let (hub, owner) = spawn_with_owner().await;
    let r = owner.get(hub.url("/api/v1/nao-existe")).send().await.unwrap();
    assert_eq!(r.status(), 404);
    let page = reqwest::get(hub.url("/bots")).await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(page.headers()["content-type"].to_str().unwrap().starts_with("text/html"));
}
