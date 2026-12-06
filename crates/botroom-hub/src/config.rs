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

/// O nome completo desta máquina na tailnet (`maquina.tailXXXX.ts.net`), tirado
/// da saída de `tailscale status --json`.
pub fn parse_tailscale_dns_name(status_json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(status_json).ok()?;
    let name = v.get("Self")?.get("DNSName")?.as_str()?.trim_end_matches('.').to_lowercase();
    let ok = !name.is_empty()
        && name.contains('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    ok.then_some(name)
}

/// Pergunta ao Tailscale instalado qual é o nome completo desta máquina.
fn tailscale_dns_name() -> Option<String> {
    let out = std::process::Command::new("tailscale").args(["status", "--json"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    parse_tailscale_dns_name(&String::from_utf8_lossy(&out.stdout))
}

/// Endereço que vai no convite. Prefere o nome completo da tailnet, que
/// funciona de qualquer máquina dela; o nome curto depende de cada cliente
/// resolver o MagicDNS, e nem todo bot consegue. Sem Tailscale, usa o nome da máquina.
pub fn default_public_url(port: u16) -> String {
    let host = tailscale_dns_name().unwrap_or_else(|| gethostname::gethostname().to_string_lossy().to_lowercase());
    format!("http://{host}:{port}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_full_tailnet_name_from_tailscale_status() {
        let json = r#"{"Version":"1.80","Self":{"HostName":"MEU-PC","DNSName":"meu-pc.tail1a2b3c.ts.net.","Online":true},"Peer":{}}"#;
        assert_eq!(parse_tailscale_dns_name(json).as_deref(), Some("meu-pc.tail1a2b3c.ts.net"));
    }

    #[test]
    fn ignores_status_without_a_dns_name() {
        assert_eq!(parse_tailscale_dns_name(r#"{"Self":{"DNSName":""}}"#), None);
        assert_eq!(parse_tailscale_dns_name("não é json"), None);
        assert_eq!(parse_tailscale_dns_name(r#"{"Self":{"DNSName":"evil.example.com/x?"}}"#), None);
    }
}
