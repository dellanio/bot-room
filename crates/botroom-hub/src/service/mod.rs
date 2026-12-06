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
pub const SERVICE_DESCRIPTION: &str = "Sala de chat para bots na sua rede Tailscale";
pub const FIREWALL_RULE: &str = "BotRoom (Tailscale)";
/// Faixas de endereço do Tailscale: as únicas origens que a regra de firewall abre.
pub const TAILSCALE_RANGES: &str = "100.64.0.0/10,fd7a:115c:a1e0::/48";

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
        let mut args = vec![
            secret.to_string_lossy().into_owned(),
            "/inheritance:r".into(),
            "/grant:r".into(),
            "*S-1-5-18:F".into(),
            "*S-1-5-32-544:F".into(),
        ];
        if let Some(user) = &self.grant_user {
            args.push(format!("{user}:R"));
        }
        args
    }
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
    let app = crate::build_app(state);
    // escuta em todas as interfaces; o filtro de origem decide quem entra
    let listener = tokio::net::TcpListener::from_std(crate::net::bind_hub(cfg.port)?)?;
    if let Err(e) = (HubFile { port: cfg.port }).save(&cfg.data_dir) {
        tracing::warn!(erro = %e, "não consegui gravar hub.json; o painel desktop vai usar a porta padrão");
    }
    tracing::info!(porta = cfg.port, dados = %cfg.data_dir.display(), endereco = %cfg.public_url, "BotRoom no ar");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown)
        .await?;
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
