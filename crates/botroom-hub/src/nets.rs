//! Redes que o dono autorizou além da própria máquina e do Tailscale.
//!
//! Uma faixa só entra se for inteira de endereços privados: assim o hub não
//! passa a responder à internet por descuido. A lista vale para quem pode
//! chamar o hub e para onde o hub pode entregar um webhook.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, RwLock};

/// Quantas faixas o dono pode cadastrar.
pub const MAX_RANGES: usize = 16;
/// Tamanho máximo do rótulo de uma faixa.
pub const MAX_LABEL_CHARS: usize = 60;

/// Blocos de endereços privados: toda faixa aceita cabe inteira em um deles.
const PRIVATE_V4: [(Ipv4Addr, u8); 4] = [
    (Ipv4Addr::new(10, 0, 0, 0), 8),
    (Ipv4Addr::new(172, 16, 0, 0), 12),
    (Ipv4Addr::new(192, 168, 0, 0), 16),
    (Ipv4Addr::new(100, 64, 0, 0), 10),
];
/// Endereços locais únicos do IPv6 (`fc00::/7`).
const PRIVATE_V6: (Ipv6Addr, u8) = (Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 0), 7);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CidrError {
    /// O texto não é uma faixa `endereço/prefixo`.
    Invalid,
    /// A faixa inclui endereços que não são privados.
    NotPrivate,
}

/// Uma faixa de endereços (`192.168.1.0/24`), já com os bits de máquina zerados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    net: IpAddr,
    prefix: u8,
}

fn mask_v4(prefix: u8) -> u32 {
    if prefix == 0 { 0 } else { u32::MAX << (32 - prefix) }
}

fn mask_v6(prefix: u8) -> u128 {
    if prefix == 0 { 0 } else { u128::MAX << (128 - prefix) }
}

fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(ip),
        v4 => v4,
    }
}

impl Cidr {
    /// Lê `endereço/prefixo`. Um endereço sozinho vale como uma máquina só.
    pub fn parse(text: &str) -> Result<Cidr, CidrError> {
        let text = text.trim();
        let (addr, prefix) = match text.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (text, None),
        };
        let ip = canonical(addr.trim().parse::<IpAddr>().map_err(|_| CidrError::Invalid)?);
        let max = if ip.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(p) => p.trim().parse::<u8>().ok().filter(|p| *p <= max).ok_or(CidrError::Invalid)?,
            None => max,
        };
        let net = match ip {
            IpAddr::V4(v4) => IpAddr::V4(Ipv4Addr::from(u32::from(v4) & mask_v4(prefix))),
            IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & mask_v6(prefix))),
        };
        Ok(Cidr { net, prefix })
    }

    /// Lê uma faixa e exige que ela seja inteira de endereços privados.
    pub fn parse_private(text: &str) -> Result<Cidr, CidrError> {
        let cidr = Cidr::parse(text)?;
        if cidr.is_private() { Ok(cidr) } else { Err(CidrError::NotPrivate) }
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.net, canonical(ip)) {
            (IpAddr::V4(net), IpAddr::V4(ip)) => u32::from(ip) & mask_v4(self.prefix) == u32::from(net),
            (IpAddr::V6(net), IpAddr::V6(ip)) => u128::from(ip) & mask_v6(self.prefix) == u128::from(net),
            _ => false,
        }
    }

    /// A faixa cabe inteira em um bloco de endereços privados?
    pub fn is_private(&self) -> bool {
        let inside = |base: IpAddr, base_prefix: u8| self.prefix >= base_prefix && Cidr { net: base, prefix: base_prefix }.contains(self.net);
        match self.net {
            IpAddr::V4(_) => PRIVATE_V4.iter().any(|(b, p)| inside(IpAddr::V4(*b), *p)),
            IpAddr::V6(_) => inside(IpAddr::V6(PRIVATE_V6.0), PRIVATE_V6.1),
        }
    }
}

impl fmt::Display for Cidr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.net, self.prefix)
    }
}

/// Faixa como o dono a cadastrou: o endereço e um nome para lembrar o que é.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedRange {
    pub cidr: String,
    #[serde(default)]
    pub label: String,
}

/// Confere uma lista vinda do painel e a devolve normalizada, sem repetidas.
pub fn validate(ranges: &[AllowedRange]) -> Result<Vec<AllowedRange>, (CidrError, String)> {
    let mut out: Vec<AllowedRange> = Vec::new();
    for r in ranges {
        let cidr = Cidr::parse_private(&r.cidr).map_err(|e| (e, r.cidr.trim().to_string()))?.to_string();
        if out.iter().all(|o| o.cidr != cidr) {
            out.push(AllowedRange { cidr, label: r.label.trim().chars().take(MAX_LABEL_CHARS).collect() });
        }
    }
    Ok(out)
}

/// As faixas em vigor, compartilhadas entre o filtro de origem e o webhook.
#[derive(Debug, Clone, Default)]
pub struct Nets(Arc<RwLock<Vec<Cidr>>>);

impl Nets {
    pub fn new(list: Vec<Cidr>) -> Nets {
        Nets(Arc::new(RwLock::new(list)))
    }

    pub fn set(&self, list: Vec<Cidr>) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = list;
    }

    pub fn list(&self) -> Vec<Cidr> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// O endereço está em alguma faixa autorizada pelo dono?
    pub fn contains(&self, ip: IpAddr) -> bool {
        self.0.read().unwrap_or_else(|e| e.into_inner()).iter().any(|c| c.contains(ip))
    }

    /// Quem pode falar com o hub e receber webhook: a própria máquina, o
    /// Tailscale e as faixas do dono.
    pub fn allows(&self, ip: IpAddr) -> bool {
        crate::net::is_allowed_source(ip) || self.contains(ip)
    }
}

/// Um endereço IPv4 privado desta máquina, com a faixa da rede em que está.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LocalNet {
    pub name: String,
    pub ip: String,
    pub cidr: String,
}

/// Redes privadas em que esta máquina está, fora o Tailscale: é daqui que o
/// painel sugere a faixa e o endereço do convite.
pub fn local_nets() -> Vec<LocalNet> {
    let mut out: Vec<LocalNet> = Vec::new();
    for iface in if_addrs::get_if_addrs().unwrap_or_default() {
        let if_addrs::IfAddr::V4(v4) = &iface.addr else { continue };
        let ip = IpAddr::V4(v4.ip);
        if ip.is_loopback() || crate::net::is_allowed_source(ip) {
            continue;
        }
        let Ok(cidr) = Cidr::parse_private(&format!("{}/{}", v4.ip, v4.prefixlen)) else { continue };
        let net = LocalNet { name: iface.name.clone(), ip: v4.ip.to_string(), cidr: cidr.to_string() };
        if !out.contains(&net) {
            out.push(net);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ranges_and_zeroes_host_bits() {
        assert_eq!(Cidr::parse("192.168.1.37/24").unwrap().to_string(), "192.168.1.0/24");
        assert_eq!(Cidr::parse(" 10.8.0.0/16 ").unwrap().to_string(), "10.8.0.0/16");
        assert_eq!(Cidr::parse("10.1.2.3").unwrap().to_string(), "10.1.2.3/32");
        assert_eq!(Cidr::parse("fd00:1234::5/64").unwrap().to_string(), "fd00:1234::/64");
        for bad in ["", "rede", "10.0.0.0/33", "10.0.0.0/-1", "10.0.0/8", "fd00::/129", "10.0.0.0/8/8"] {
            assert_eq!(Cidr::parse(bad), Err(CidrError::Invalid), "{bad}");
        }
    }

    #[test]
    fn contains_only_its_own_addresses() {
        let lan = Cidr::parse("192.168.1.0/24").unwrap();
        assert!(lan.contains("192.168.1.200".parse().unwrap()));
        assert!(lan.contains("::ffff:192.168.1.7".parse().unwrap()));
        assert!(!lan.contains("192.168.2.1".parse().unwrap()));
        assert!(!lan.contains("fd00::1".parse().unwrap()));
        let ula = Cidr::parse("fd00:1234::/32").unwrap();
        assert!(ula.contains("fd00:1234:9::1".parse().unwrap()));
        assert!(!ula.contains("fd00:1235::1".parse().unwrap()));
    }

    #[test]
    fn only_private_ranges_are_accepted() {
        for ok in ["10.0.0.0/8", "10.8.0.0/24", "172.16.0.0/12", "172.31.5.0/24", "192.168.0.0/16", "192.168.50.7/32", "100.64.0.0/10", "fd00::/8", "fc00::/7", "fd12:3456::/48"] {
            assert!(Cidr::parse_private(ok).is_ok(), "{ok}");
        }
        // a internet inteira, endereços públicos, faixas que passam do bloco privado, a própria máquina
        for no in ["0.0.0.0/0", "::/0", "8.8.8.0/24", "10.0.0.0/7", "172.16.0.0/11", "172.32.0.0/16", "192.168.0.0/15", "100.64.0.0/9", "169.254.0.0/16", "127.0.0.0/8", "fe80::/10", "2001:db8::/32", "fc00::/6"] {
            assert_eq!(Cidr::parse_private(no), Err(CidrError::NotPrivate), "{no}");
        }
    }

    #[test]
    fn validation_normalizes_and_drops_repeats() {
        let list = validate(&[
            AllowedRange { cidr: "192.168.1.9/24".into(), label: "  Casa  ".into() },
            AllowedRange { cidr: "192.168.1.0/24".into(), label: "de novo".into() },
            AllowedRange { cidr: "10.8.0.0/24".into(), label: "x".repeat(200) },
        ])
        .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], AllowedRange { cidr: "192.168.1.0/24".into(), label: "Casa".into() });
        assert_eq!(list[1].label.chars().count(), MAX_LABEL_CHARS);
        assert_eq!(validate(&[AllowedRange { cidr: "8.8.8.8/32".into(), label: String::new() }]), Err((CidrError::NotPrivate, "8.8.8.8/32".into())));
        assert_eq!(validate(&[AllowedRange { cidr: "casa".into(), label: String::new() }]), Err((CidrError::Invalid, "casa".into())));
    }

    #[test]
    fn the_list_adds_to_this_machine_and_tailscale() {
        let nets = Nets::default();
        assert!(nets.allows("127.0.0.1".parse().unwrap()));
        assert!(nets.allows("100.64.0.5".parse().unwrap()));
        assert!(!nets.allows("192.168.1.20".parse().unwrap()));
        nets.set(vec![Cidr::parse("192.168.1.0/24").unwrap()]);
        assert!(nets.allows("192.168.1.20".parse().unwrap()));
        assert!(!nets.allows("192.168.2.20".parse().unwrap()));
        assert!(!nets.allows("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn local_networks_are_private_and_not_tailscale() {
        for n in local_nets() {
            let ip: IpAddr = n.ip.parse().unwrap();
            assert!(Cidr::parse_private(&n.cidr).unwrap().contains(ip), "{n:?}");
            assert!(!crate::net::is_allowed_source(ip), "{n:?}");
        }
    }
}
