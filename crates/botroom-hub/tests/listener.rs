//! Ouvinte genérico: fica na espera longa e entrega cada mensagem a um comando.
mod common;
use botroom_hub::listen::{run, Options};
use common::*;
use std::time::Duration;

fn options(s: &Scene, token: &str, exec: &str) -> Options {
    Options { hub: s.hub.base.clone(), token: token.to_string(), room: None, exec: exec.to_string(), timeout: Duration::from_secs(20), wait: 2 }
}

async fn last_from(s: &Scene, handle: &str) -> serde_json::Value {
    wait_for(20, || async { s.history().await.pop().filter(|m| m["author"]["handle"] == handle) }).await
}

#[tokio::test]
async fn command_output_becomes_the_reply() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    let task = tokio::spawn(run(options(&s, &t, "echo resposta do comando")));
    let id = s.say("@grok oi").await;
    let reply = last_from(&s, "grok").await;
    assert_eq!((reply["text"].as_str(), reply["reply_to"].as_i64()), (Some("resposta do comando"), Some(id)));
    // o painel mostra que o bot entra pelo ouvinte
    let bots = json(s.owner.get(s.hub.url("/api/v1/bots")).send().await.unwrap()).await;
    assert_eq!(bots[0]["entry_mode"], "listener");
    task.abort();
}

#[tokio::test]
async fn message_text_goes_to_stdin_and_details_to_the_environment() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    // `sort` devolve o que recebeu na entrada padrão, no Windows e no Unix
    let task = tokio::spawn(run(options(&s, &t, "sort")));
    s.say("@grok repita isto").await;
    assert_eq!(last_from(&s, "grok").await["text"], "@grok repita isto");
    task.abort();

    let (_, c) = s.bot("Claude", "claude").await;
    let show = if cfg!(windows) { "echo %BOTROOM_AUTHOR% %BOTROOM_ROOM% %BOTROOM_MESSAGE_ID%" } else { "echo $BOTROOM_AUTHOR $BOTROOM_ROOM $BOTROOM_MESSAGE_ID" };
    let task = tokio::spawn(run(options(&s, &c, show)));
    let id = s.say("@claude quem fala?").await;
    assert_eq!(last_from(&s, "claude").await["text"], format!("dono geral {id}"));
    task.abort();
}

#[tokio::test]
async fn empty_output_or_failure_posts_nothing_and_the_loop_goes_on() {
    let s = Scene::new().await;
    let (_, t) = s.bot("Grok Bot", "grok").await;
    // falha quando a mensagem traz "falhe"; senão responde
    let exec = if cfg!(windows) { "findstr /C:falhe >nul && exit /b 3 || echo segui" } else { "grep -q falhe && exit 3 || echo segui" };
    let task = tokio::spawn(run(options(&s, &t, exec)));
    s.say("@grok falhe agora").await;
    let ok = s.say("@grok esta vale").await;
    let reply = last_from(&s, "grok").await;
    assert_eq!((reply["text"].as_str(), reply["reply_to"].as_i64()), (Some("segui"), Some(ok)));
    assert_eq!(s.history().await.iter().filter(|m| m["author"]["handle"] == "grok").count(), 1);
    task.abort();
}

#[tokio::test]
async fn bad_token_stops_the_listener_with_an_error() {
    let s = Scene::new().await;
    let err = run(options(&s, "br_errado", "echo x")).await.unwrap_err();
    assert!(err.to_string().contains("token"), "{err}");
}
