//! Leitura do estado da rede (Tailscale) e do próprio servidor, para o
//! assistente de instalação mostrar o que está funcionando.
use crate::config::Config;
use crate::service::http_ok;
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TailscaleState {
    pub installed: bool,
    /// O Tailscale está ligado (não está parado).
    pub running: bool,
    pub logged_in: bool,
    /// Nome completo desta máquina na rede (`maquina.tailXXXX.ts.net`).
    pub dns_name: Option<String>,
    pub ip: Option<String>,
    /// Máquinas da rede, contando esta.
    pub machines_total: u32,
    pub machines_online: u32,
    /// `not_installed`, `stopped`, `logged_out` ou `no_name`; nulo quando está tudo certo.
    pub problem: Option<&'static str>,
}

impl TailscaleState {
    fn not_installed() -> TailscaleState {
        TailscaleState { problem: Some("not_installed"), ..Default::default() }
    }

    fn stopped() -> TailscaleState {
        TailscaleState { installed: true, problem: Some("stopped"), ..Default::default() }
    }
}

fn valid_dns_name(raw: &str) -> Option<String> {
    let name = raw.trim_end_matches('.').to_lowercase();
    let ok = !name.is_empty()
        && name.contains('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    ok.then_some(name)
}

/// Interpreta a saída de `tailscale status --json`.
pub fn parse_tailscale_status(json: &str) -> TailscaleState {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return TailscaleState::not_installed();
    };
    let Some(backend) = v.get("BackendState").and_then(|b| b.as_str()) else {
        return TailscaleState::not_installed();
    };
    match backend {
        "Running" => {}
        "NeedsLogin" | "NeedsMachineAuth" => {
            return TailscaleState { installed: true, running: true, problem: Some("logged_out"), ..Default::default() }
        }
        _ => return TailscaleState::stopped(),
    }
    let me = v.get("Self");
    let dns_name = me.and_then(|s| s.get("DNSName")).and_then(|n| n.as_str()).and_then(valid_dns_name);
    let ip = me
        .and_then(|s| s.get("TailscaleIPs"))
        .and_then(|l| l.as_array())
        .and_then(|l| l.iter().filter_map(|x| x.as_str()).find(|x| x.parse::<std::net::Ipv4Addr>().is_ok()))
        .map(str::to_string);
    let peers: Vec<&serde_json::Value> =
        v.get("Peer").and_then(|p| p.as_object()).map(|p| p.values().collect()).unwrap_or_default();
    let online = peers.iter().filter(|p| p.get("Online").and_then(|o| o.as_bool()).unwrap_or(false)).count();
    TailscaleState {
        installed: true,
        running: true,
        logged_in: true,
        problem: if dns_name.is_none() { Some("no_name") } else { None },
        dns_name,
        ip,
        machines_total: peers.len() as u32 + 1,
        machines_online: online as u32 + 1,
    }
}

/// Onde procurar o programa do Tailscale. O serviço roda como LocalSystem e
/// pode não ter o Tailscale no `PATH`.
fn tailscale_programs() -> Vec<String> {
    let mut list = vec!["tailscale".to_string()];
    if cfg!(windows) {
        let base = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        list.push(format!(r"{base}\Tailscale\tailscale.exe"));
    }
    list
}

/// Pergunta ao Tailscale instalado como ele está.
pub fn read_tailscale() -> TailscaleState {
    for program in tailscale_programs() {
        let mut cmd = Command::new(&program);
        cmd.args(["status", "--json"]);
        hide_window(&mut cmd);
        match cmd.output() {
            Ok(out) if out.status.success() => return parse_tailscale_status(&String::from_utf8_lossy(&out.stdout)),
            // instalado, mas o serviço dele não responde
            Ok(_) => return TailscaleState::stopped(),
            Err(_) => continue,
        }
    }
    TailscaleState::not_installed()
}

/// Não deixa piscar uma janela de console quando o hub roda sem console.
#[cfg(windows)]
pub(crate) fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub(crate) fn hide_window(_cmd: &mut Command) {}

#[derive(Debug, Clone, Serialize)]
pub struct ServerState {
    pub port: u16,
    pub public_url: String,
    /// `running` (serviço do sistema) ou `foreground` (iniciado à mão).
    pub service: &'static str,
    /// O hub responde pelo endereço de rede desta máquina (o do Tailscale ou,
    /// sem ele, o do convite)? Nulo sem endereço para testar.
    pub reachable_via_tailnet: Option<bool>,
    /// A regra de firewall do BotRoom existe? Nulo fora do Windows.
    pub firewall_rule: Option<bool>,
    /// A regra das outras redes existe? Nulo fora do Windows ou sem outras redes.
    pub extra_firewall_rule: Option<bool>,
    /// Quantas faixas o dono autorizou além do Tailscale.
    pub extra_networks: usize,
}

#[cfg(windows)]
fn firewall_rule_present(name: &str) -> Option<bool> {
    let mut cmd = Command::new("netsh");
    cmd.args(["advfirewall", "firewall", "show", "rule", &format!("name={name}")]);
    hide_window(&mut cmd);
    cmd.output().ok().map(|o| o.status.success())
}

#[cfg(not(windows))]
fn firewall_rule_present(_name: &str) -> Option<bool> {
    None
}

/// Estado do servidor visto de dentro. Bloqueante: chame fora das threads de rede.
pub fn read_server(cfg: &Config, public_url: String, tailscale: &TailscaleState, extra_networks: usize) -> ServerState {
    // sem Tailscale, testa o endereço do convite quando ele é um IP de outra rede
    let invite_ip = || {
        let url = reqwest::Url::parse(&public_url).ok()?;
        let ip = url.host_str()?.trim_matches(['[', ']']).parse::<IpAddr>().ok()?;
        (!ip.is_loopback()).then_some(ip)
    };
    let reachable = tailscale.ip.as_deref().and_then(|ip| ip.parse::<IpAddr>().ok()).or_else(invite_ip).map(|ip| {
        http_ok(SocketAddr::new(ip, cfg.port), "/healthz", Duration::from_secs(2))
    });
    ServerState {
        port: cfg.port,
        public_url,
        service: if cfg.as_service { "running" } else { "foreground" },
        reachable_via_tailnet: reachable,
        firewall_rule: firewall_rule_present(crate::service::FIREWALL_RULE),
        extra_firewall_rule: if extra_networks > 0 { firewall_rule_present(crate::service::FIREWALL_RULE_EXTRA) } else { None },
        extra_networks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING: &str = r#"{"Version":"1.80","BackendState":"Running",
      "Self":{"HostName":"MEU-PC","DNSName":"meu-pc.tail1a2b3c.ts.net.","TailscaleIPs":["100.64.0.5","fd7a:115c:a1e0::1"],"Online":true},
      "Peer":{"k1":{"HostName":"muse","Online":true},"k2":{"HostName":"hermes","Online":true},"k3":{"HostName":"celular","Online":false}}}"#;

    #[test]
    fn running_with_peers() {
        let t = parse_tailscale_status(RUNNING);
        assert!(t.installed && t.running && t.logged_in);
        assert_eq!(t.dns_name.as_deref(), Some("meu-pc.tail1a2b3c.ts.net"));
        assert_eq!(t.ip.as_deref(), Some("100.64.0.5"));
        assert_eq!((t.machines_total, t.machines_online), (4, 3));
        assert_eq!(t.problem, None);
    }

    #[test]
    fn needs_login() {
        let t = parse_tailscale_status(r#"{"BackendState":"NeedsLogin","Self":{"DNSName":""},"Peer":null}"#);
        assert!(t.installed && t.running && !t.logged_in);
        assert_eq!(t.problem, Some("logged_out"));
    }

    #[test]
    fn stopped() {
        let t = parse_tailscale_status(r#"{"BackendState":"Stopped","Self":{"DNSName":"x.tail1.ts.net."}}"#);
        assert!(t.installed && !t.running);
        assert_eq!(t.problem, Some("stopped"));
        assert_eq!(t.dns_name, None, "parado não anuncia endereço");
    }

    #[test]
    fn running_without_name() {
        let t = parse_tailscale_status(r#"{"BackendState":"Running","Self":{"DNSName":"","TailscaleIPs":["100.64.0.9"]},"Peer":{}}"#);
        assert_eq!(t.problem, Some("no_name"));
        assert_eq!((t.machines_total, t.machines_online), (1, 1));
    }

    #[test]
    fn hostile_name_is_not_a_name() {
        let t = parse_tailscale_status(r#"{"BackendState":"Running","Self":{"DNSName":"evil.example.com/x?"}}"#);
        assert_eq!(t.dns_name, None);
        assert_eq!(t.problem, Some("no_name"));
    }

    #[test]
    fn garbage_is_not_installed() {
        for text in ["não é json", "{}", ""] {
            let t = parse_tailscale_status(text);
            assert!(!t.installed, "{text}");
            assert_eq!(t.problem, Some("not_installed"));
        }
    }
}
