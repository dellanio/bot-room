mod common;
use common::*;
use serde_json::json;

fn no_redirect() -> reqwest::Client {
    reqwest::Client::builder().cookie_store(true).redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

async fn ask_ticket(hub: &TestHub, secret: &str) -> reqwest::Response {
    client().post(hub.url("/api/v1/session/ticket")).json(&json!({ "secret": secret })).send().await.unwrap()
}

#[tokio::test]
async fn ticket_opens_a_session_once() {
    let (hub, _owner) = spawn_with_owner().await;
    let r = ask_ticket(&hub, &hub.state.panel_secret).await;
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["expires_in"], 30);
    let ticket = v["ticket"].as_str().unwrap().to_string();

    let c = no_redirect();
    let r = c.get(hub.url(&format!("/enter?ticket={ticket}"))).send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert_eq!(r.headers()["location"], "/");
    assert_eq!(r.headers()["cache-control"], "no-store");
    assert!(r.headers()["set-cookie"].to_str().unwrap().starts_with("botroom_session="));
    assert_eq!(c.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 200);

    let again = no_redirect();
    let r = again.get(hub.url(&format!("/enter?ticket={ticket}"))).send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert!(r.headers().get("set-cookie").is_none(), "bilhete usado duas vezes abriu sessão");
    assert_eq!(again.get(hub.url("/api/v1/me")).send().await.unwrap().status(), 401);
}

#[tokio::test]
async fn wrong_secret_gets_no_ticket() {
    let (hub, _owner) = spawn_with_owner().await;
    assert_eq!(ask_ticket(&hub, "chute").await.status(), 401);
    let failed = hub.state.db.list_events_filtered(None, 50, Some("owner_login_failed")).unwrap();
    assert_eq!(failed.len(), 1);
    assert!(format!("{:?}", failed[0]).contains("local_secret"));
}

#[tokio::test]
async fn expired_ticket_is_refused() {
    let hub = spawn().await;
    let now = 1_000_000;
    let t = hub.state.hub.issue_ticket(now);
    assert!(!hub.state.hub.redeem_ticket(&t, now + 30_001));
    let t = hub.state.hub.issue_ticket(now);
    assert!(hub.state.hub.redeem_ticket(&t, now + 1));
    assert!(!hub.state.hub.redeem_ticket(&t, now + 2));
    assert!(!hub.state.hub.redeem_ticket("", now));
}

#[tokio::test]
async fn ticket_before_setup_only_redirects() {
    let hub = spawn().await;
    let r = ask_ticket(&hub, &hub.state.panel_secret).await;
    assert_eq!(r.status(), 200);
    let ticket = json(r).await["ticket"].as_str().unwrap().to_string();
    let r = no_redirect().get(hub.url(&format!("/enter?ticket={ticket}"))).send().await.unwrap();
    assert_eq!(r.status(), 303);
    assert!(r.headers().get("set-cookie").is_none());
}

#[tokio::test]
async fn invalid_ticket_redirects_without_session() {
    let (hub, _owner) = spawn_with_owner().await;
    for path in ["/enter?ticket=inventado", "/enter"] {
        let r = no_redirect().get(hub.url(path)).send().await.unwrap();
        assert_eq!(r.status(), 303, "{path}");
        assert!(r.headers().get("set-cookie").is_none(), "{path}");
    }
}

#[tokio::test]
async fn ticket_is_never_audited_or_logged() {
    let (hub, _owner) = spawn_with_owner().await;
    let ticket = json(ask_ticket(&hub, &hub.state.panel_secret).await).await["ticket"].as_str().unwrap().to_string();
    no_redirect().get(hub.url(&format!("/enter?ticket={ticket}"))).send().await.unwrap();
    let events = format!("{:?}", hub.state.db.list_events_filtered(None, 200, None).unwrap());
    assert!(events.contains("ticket"), "a entrada por bilhete deve ficar na auditoria");
    assert!(!events.contains(&ticket));
    assert!(!events.contains(hub.state.panel_secret.as_str()));
}

#[tokio::test]
async fn pending_tickets_are_capped() {
    let hub = spawn().await;
    let all: Vec<String> = (0..40).map(|i| hub.state.hub.issue_ticket(1000 + i)).collect();
    let valid = all.iter().filter(|t| hub.state.hub.redeem_ticket(t, 2000)).count();
    assert_eq!(valid, 16);
    assert!(!hub.state.hub.redeem_ticket(&all[0], 2000));
}
