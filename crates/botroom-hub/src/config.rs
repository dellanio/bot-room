//! Configuração do hub.
use std::path::PathBuf;

pub const DEFAULT_PORT: u16 = 8780;

#[derive(Debug, Clone)]
pub struct Config {
    /// Onde ficam o banco, o segredo do painel e os ícones.
    pub data_dir: PathBuf,
    pub port: u16,
    /// Endereço que os bots usam para chegar ao hub; vai no convite.
    pub public_url: String,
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

/// Endereço que vai no convite. Prefere o nome completo da tailnet, que
/// funciona de qualquer máquina dela; o nome curto depende de cada cliente
/// resolver o MagicDNS, e nem todo bot consegue. Sem Tailscale, usa o nome da máquina.
pub fn default_public_url(port: u16) -> String {
    let host = crate::diag::read_tailscale().dns_name.unwrap_or_else(|| gethostname::gethostname().to_string_lossy().to_lowercase());
    format!("http://{host}:{port}")
}
