//! Configuração do hub.
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 8787;

#[derive(Debug, Clone)]
pub struct Config {
    /// Onde ficam o banco, o segredo do painel e os ícones.
    pub data_dir: PathBuf,
    pub port: u16,
    /// Endereço que os bots usam para chegar ao hub; vai no convite.
    pub public_url: String,
    /// Desliga o filtro de origem. Só para depuração.
    pub allow_any_source: bool,
}

/// Local padrão de dados de um serviço de máquina em cada sistema.
pub fn default_data_dir() -> PathBuf {
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
        PathBuf::from(base).join("BotRoom")
    } else {
        PathBuf::from("/var/lib/botroom")
    }
}

/// `http://<nome da máquina>:<porta>`, que é como a tailnet a enxerga pelo MagicDNS.
pub fn default_public_url(port: u16) -> String {
    let host = gethostname::gethostname().to_string_lossy().to_lowercase();
    format!("http://{host}:{port}")
}
