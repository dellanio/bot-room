//! O hub como serviço do sistema: plano de instalação e o laço do servidor.
use crate::config::Config;
use crate::hubfile::HubFile;
use crate::state::AppState;
use clap::Subcommand;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

#[cfg(windows)]
mod windows;

pub const SERVICE_NAME: &str = "BotRoom";
pub const SERVICE_DESCRIPTION: &str = "Sala de chat para bots na sua rede privada";
pub const FIREWALL_RULE: &str = "BotRoom (Tailscale)";
/// Regra à parte para as redes que o dono autorizou: a do Tailscale nunca muda.
pub const FIREWALL_RULE_EXTRA: &str = "BotRoom (outras redes)";
/// Faixas de endereço do Tailscale: as únicas origens que a regra de firewall abre.
pub const TAILSCALE_RANGES: &str = "100.64.0.0/10,fd7a:115c:a1e0::/48";
/// Quanto o hub espera as conexões abertas terminarem antes de parar de vez.
pub const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_secs(3);
const TAILNET_REFRESH: std::time::Duration = std::time::Duration::from_secs(15);
const SID_SYSTEM: &str = "*S-1-5-18";
const SID_ADMINS: &str = "*S-1-5-32-544";

#[derive(Subcommand, Debug, Clone)]
pub enum ServiceCommand {
    /// Registra o serviço, abre a porta para o Tailscale e inicia. Exige administrador.
    Install {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Porta do hub. Sem isto, mantém a da instalação anterior ou usa a padrão.
        #[arg(long)]
        port: Option<u16>,
        /// Usuário que poderá abrir o painel desktop sem senha (padrão: quem está instalando).
        #[arg(long)]
        grant_user: Option<String>,
        /// Idioma escolhido no instalador, como o número que o Windows dá a ele (1033, 1046, 3082, 2052).
        /// Só vale para instalação que ainda não escolheu idioma.
        #[arg(long)]
        installer_lang: Option<u32>,
    },
    /// Para e remove o serviço e a regra de firewall. Exige administrador.
    Uninstall {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Apaga também salas, mensagens e configurações.
        #[arg(long)]
        purge_data: bool,
    },
    Start,
    Stop,
    /// Mostra `running`, `stopped` ou `not-installed`.
    Status,
    /// Ponto de entrada usado pelo gerenciador de serviços do Windows.
    #[command(hide = true)]
    Run {
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long)]
        port: Option<u16>,
    },
}

/// Tudo que a instalação do serviço precisa decidir, sem tocar no sistema.
#[derive(Debug, Clone)]
pub struct InstallPlan {
    pub exe: PathBuf,
    pub data_dir: PathBuf,
    pub port: u16,
    /// Usuário que ganha leitura do segredo do painel.
    pub grant_user: Option<String>,
}

impl InstallPlan {
    /// Argumentos com que o Windows inicia o serviço.
    pub fn service_args(&self) -> Vec<String> {
        vec![
            "service".into(),
            "run".into(),
            "--data-dir".into(),
            self.data_dir.to_string_lossy().into_owned(),
            "--port".into(),
            self.port.to_string(),
        ]
    }

    /// Argumentos de `netsh` que criam a regra de entrada só para o Tailscale.
    pub fn firewall_add_args(&self) -> Vec<String> {
        vec![
            "advfirewall".into(),
            "firewall".into(),
            "add".into(),
            "rule".into(),
            format!("name={FIREWALL_RULE}"),
            "dir=in".into(),
            "action=allow".into(),
            "protocol=TCP".into(),
            format!("localport={}", self.port),
            format!("remoteip={TAILSCALE_RANGES}"),
        ]
    }

    /// Argumentos de `icacls` que deixam o segredo do painel legível só por
    /// SYSTEM, Administradores e o usuário que instalou.
    pub fn secret_acl_args(&self, secret: &Path) -> Vec<String> {
        secret_acl(secret, self.grant_user.as_deref())
    }

    /// O mesmo, em ordem de tentativa: com o usuário que instalou e, se o
    /// Windows não reconhecer o nome dele, só com SYSTEM e Administradores
    /// (o painel desktop então pede a senha).
    pub fn secret_acl_attempts(&self, secret: &Path) -> Vec<Vec<String>> {
        let mut attempts = vec![secret_acl(secret, self.grant_user.as_deref())];
        if self.grant_user.is_some() {
            attempts.push(secret_acl(secret, None));
        }
        attempts
    }

    /// Passos de `icacls` que fecham o diretório de dados. `C:\ProgramData`
    /// deixa qualquer usuário criar arquivos nas subpastas; sem isto outra
    /// conta do computador poderia ler o banco ou plantar arquivos que o
    /// serviço, rodando como SYSTEM, abriria.
    pub fn data_dir_acl_steps(&self) -> Vec<Vec<String>> {
        data_dir_acl(&self.data_dir, self.grant_user.as_deref())
    }

    pub fn data_dir_acl_attempts(&self) -> Vec<Vec<Vec<String>>> {
        let mut attempts = vec![data_dir_acl(&self.data_dir, self.grant_user.as_deref())];
        if self.grant_user.is_some() {
            attempts.push(data_dir_acl(&self.data_dir, None));
        }
        attempts
    }
}

fn secret_acl(secret: &Path, user: Option<&str>) -> Vec<String> {
    let mut args = vec![
        secret.to_string_lossy().into_owned(),
        "/inheritance:r".into(),
        "/grant:r".into(),
        format!("{SID_SYSTEM}:F"),
        format!("{SID_ADMINS}:F"),
    ];
    if let Some(user) = user {
        args.push(format!("{user}:R"));
    }
    args
}

fn data_dir_acl(dir: &Path, user: Option<&str>) -> Vec<Vec<String>> {
    let dir = dir.to_string_lossy().into_owned();
    let quiet = ["/T", "/C", "/Q"].map(String::from);
    let mut own = vec![dir.clone(), "/setowner".into(), SID_ADMINS.into()];
    own.extend(quiet.clone());
    let mut grant = vec![
        dir.clone(),
        "/inheritance:r".into(),
        "/grant:r".into(),
        format!("{SID_SYSTEM}:(OI)(CI)F"),
        format!("{SID_ADMINS}:(OI)(CI)F"),
    ];
    if let Some(user) = user {
        grant.push(format!("{user}:(OI)(CI)RX"));
    }
    let mut reset = vec![format!("{dir}\\*"), "/reset".into()];
    reset.extend(quiet);
    vec![own, grant, reset]
}

/// Argumentos de `netsh` que abrem a porta para as redes autorizadas pelo dono.
pub fn firewall_extra_add_args(port: u16, ranges: &[String]) -> Vec<String> {
    vec![
        "advfirewall".into(),
        "firewall".into(),
        "add".into(),
        "rule".into(),
        format!("name={FIREWALL_RULE_EXTRA}"),
        "dir=in".into(),
        "action=allow".into(),
        "protocol=TCP".into(),
        format!("localport={port}"),
        format!("remoteip={}", ranges.join(",")),
    ]
}

pub fn firewall_extra_delete_args() -> Vec<String> {
    vec!["advfirewall".into(), "firewall".into(), "delete".into(), "rule".into(), format!("name={FIREWALL_RULE_EXTRA}")]
}

/// O comando que o dono roda como administrador quando o hub não é o serviço.
pub fn firewall_extra_command(port: u16, ranges: &[String]) -> String {
    let quote = |args: Vec<String>| args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    let delete = format!("netsh {}", quote(firewall_extra_delete_args()));
    if ranges.is_empty() { delete } else { format!("{delete} & netsh {}", quote(firewall_extra_add_args(port, ranges))) }
}

/// Deixa a regra das outras redes igual à lista: apaga a antiga e, havendo
/// faixas, cria a nova. Fora do Windows não há o que fazer.
#[cfg(windows)]
pub fn sync_extra_firewall(port: u16, ranges: &[String]) -> Result<(), String> {
    use std::process::Command;
    let mut delete = Command::new("netsh");
    delete.args(firewall_extra_delete_args());
    crate::diag::hide_window(&mut delete);
    let _ = delete.output();
    if ranges.is_empty() {
        return Ok(());
    }
    let mut add = Command::new("netsh");
    add.args(firewall_extra_add_args(port, ranges));
    crate::diag::hide_window(&mut add);
    match add.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(windows))]
pub fn sync_extra_firewall(_port: u16, _ranges: &[String]) -> Result<(), String> {
    Ok(())
}

pub fn firewall_delete_args() -> Vec<String> {
    vec!["advfirewall".into(), "firewall".into(), "delete".into(), "rule".into(), format!("name={FIREWALL_RULE}")]
}

/// `GET <path>` em `addr` responde 200? Bloqueante, com limite de tempo.
pub fn http_ok(addr: SocketAddr, path: &str, timeout: std::time::Duration) -> bool {
    use std::io::{Read, Write};
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, timeout) else { return false };
    let _ = s.set_read_timeout(Some(timeout));
    let _ = s.set_write_timeout(Some(timeout));
    if s.write_all(format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).is_err() {
        return false;
    }
    let mut head = [0u8; 12];
    s.read_exact(&mut head).is_ok() && head.starts_with(b"HTTP/1.1 200")
}

/// Sobe o hub e atende até `shutdown` terminar. Usado por `run` e pelo serviço.
pub async fn run_hub(cfg: Config, shutdown: impl Future<Output = ()> + Send + 'static) -> anyhow::Result<()> {
    let state = AppState::open(cfg.clone())?;
    let app = crate::build_app(state.clone());
    crate::webhook::start(state.clone());
    // escuta em todas as interfaces; o filtro de origem decide quem entra
    let listener = tokio::net::TcpListener::from_std(crate::net::bind_hub(cfg.port)?)?;
    if let Err(e) = (HubFile { port: cfg.port }).save(&cfg.data_dir) {
        tracing::warn!(erro = %e, "não consegui gravar hub.json; o painel desktop vai usar a porta padrão");
    }
    tracing::info!(porta = cfg.port, dados = %cfg.data_dir.display(), endereco = %state.public_url(), "BotRoom no ar");

    // O serviço confere a regra das outras redes ao subir: cobre reinstalação e troca de porta.
    if cfg.as_service {
        let ranges: Vec<String> = state.allowed_ranges().unwrap_or_default().into_iter().map(|r| r.cidr).collect();
        let port = cfg.port;
        tokio::task::spawn_blocking(move || {
            if let Err(e) = sync_extra_firewall(port, &ranges) {
                tracing::warn!(erro = %e, "não consegui conferir a regra de firewall das outras redes");
            }
        });
    }

    // No boot o hub pode subir antes do Tailscale: continua perguntando, para
    // o convite passar a sair com o nome da tailnet assim que ele existir.
    if cfg.public_url.is_none() {
        let st = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(TAILNET_REFRESH).await;
                if let Ok(t) = tokio::task::spawn_blocking(crate::diag::read_tailscale).await {
                    st.set_tailnet_name(t.dns_name);
                }
            }
        });
    }

    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        shutdown.await;
        let _ = stop_tx.send(true);
    });
    let mut graceful = stop_rx.clone();
    let mut forced = stop_rx;
    let serve = axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async move {
            let _ = graceful.wait_for(|stop| *stop).await;
        });
    tokio::select! {
        result = async { serve.await } => result?,
        // Esperas longas de bots e conexões do painel não terminam sozinhas:
        // depois do prazo o hub para mesmo assim. Quem estava conectado tenta de novo.
        _ = async {
            let _ = forced.wait_for(|stop| *stop).await;
            tokio::time::sleep(SHUTDOWN_GRACE).await;
        } => tracing::info!("parando com conexões ainda abertas"),
    }
    Ok(())
}

/// Executa um subcomando `service`. Devolve o código de saída do processo.
#[cfg(windows)]
pub fn dispatch(cmd: ServiceCommand) -> anyhow::Result<i32> {
    windows::dispatch(cmd)
}

#[cfg(not(windows))]
pub fn dispatch(_cmd: ServiceCommand) -> anyhow::Result<i32> {
    eprintln!("`service` está disponível só no Windows; no Linux use o pacote do BotRoom.");
    Ok(2)
}
