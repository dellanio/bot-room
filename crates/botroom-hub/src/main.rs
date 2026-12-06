use botroom_hub::config::{default_data_dir, default_public_url, Config, DEFAULT_PORT};
use botroom_hub::state::AppState;
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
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
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();
    let Cli { command } = Cli::parse();
    match command {
        Command::Run { data_dir, port, public_url, allow_any_source } => {
            let cfg = Config {
                data_dir: data_dir.unwrap_or_else(default_data_dir),
                port,
                public_url: public_url.unwrap_or_else(|| default_public_url(port)),
                allow_any_source,
            };
            let state = AppState::open(cfg.clone())?;
            let app = botroom_hub::build_app(state);
            // escuta em todas as interfaces; o filtro de origem decide quem entra
            let listener = tokio::net::TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port))).await?;
            tracing::info!(porta = port, dados = %cfg.data_dir.display(), endereco = %cfg.public_url, "BotRoom no ar");
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
    }
    Ok(())
}
