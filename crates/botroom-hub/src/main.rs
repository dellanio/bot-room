use botroom_hub::config::{default_data_dir, Config, DEFAULT_PORT};
use botroom_hub::service::{run_hub, ServiceCommand};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "botroom-hub", version, about = "BotRoom: sala de chat para bots na sua rede privada")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Roda o hub em primeiro plano.
    Run {
        /// Onde ficam o banco, os ícones e o segredo do painel.
        #[arg(long)]
        data_dir: Option<PathBuf>,
        #[arg(long, default_value_t = DEFAULT_PORT)]
        port: u16,
        /// Endereço que os bots usam para chegar ao hub (vai no convite). Padrão: o nome desta máquina na tailnet.
        #[arg(long)]
        public_url: Option<String>,
        /// Aceita conexões de qualquer origem. Só para depuração.
        #[arg(long)]
        allow_any_source: bool,
        /// Aceita também esta faixa de rede privada (CIDR), como 192.168.1.0/24. Pode repetir.
        #[arg(long = "allow-range", value_name = "CIDR")]
        allow_range: Vec<String>,
        /// Dito pelo serviço do sistema (systemd) ao iniciar o hub: o painel mostra que o serviço está rodando.
        #[arg(long, hide = true)]
        as_service: bool,
    },
    /// Escuta uma sala e entrega cada mensagem endereçada ao bot a um comando.
    Listen {
        /// Endereço do hub, como vem no convite (ex.: http://maquina.tailnet.ts.net:8780).
        #[arg(long)]
        hub: String,
        /// Token do bot. Sem esta opção, é lido da variável de ambiente BOTROOM_TOKEN.
        #[arg(long)]
        token: Option<String>,
        /// Sala a escutar (o room= do convite). Padrão: a primeira sala do bot.
        #[arg(long)]
        room: Option<String>,
        /// Comando que recebe o texto da mensagem na entrada padrão e escreve a resposta na saída.
        #[arg(long)]
        exec: String,
        /// Segundos que o comando pode levar antes de ser encerrado.
        #[arg(long, default_value_t = 120)]
        timeout: u64,
    },
    /// Instala, remove e controla o serviço do Windows.
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
}

/// Espera o pedido para parar: Ctrl+C e, no Linux e no macOS, também o SIGTERM do systemd.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn main() -> anyhow::Result<()> {
    let Cli { command } = Cli::parse();
    match command {
        Command::Run { data_dir, port, public_url, allow_any_source, allow_range, as_service } => {
            tracing_subscriber::fmt().init();
            let cfg = Config {
                data_dir: data_dir.unwrap_or_else(default_data_dir),
                port,
                public_url,
                allow_any_source,
                allow_ranges: allow_range,
                as_service,
            };
            tokio::runtime::Runtime::new()?.block_on(run_hub(cfg, stop_signal()))
        }
        Command::Listen { hub, token, room, exec, timeout } => {
            tracing_subscriber::fmt().init();
            let token = token
                .or_else(|| std::env::var("BOTROOM_TOKEN").ok())
                .filter(|t| !t.trim().is_empty())
                .ok_or_else(|| anyhow::anyhow!("informe o token do bot com --token ou na variável de ambiente BOTROOM_TOKEN"))?;
            let opts = botroom_hub::listen::Options {
                hub,
                token: token.trim().to_string(),
                room,
                exec,
                timeout: std::time::Duration::from_secs(timeout),
                wait: 30,
            };
            tokio::runtime::Runtime::new()?.block_on(async {
                tokio::select! {
                    r = botroom_hub::listen::run(opts) => r,
                    _ = tokio::signal::ctrl_c() => Ok(()),
                }
            })
        }
        Command::Service { command } => match botroom_hub::service::dispatch(command) {
            Ok(code) => std::process::exit(code),
            Err(e) => {
                eprintln!("Erro: {e}");
                std::process::exit(1);
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn as_service(args: &[&str]) -> bool {
        match Cli::try_parse_from(args).unwrap().command {
            Command::Run { as_service, .. } => as_service,
            _ => panic!("esperava o comando run"),
        }
    }

    #[test]
    fn run_is_foreground_unless_the_system_service_says_so() {
        assert!(!as_service(&["botroom-hub", "run"]));
        assert!(as_service(&["botroom-hub", "run", "--as-service"]));
    }
}
