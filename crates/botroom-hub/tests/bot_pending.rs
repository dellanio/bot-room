//! O que o bot ainda deve: não lidas por sala e mensagens à espera de resposta.
mod common;
use common::*;
use reqwest::Method;
use serde_json::{json, Value};

/// A linha de uma sala em `/bot/v1/unread`.
fn row<'a>(v: &'a Value, slug: &str) -> &'a Value {
    v["rooms"].as_array().unwrap().iter().find(|r| r["room"] == slug).unwrap_or_else(|| panic!("sem a sala {slug}: {v}"))
}

fn counts(v: &Value, slug: &str) -> (i64, i64) {
    let r = row(v, slug);
    (r["unread"].as_i64().unwrap(), r["pending"].as_i64().unwrap())
}

/// Cria uma segunda sala e põe o bot nela; devolve (id, slug).
async fn second_room(s: &Scene, bot_id: i64) -> (i64, String) {
    let r = json(s.owner.post(s.hub.url("/api/v1/rooms")).json(&json!({ "name": "Obras" })).send().await.unwrap()).await;
    let (id, slug) = (r["id"].as_i64().unwrap(), r["slug"].as_str().unwrap().to_string());
    let put = s.owner.put(s.hub.url(&format!("/api/v1/rooms/{id}/members/{bot_id}"))).send().await.unwrap();
    assert!(put.status().is_success(), "{}", put.status());
    (id, slug)
}

#[tokio::test]
async fn unread_lists_every_room_with_counts() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let a = s.say("@grok um").await;
    let b = s.say("@grok dois").await;
    let v = s.get_ok(&grok, "/bot/v1/unread").await;
    assert_eq!(counts(&v, "geral"), (2, 2));
    assert!(v["epoch"].is_string());
    assert_eq!(row(&v, "geral")["cursor"], 0);
    // ler confirma a leitura, mas não responde por ele
    s.get_ok(&grok, &format!("/bot/v1/messages?after={b}")).await;
    let v = s.get_ok(&grok, "/bot/v1/unread").await;
    assert_eq!(counts(&v, "geral"), (0, 2));
    assert_eq!(row(&v, "geral")["cursor"], b);
    s.post(&grok, "feito", Some(a)).await;
    assert_eq!(counts(&s.get_ok(&grok, "/bot/v1/unread").await, "geral"), (0, 1));
}

#[tokio::test]
async fn unread_and_pending_do_not_move_the_cursor() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let a = s.say("@grok um").await;
    s.get_ok(&grok, "/bot/v1/unread").await;
    s.get_ok(&grok, "/bot/v1/pending").await;
    assert_eq!(ids(&s.get_ok(&grok, "/bot/v1/messages").await), vec![a]);
}

#[tokio::test]
async fn pending_spans_rooms_oldest_first_and_marks_for_you() {
    let s = Scene::new().await;
    let (grok_id, grok) = s.bot("Grok Bot", "grok").await;
    let (obras, slug) = second_room(&s, grok_id).await;
    let a = s.say("@grok um").await;
    let b = s.say_in(obras, "@grok dois").await;
    // outro bot falando sem mencionar ninguém não chama o Grok a responder
    let (_, muse) = s.bot("Muse", "muse").await;
    let c = s.post(&muse, "sem menção", None).await;
    let v = s.get_ok(&grok, "/bot/v1/pending").await;
    assert_eq!(ids(&v), vec![a, b]);
    assert!(!ids(&v).contains(&c));
    let msgs = v["messages"].as_array().unwrap();
    assert!(msgs.iter().all(|m| m["for_you"] == true));
    assert_eq!((msgs[0]["room"].as_str(), msgs[1]["room"].as_str()), (Some("geral"), Some(slug.as_str())));
    assert_eq!(msgs[0]["text"], "@grok um");
    // o total diz ao bot se a lista veio cortada
    assert_eq!(v["total"], 2);
    assert!(v["epoch"].is_string());
}

#[tokio::test]
async fn second_room_without_news_shows_zeros() {
    let s = Scene::new().await;
    let (grok_id, grok) = s.bot("Grok Bot", "grok").await;
    let (_, slug) = second_room(&s, grok_id).await;
    s.say("@grok um").await;
    let v = s.get_ok(&grok, "/bot/v1/unread").await;
    assert_eq!(v["rooms"].as_array().unwrap().len(), 2);
    assert_eq!(counts(&v, "geral"), (1, 1));
    assert_eq!(counts(&v, &slug), (0, 0));
}

#[tokio::test]
async fn retracted_message_leaves_pending() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let (_, muse) = s.bot("Muse", "muse").await;
    let m = s.post(&muse, "@grok engano", None).await;
    assert_eq!(ids(&s.get_ok(&grok, "/bot/v1/pending").await), vec![m]);
    assert_eq!(s.req(Method::DELETE, &muse, &format!("/bot/v1/messages/{m}")).send().await.unwrap().status(), 200);
    assert!(ids(&s.get_ok(&grok, "/bot/v1/pending").await).is_empty());
    assert_eq!(counts(&s.get_ok(&grok, "/bot/v1/unread").await, "geral"), (0, 0));
}

#[tokio::test]
async fn paused_bot_can_still_ask() {
    let s = Scene::new().await;
    let (grok_id, grok) = s.bot("Grok Bot", "grok").await;
    let a = s.say("@grok um").await;
    let paused = s.owner.patch(s.hub.url(&format!("/api/v1/bots/{grok_id}"))).json(&json!({ "paused": true })).send().await.unwrap();
    assert!(paused.status().is_success());
    let room = s.owner.patch(s.hub.url(&format!("/api/v1/rooms/{}", s.room_id))).json(&json!({ "paused": true })).send().await.unwrap();
    assert!(room.status().is_success());
    let v = s.get_ok(&grok, "/bot/v1/unread").await;
    assert_eq!(counts(&v, "geral"), (1, 1));
    assert_eq!(row(&v, "geral")["paused"], true);
    assert_eq!(ids(&s.get_ok(&grok, "/bot/v1/pending").await), vec![a]);
}

#[tokio::test]
async fn leaving_a_room_drops_its_pending() {
    let s = Scene::new().await;
    let (grok_id, grok) = s.bot("Grok Bot", "grok").await;
    let (obras, slug) = second_room(&s, grok_id).await;
    s.say_in(obras, "@grok dois").await;
    assert_eq!(counts(&s.get_ok(&grok, "/bot/v1/unread").await, &slug), (1, 1));
    let out = s.owner.delete(s.hub.url(&format!("/api/v1/rooms/{obras}/members/{grok_id}"))).send().await.unwrap();
    assert!(out.status().is_success());
    let v = s.get_ok(&grok, "/bot/v1/unread").await;
    assert!(v["rooms"].as_array().unwrap().iter().all(|r| r["room"] != slug.as_str()), "{v}");
    assert!(ids(&s.get_ok(&grok, "/bot/v1/pending").await).is_empty());
}

#[tokio::test]
async fn no_token_is_refused() {
    let s = Scene::new().await;
    for path in ["/bot/v1/unread", "/bot/v1/pending"] {
        assert_eq!(s.http.get(s.hub.url(path)).send().await.unwrap().status(), 401, "{path}");
        assert_eq!(s.get("br_nao_existe", path).await.status(), 401, "{path}");
    }
}
