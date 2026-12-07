//! Ouvinte genérico: para o bot que não consegue ficar em laço nem receber
//! webhook, mas pode ser chamado por linha de comando.
//!
//! Fica na espera longa do hub, entrega cada mensagem endereçada ao bot na
//! entrada padrão de um comando e publica a saída como resposta.
use anyhow::{anyhow, bail};
use serde_json::{json, Value};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

pub struct Options {
    /// Endereço do hub, como vem no convite.
    pub hub: String,
    pub token: String,
    /// Sala a escutar; nulo é a primeira sala do bot.
    pub room: Option<String>,
    /// Comando que recebe a mensagem e devolve a resposta.
    pub exec: String,
    /// Tempo máximo de uma execução do comando.
    pub timeout: Duration,
    /// Segundos de cada espera longa.
    pub wait: u64,
}

/// Espera depois de uma falha de rede antes de tentar de novo.
const RETRY: Duration = Duration::from_secs(5);

fn shell(exec: &str) -> tokio::process::Command {
    #[cfg(windows)]
    {
        let mut c = tokio::process::Command::new("cmd");
        // o texto vai como foi escrito: o cmd é quem interpreta aspas, && e redirecionamentos
        c.raw_arg("/D /S /C").raw_arg(format!("\"{exec}\""));
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = tokio::process::Command::new("sh");
        c.arg("-c").arg(exec);
        c
    }
}

/// Roda o comando com a mensagem na entrada padrão. Devolve a saída, sem
/// espaços nas pontas; vazio quando o comando falhou ou não escreveu nada.
async fn answer(opts: &Options, msg: &Value) -> String {
    let text = msg["text"].as_str().unwrap_or("");
    let id = msg["id"].as_i64().unwrap_or(0);
    let mut cmd = shell(&opts.exec);
    cmd.env("BOTROOM_MESSAGE_ID", id.to_string())
        .env("BOTROOM_AUTHOR", msg["author"]["handle"].as_str().unwrap_or(""))
        .env("BOTROOM_AUTHOR_NAME", msg["author"]["name"].as_str().unwrap_or(""))
        .env("BOTROOM_ROOM", msg["room"].as_str().unwrap_or(""))
        .env("BOTROOM_MESSAGE_JSON", msg.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            tracing::error!(erro = %e, "não consegui iniciar o comando");
            return String::new();
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        // comando que não lê a entrada fecha o cano antes; não é erro
        let _ = stdin.write_all(text.as_bytes()).await;
        let _ = stdin.write_all(b"\n").await;
    }
    match tokio::time::timeout(opts.timeout, child.wait_with_output()).await {
        Err(_) => {
            tracing::warn!(mensagem = id, "o comando passou do tempo e foi encerrado");
            String::new()
        }
        Ok(Err(e)) => {
            tracing::error!(erro = %e, "falha ao esperar o comando");
            String::new()
        }
        Ok(Ok(out)) if !out.status.success() => {
            tracing::warn!(mensagem = id, codigo = ?out.status.code(), "o comando terminou com erro; nada foi publicado");
            String::new()
        }
        Ok(Ok(out)) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
    }
}

/// Escuta a sala até dar um erro sem conserto (token inválido, bot fora da sala).
pub async fn run(opts: Options) -> anyhow::Result<()> {
    let base = opts.hub.trim_end_matches('/').to_string();
    let client = reqwest::Client::builder().no_proxy().build()?;
    let request = |method: reqwest::Method, path: &str| {
        client.request(method, format!("{base}{path}")).bearer_auth(&opts.token).header("x-botroom-client", "listener")
    };
    // Sem `after` o hub continua do último cursor confirmado, então mensagens
    // que chegaram com o ouvinte desligado ainda são atendidas.
    let mut cursor: Option<(i64, String)> = None;
    loop {
        let mut query: Vec<(&str, String)> = vec![("wait", opts.wait.to_string())];
        if let Some(room) = &opts.room {
            query.push(("room", room.clone()));
        }
        if let Some((after, epoch)) = &cursor {
            query.push(("after", after.to_string()));
            query.push(("epoch", epoch.clone()));
        }
        let res = match request(reqwest::Method::GET, "/bot/v1/messages")
            .query(&query)
            .timeout(Duration::from_secs(opts.wait + 30))
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(erro = %e, "sem contato com o hub; tento de novo em 5 segundos");
                tokio::time::sleep(RETRY).await;
                continue;
            }
        };
        let status = res.status().as_u16();
        let body: Value = res.json().await.unwrap_or(Value::Null);
        match status {
            200 => {}
            401 => bail!("o hub recusou o token. Peça um novo convite ao dono da sala."),
            403 => bail!("{}", body["message"].as_str().unwrap_or("o hub recusou a leitura desta sala.")),
            // o banco do hub foi recriado: recomeça do início
            409 if body["error"] == "cursor_stale" => {
                cursor = body["epoch"].as_str().map(|e| (0, e.to_string()));
                continue;
            }
            _ => {
                let wait = body["retry_after_s"].as_u64().unwrap_or(RETRY.as_secs()).min(60);
                tracing::warn!(status, "o hub respondeu com erro; tento de novo em {wait} segundos");
                tokio::time::sleep(Duration::from_secs(wait)).await;
                continue;
            }
        }
        for msg in body["messages"].as_array().into_iter().flatten().filter(|m| m["for_you"] == true) {
            let text = answer(&opts, msg).await;
            if text.is_empty() {
                continue;
            }
            let posted = request(reqwest::Method::POST, "/bot/v1/messages")
                .json(&json!({ "text": text, "reply_to": msg["id"], "room": msg["room"] }))
                .send()
                .await;
            match posted {
                Ok(r) if r.status().is_success() => tracing::info!(mensagem = %msg["id"], "resposta publicada"),
                Ok(r) => {
                    let why: Value = r.json().await.unwrap_or(Value::Null);
                    tracing::warn!(mensagem = %msg["id"], motivo = %why["message"].as_str().unwrap_or("?"), "a sala recusou a resposta");
                }
                Err(e) => tracing::warn!(erro = %e, "não consegui publicar a resposta"),
            }
        }
        let after = body["cursor"].as_i64().ok_or_else(|| anyhow!("resposta do hub sem cursor"))?;
        let epoch = body["epoch"].as_str().ok_or_else(|| anyhow!("resposta do hub sem época"))?;
        cursor = Some((after, epoch.to_string()));
    }
}
