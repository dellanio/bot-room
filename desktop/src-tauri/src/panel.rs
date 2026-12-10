//! Como o painel acha o hub e entra nele. Sem dependência do Tauri, para
//! poder ser testado sozinho.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 8780;
/// Endereço de mentira que a tela de servidor parado abre para pedir nova tentativa.
pub const RETRY_HOST: &str = "retry.botroom.invalid";
/// Endereço de mentira por onde a aba Geral pede uma ação ao painel.
pub const ACTION_HOST: &str = "app.botroom.invalid";
/// Argumento com que o sistema abre o painel no login: ele começa na bandeja.
pub const AUTOSTART_ARG: &str = "--autostart";

/// Onde o serviço guarda `hub.json` e `panel.secret`. `BOTROOM_DATA_DIR`
/// existe só para desenvolvimento.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BOTROOM_DATA_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        let base = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
        PathBuf::from(base).join("BotRoom")
    } else {
        PathBuf::from("/var/lib/botroom")
    }
}

/// Porta do hub, lida de `hub.json`. Sem arquivo ou com arquivo inválido, a padrão.
pub fn hub_port(data_dir: &Path) -> u16 {
    std::fs::read_to_string(data_dir.join("hub.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("port")?.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|p| *p != 0)
        .unwrap_or(DEFAULT_PORT)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfflineReason {
    NotResponding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// Entra direto, com bilhete de uso único.
    Enter(String),
    /// Abre o painel sem sessão: ele mostra a tela de senha.
    Plain(String),
    Offline(OfflineReason),
}

pub trait Http {
    fn get_ok(&self, url: &str) -> bool;
    /// Corpo da resposta quando ela é 200.
    fn post_json(&self, url: &str, body: &str) -> Option<String>;
}

pub fn base_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// Decide o que a janela deve abrir agora.
pub fn resolve_entry(data_dir: &Path, http: &dyn Http) -> Entry {
    let base = base_url(hub_port(data_dir));
    if !http.get_ok(&format!("{base}/healthz")) {
        return Entry::Offline(OfflineReason::NotResponding);
    }
    let plain = Entry::Plain(format!("{base}/"));
    // sem conseguir ler o segredo (outro usuário do Windows, por exemplo), a entrada é por senha
    let Some(secret) = std::fs::read_to_string(data_dir.join("panel.secret")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    else {
        return plain;
    };
    let body = serde_json::json!({ "secret": secret }).to_string();
    let ticket = http
        .post_json(&format!("{base}/api/v1/session/ticket"), &body)
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| v.get("ticket")?.as_str().map(str::to_string))
        .filter(|t| !t.is_empty());
    match ticket {
        Some(t) => Entry::Enter(format!("{base}/enter?ticket={}", percent_encode(&t))),
        None => plain,
    }
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// O que a aba Geral pode pedir ao painel. A lista é fechada e nenhuma ação
/// leva dado da página: a pasta aberta é sempre a de dados.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Conta à página se o painel abre com o sistema.
    State,
    OpenDataDir,
    Autostart(bool),
}

fn action_for(path: &str) -> Option<Action> {
    match path {
        "state" => Some(Action::State),
        "open-data" => Some(Action::OpenDataDir),
        "autostart/on" => Some(Action::Autostart(true)),
        "autostart/off" => Some(Action::Autostart(false)),
        _ => None,
    }
}

/// O que o painel roda na página para responder a um pedido da aba Geral.
pub fn state_script(autostart: bool) -> String {
    format!(r#"window.dispatchEvent(new CustomEvent("botroom-desktop",{{detail:{{autostart:{autostart}}}}}));"#)
}

/// O painel foi aberto pelo sistema, no login, e não pelo dono?
pub fn started_by_system(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().skip(1).any(|a| a == AUTOSTART_ARG)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// Página do próprio hub ou tela local do painel.
    Allow,
    /// Pedido de nova tentativa vindo da tela de servidor parado.
    Retry,
    /// Pedido da aba Geral: o painel faz e a página fica onde está.
    Action(Action),
    /// Endereço de fora: abre no navegador padrão, não na janela.
    External,
    Deny,
}

/// A janela só navega dentro do hub local; o resto vai para o navegador.
pub fn classify_navigation(url: &str, port: u16) -> Nav {
    if url == "about:blank" {
        return Nav::Allow;
    }
    let Some((scheme, rest)) = url.split_once("://") else { return Nav::Deny };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Nav::Deny;
    }
    match scheme {
        "tauri" if authority == "localhost" => Nav::Allow,
        "http" | "https" if authority == "tauri.localhost" => Nav::Allow,
        "http" if authority == format!("127.0.0.1:{port}") => Nav::Allow,
        "http" | "https" if authority == RETRY_HOST => Nav::Retry,
        "https" if authority == ACTION_HOST => {
            let path = rest[authority.len()..].split(['?', '#']).next().unwrap_or("").trim_start_matches('/');
            action_for(path).map_or(Nav::Deny, Nav::Action)
        }
        "http" | "https" => Nav::External,
        _ => Nav::Deny,
    }
}

/// Um link que pede janela nova deve abrir no navegador do sistema? Vale para
/// endereços de fora e para o próprio hub ("Abrir chat na web"); nunca para a
/// tela local do painel nem para os endereços de mentira.
pub fn opens_in_browser(url: &str, port: u16) -> bool {
    match classify_navigation(url, port) {
        Nav::External => true,
        Nav::Allow => url.starts_with("http://127.0.0.1:"),
        _ => false,
    }
}

/// Cliente HTTP mínimo, só para `127.0.0.1`.
pub struct LocalHttp;

impl Http for LocalHttp {
    fn get_ok(&self, url: &str) -> bool {
        request("GET", url, None).is_some()
    }

    fn post_json(&self, url: &str, body: &str) -> Option<String> {
        request("POST", url, Some(body))
    }
}

fn request(method: &str, url: &str, body: Option<&str>) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let addr: SocketAddr = host.parse().ok()?;
    if !addr.ip().is_loopback() {
        return None;
    }
    let timeout = Duration::from_secs(2);
    let mut s = TcpStream::connect_timeout(&addr, timeout).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.set_write_timeout(Some(timeout)).ok()?;
    let body = body.unwrap_or("");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).ok()?;
    let mut raw = Vec::new();
    s.take(64 * 1024).read_to_end(&mut raw).ok()?;
    let text = String::from_utf8_lossy(&raw);
    let (head, payload) = text.split_once("\r\n\r\n")?;
    head.starts_with("HTTP/1.1 200").then(|| payload.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        up: bool,
        ticket: Option<&'static str>,
        posts: RefCell<Vec<(String, String)>>,
    }

    impl Fake {
        fn new(up: bool, ticket: Option<&'static str>) -> Fake {
            Fake { up, ticket, posts: RefCell::new(vec![]) }
        }
    }

    impl Http for Fake {
        fn get_ok(&self, url: &str) -> bool {
            assert!(url.ends_with("/healthz"), "{url}");
            self.up
        }
        fn post_json(&self, url: &str, body: &str) -> Option<String> {
            self.posts.borrow_mut().push((url.to_string(), body.to_string()));
            self.ticket.map(|t| serde_json::json!({ "ticket": t, "expires_in": 30 }).to_string())
        }
    }

    fn dir_with_secret(secret: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        if let Some(s) = secret {
            std::fs::write(dir.path().join("panel.secret"), s).unwrap();
        }
        dir
    }

    #[test]
    fn data_dir_is_where_the_service_keeps_its_files() {
        if std::env::var_os("BOTROOM_DATA_DIR").is_some() {
            return; // em desenvolvimento a pasta vem da variável
        }
        if cfg!(windows) {
            assert!(data_dir().ends_with("BotRoom"));
        } else {
            assert_eq!(data_dir(), PathBuf::from("/var/lib/botroom"));
        }
    }

    #[test]
    fn port_comes_from_hub_file_or_default() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(hub_port(dir.path()), 8780);
        std::fs::write(dir.path().join("hub.json"), r#"{"port": 9123}"#).unwrap();
        assert_eq!(hub_port(dir.path()), 9123);
        for junk in ["{ lixo", r#"{"port": 0}"#, r#"{"port": 99999}"#, r#"{"port": "8780"}"#] {
            std::fs::write(dir.path().join("hub.json"), junk).unwrap();
            assert_eq!(hub_port(dir.path()), 8780, "{junk}");
        }
    }

    #[test]
    fn offline_page_when_hub_is_down() {
        let dir = dir_with_secret(Some("s3gr3d0"));
        let http = Fake::new(false, Some("abc"));
        assert_eq!(resolve_entry(dir.path(), &http), Entry::Offline(OfflineReason::NotResponding));
        assert!(http.posts.borrow().is_empty(), "não deve mandar o segredo para um hub que não responde");
    }

    #[test]
    fn enters_with_ticket_when_secret_is_readable() {
        let dir = dir_with_secret(Some("s3gr3d0\n"));
        let http = Fake::new(true, Some("abc"));
        assert_eq!(resolve_entry(dir.path(), &http), Entry::Enter("http://127.0.0.1:8780/enter?ticket=abc".into()));
        assert_eq!(
            *http.posts.borrow(),
            [("http://127.0.0.1:8780/api/v1/session/ticket".to_string(), r#"{"secret":"s3gr3d0"}"#.to_string())]
        );
    }

    #[test]
    fn uses_the_port_from_hub_file() {
        let dir = dir_with_secret(Some("x"));
        std::fs::write(dir.path().join("hub.json"), r#"{"port":9123}"#).unwrap();
        let http = Fake::new(true, Some("abc"));
        assert_eq!(resolve_entry(dir.path(), &http), Entry::Enter("http://127.0.0.1:9123/enter?ticket=abc".into()));
    }

    #[test]
    fn falls_back_to_password_without_secret() {
        for secret in [None, Some(""), Some("  \n")] {
            let dir = dir_with_secret(secret);
            let http = Fake::new(true, Some("abc"));
            assert_eq!(resolve_entry(dir.path(), &http), Entry::Plain("http://127.0.0.1:8780/".into()));
            assert!(http.posts.borrow().is_empty());
        }
    }

    #[test]
    fn falls_back_to_password_when_ticket_is_refused() {
        let dir = dir_with_secret(Some("velho"));
        assert_eq!(resolve_entry(dir.path(), &Fake::new(true, None)), Entry::Plain("http://127.0.0.1:8780/".into()));
    }

    #[test]
    fn ticket_with_odd_characters_is_escaped() {
        let dir = dir_with_secret(Some("x"));
        let http = Fake::new(true, Some("a b&c#d"));
        assert_eq!(resolve_entry(dir.path(), &http), Entry::Enter("http://127.0.0.1:8780/enter?ticket=a%20b%26c%23d".into()));
    }

    #[test]
    fn new_window_links_go_to_the_system_browser() {
        let port = 8780;
        for yes in ["https://tailscale.com/download", "http://meu-pc.tail1a2b3c.ts.net:8780/", "http://127.0.0.1:8780/", "https://x.com/dellanioz"] {
            assert!(opens_in_browser(yes, port), "{yes}");
        }
        for no in ["http://tauri.localhost/index.html", "tauri://localhost/index.html", "about:blank", "https://app.botroom.invalid/open-data", "https://retry.botroom.invalid/", "file:///C:/x", "javascript:alert(1)"] {
            assert!(!opens_in_browser(no, port), "{no}");
        }
    }

    #[test]
    fn general_tab_asks_the_panel_for_its_actions() {
        let port = 8780;
        for (url, action) in [
            ("https://app.botroom.invalid/state", Action::State),
            ("https://app.botroom.invalid/open-data", Action::OpenDataDir),
            ("https://app.botroom.invalid/autostart/on", Action::Autostart(true)),
            ("https://app.botroom.invalid/autostart/off", Action::Autostart(false)),
            ("https://app.botroom.invalid/state?x=1", Action::State),
        ] {
            assert_eq!(classify_navigation(url, port), Nav::Action(action), "{url}");
        }
    }

    #[test]
    fn state_reply_is_a_window_event_with_the_autostart_flag() {
        assert_eq!(state_script(true), r#"window.dispatchEvent(new CustomEvent("botroom-desktop",{detail:{autostart:true}}));"#);
        assert!(state_script(false).contains("autostart:false"));
    }

    #[test]
    fn started_by_the_system_only_with_the_autostart_flag() {
        assert!(started_by_system(["BotRoom.exe", "--autostart"].map(String::from)));
        assert!(!started_by_system(["BotRoom.exe"].map(String::from)));
        assert!(!started_by_system(["BotRoom.exe", "autostart"].map(String::from)));
    }

    #[test]
    fn window_only_navigates_inside_the_local_hub() {
        let port = 8780;
        for ok in ["http://127.0.0.1:8780/", "http://127.0.0.1:8780/enter?ticket=x", "http://tauri.localhost/index.html", "tauri://localhost/index.html", "about:blank"] {
            assert_eq!(classify_navigation(ok, port), Nav::Allow, "{ok}");
        }
        assert_eq!(classify_navigation("https://retry.botroom.invalid/", port), Nav::Retry);
        for out in ["https://tailscale.com/download", "http://127.0.0.1:9999/", "http://127.0.0.1.evil.com:8780/", "http://localhost:8780/", "http://meu-pc.tail1a2b3c.ts.net:8780/"] {
            assert_eq!(classify_navigation(out, port), Nav::External, "{out}");
        }
        // um pedido de ação desconhecido não vira link para o navegador
        for no in ["https://app.botroom.invalid/", "https://app.botroom.invalid/apagar-tudo", "https://app.botroom.invalid/autostart/talvez"] {
            assert_eq!(classify_navigation(no, port), Nav::Deny, "{no}");
        }
        for no in ["file:///C:/Windows/win.ini", "javascript:alert(1)", "ms-settings:x", "", "http://user@127.0.0.1:8780@evil.com/"] {
            assert_eq!(classify_navigation(no, port), Nav::Deny, "{no}");
        }
    }
}
