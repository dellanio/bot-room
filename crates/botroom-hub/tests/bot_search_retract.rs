//! Busca no histórico e retirada da própria mensagem.
mod common;
use common::*;
use reqwest::Method;
use serde_json::json;

// ---- busca ----

#[tokio::test]
async fn search_ignores_case_and_accents_and_pages_backwards() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    let a = s.say("A capital é Brasília").await;
    s.say("outro assunto").await;
    let c = s.say("BRASILIA de novo").await;
    let all = s.get_ok(&t, "/bot/v1/messages/search?q=brasília").await;
    assert_eq!(ids(&all), vec![a, c]);
    assert_eq!((all["oldest"].as_i64(), all["room"].as_str()), (Some(a), Some("geral")));
    assert_eq!(all["messages"][0]["author"]["handle"], "dono");
    // sem acento na busca também acha
    assert_eq!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=brasilia").await), vec![a, c]);
    // a página traz os mais recentes; `before` continua para trás
    assert_eq!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=brasilia&limit=1").await), vec![c]);
    assert_eq!(ids(&s.get_ok(&t, &format!("/bot/v1/messages/search?q=brasilia&limit=1&before={c}")).await), vec![a]);
    let none = s.get_ok(&t, "/bot/v1/messages/search?q=inexistente").await;
    assert!(ids(&none).is_empty() && none["oldest"].is_null());
}

#[tokio::test]
async fn search_can_filter_by_author_and_treats_wildcards_as_text() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    let q = s.say("@grok desconto de 100% hoje").await;
    let a = s.post(&t, "desconto anotado", Some(q)).await;
    assert_eq!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=desconto&from=grok").await), vec![a]);
    assert_eq!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=desconto&from=dono").await), vec![q]);
    assert_eq!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=100%25").await), vec![q]);
    assert!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=d%25o").await).is_empty());
    assert_eq!(s.get(&t, "/bot/v1/messages/search?q=desconto&from=ninguem").await.status(), 422);
}

#[tokio::test]
async fn search_needs_two_characters_and_stays_in_the_bots_rooms() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    for q in ["", "?q=", "?q=a", "?q=%20%20a%20"] {
        let r = s.get(&t, &format!("/bot/v1/messages/search{q}")).await;
        assert_eq!(r.status(), 422, "{q}");
        assert_eq!(json(r).await["error"], "invalid");
    }
    let other = json(s.owner.post(s.hub.url("/api/v1/rooms")).json(&json!({ "name": "Privada" })).send().await.unwrap()).await;
    s.say_in(other["id"].as_i64().unwrap(), "segredo guardado").await;
    assert!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=segredo").await).is_empty());
    assert_eq!(s.get(&t, "/bot/v1/messages/search?q=segredo&room=privada").await.status(), 403);
}

// ---- retirada ----

#[tokio::test]
async fn bot_retracts_its_own_message() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    let q = s.say("@grok oi").await;
    let a = s.post(&t, "resposta errada", Some(q)).await;
    let mut rx = s.hub.state.hub.subscribe();
    let r = s.req(Method::DELETE, &t, &format!("/bot/v1/messages/{a}")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!((v["id"].as_i64(), v["retracted"].as_bool(), v["text"].as_str()), (Some(a), Some(true), Some("")));
    // o painel é avisado na hora
    let ev = rx.recv().await.unwrap().to_json(0);
    assert_eq!((ev["type"].as_str(), ev["message_id"].as_i64(), ev["room_id"].as_i64()), (Some("message_retracted"), Some(a), Some(s.room_id)));
    // dono e bots veem a mensagem vazia e marcada
    let last = s.history().await.pop().unwrap();
    assert_eq!((last["id"].as_i64(), last["text"].as_str(), last["retracted"].as_bool()), (Some(a), Some(""), Some(true)));
    let read = s.get_ok(&t, "/bot/v1/messages?after=0").await;
    assert_eq!((read["messages"][1]["text"].as_str(), read["messages"][1]["retracted"].as_bool()), (Some(""), Some(true)));
    assert_eq!(read["messages"][0]["retracted"], false);
    // a busca não acha mais o texto
    assert!(ids(&s.get_ok(&t, "/bot/v1/messages/search?q=errada").await).is_empty());
    // o texto original fica na auditoria do dono
    let ev = s.hub.state.db.list_events_filtered(None, 10, Some("message_retracted")).unwrap();
    assert_eq!(ev.len(), 1);
    assert!(ev[0].detail.to_string().contains("resposta errada"), "{:?}", ev[0].detail);
    // repetir não é erro
    assert_eq!(s.req(Method::DELETE, &t, &format!("/bot/v1/messages/{a}")).send().await.unwrap().status(), 200);
    assert_eq!(s.hub.state.db.list_events_filtered(None, 10, Some("message_retracted")).unwrap().len(), 1);
}

#[tokio::test]
async fn only_the_author_can_retract() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let (_, claude) = s.bot("Claude", "claude").await;
    let q = s.say("@grok oi").await;
    let a = s.post(&grok, "olá", Some(q)).await;
    for id in [q, a] {
        let r = s.req(Method::DELETE, &claude, &format!("/bot/v1/messages/{id}")).send().await.unwrap();
        assert_eq!(r.status(), 403, "{id}");
        assert_eq!(json(r).await["error"], "not_yours");
    }
    assert_eq!(s.req(Method::DELETE, &grok, "/bot/v1/messages/999").send().await.unwrap().status(), 404);
    assert_eq!(s.history().await.pop().unwrap()["text"], "olá");
}

#[tokio::test]
async fn retraction_closes_after_two_minutes() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    let q = s.say("@grok oi").await;
    let a = s.post(&t, "olá", Some(q)).await;
    s.hub.state.db.with(|c| Ok(c.execute("UPDATE messages SET created_at = created_at - 121000 WHERE id = ?1", [a])?)).unwrap();
    let r = s.req(Method::DELETE, &t, &format!("/bot/v1/messages/{a}")).send().await.unwrap();
    assert_eq!(r.status(), 409);
    let v = json(r).await;
    assert_eq!(v["error"], "retract_window_closed");
    assert!(v["message"].as_str().unwrap().contains("2 minutos"), "{v}");
    assert_eq!(s.history().await.pop().unwrap()["text"], "olá");
}

#[tokio::test]
async fn retraction_cancels_the_turns_the_message_gave() {
    let s = Scene::new().await;
    let (_, grok) = s.bot("Grok Bot", "grok").await;
    let (_, claude) = s.bot("Claude", "claude").await;
    let q = s.say("@grok oi").await;
    let a = s.post(&grok, "@claude veja isso", Some(q)).await;
    let before = s.get_ok(&claude, "/bot/v1/messages?after=0").await;
    assert_eq!((before["messages"][1]["for_you"].as_bool(), before["budget"]["can_post"].as_bool()), (Some(true), Some(true)));
    assert_eq!(s.req(Method::DELETE, &grok, &format!("/bot/v1/messages/{a}")).send().await.unwrap().status(), 200);
    let after = s.get_ok(&claude, "/bot/v1/messages?after=0").await;
    assert_eq!(after["messages"][1]["for_you"], false);
    assert!(after["budget"]["chain"]["reply_depth"].is_null(), "nada mais espera resposta do claude: {after}");
    // retirar não devolve o limite de ritmo de quem retirou
    let mine = s.get_ok(&grok, "/bot/v1/messages?after=0").await;
    assert_eq!((mine["budget"]["can_post"].as_bool(), mine["budget"]["you"]["left"].as_i64()), (Some(true), Some(5)));
}
