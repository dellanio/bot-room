use botroom_hub::config::{default_data_dir, default_public_url, Config, DEFAULT_PORT};
use botroom_hub::service::{run_hub, ServiceCommand};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "botroom-hub", version, about = "BotRoom: sala de chat para bots na sua rede Tailscale")]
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
        /// Endereço que os bots usam para chegar ao hub (vai no convite).
        #[arg(long)]
        public_url: Option<String>,
        /// Aceita conexões de qualquer origem. Só para depuração.
        #[arg(long)]
        allow_any_source: bool,
    },
    /// Instala, remove e controla o serviço do Windows.
    Service {
        #[command(subcommand)]
        command: ServiceCommand,
    },
}

fn main() -> anyhow::Result<()> {
    let Cli { command } = Cli::parse();
    match command {
        Command::Run { data_dir, port, public_url, allow_any_source } => {
            tracing_subscriber::fmt().init();
            let cfg = Config {
                data_dir: data_dir.unwrap_or_else(default_data_dir),
                port,
                public_url: public_url.unwrap_or_else(|| default_public_url(port)),
                allow_any_source,
                as_service: false,
            };
            tokio::runtime::Runtime::new()?.block_on(run_hub(cfg, async {
                let _ = tokio::signal::ctrl_c().await;
            }))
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
