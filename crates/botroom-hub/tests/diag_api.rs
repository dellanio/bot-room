mod common;
use common::*;

#[tokio::test]
async fn diag_is_open_before_setup_from_loopback() {
    let hub = spawn().await;
    let r = client().get(hub.url("/api/v1/diag")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert!(v["tailscale"]["installed"].is_boolean());
    assert!(v["tailscale"]["machines_total"].is_number());
    assert_eq!(v["server"]["port"], hub.addr.port());
    assert_eq!(v["server"]["service"], "foreground");
    assert_eq!(v["server"]["public_url"], hub.base);
}

#[tokio::test]
async fn diag_needs_session_after_setup() {
    let (hub, owner) = spawn_with_owner().await;
    assert_eq!(client().get(hub.url("/api/v1/diag")).send().await.unwrap().status(), 401);
    assert_eq!(owner.get(hub.url("/api/v1/diag")).send().await.unwrap().status(), 200);
}

#[tokio::test]
async fn diag_never_leaks_secrets() {
    let (hub, owner) = spawn_with_owner().await;
    create_bot(&hub, &owner, "Grok", "grok").await;
    let body = owner.get(hub.url("/api/v1/diag")).send().await.unwrap().text().await.unwrap();
    assert!(!body.contains(hub.state.panel_secret.as_str()));
    assert!(!body.contains("br_"));
}
