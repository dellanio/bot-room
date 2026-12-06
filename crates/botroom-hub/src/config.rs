//! Configuração do hub.
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 8780;

#[derive(Debug, Clone)]
pub struct Config {
    /// Onde ficam o banco, o segredo do painel e os ícones.
    pub data_dir: PathBuf,
    pub port: u16,
    /// Endereço fixo que vai no convite. Sem ele, o hub usa o nome desta
    /// máquina na tailnet, acompanhando o Tailscale enquanto roda.
    pub public_url: Option<String>,
    /// Desliga o filtro de origem. Só para depuração.
    pub allow_any_source: bool,
    /// Verdadeiro quando o hub foi iniciado pelo gerenciador de serviços.
    pub as_service: bool,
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
