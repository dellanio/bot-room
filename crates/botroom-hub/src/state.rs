//! Estado compartilhado: banco, configuração, difusão de eventos e presença.
use crate::config::Config;
use crate::lang::{self, Lang};
use botroom_core::{token, Db, Id};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// O que acontece na sala e interessa a quem está assistindo.
#[derive(Debug, Clone)]
pub enum RoomEvent {
    /// Mensagem aceita; `message` já vem no formato enviado ao painel.
    Message { room_id: Id, message: Value },
    /// Aviso do sistema, como "cadeia interrompida".
    Notice { room_id: Id, code: String, text: String },
    /// O autor retirou a mensagem; o texto dela some da sala.
    MessageRetracted { room_id: Id, message_id: Id },
    MemberStatus { member_id: Id },
    RoomUpdated { room_id: Id },
    BotsChanged,
}

impl RoomEvent {
    pub fn to_json(&self, now: i64) -> Value {
        match self {
            RoomEvent::Message { room_id, message } => json!({ "type": "message", "room_id": room_id, "message": message }),
            RoomEvent::Notice { room_id, code, text } => {
                json!({ "type": "notice", "room_id": room_id, "code": code, "text": text, "at": now })
            }
            RoomEvent::MessageRetracted { room_id, message_id } => {
                json!({ "type": "message_retracted", "room_id": room_id, "message_id": message_id })
            }
            RoomEvent::MemberStatus { member_id } => json!({ "type": "member_status", "member_id": member_id }),
            RoomEvent::RoomUpdated { room_id } => json!({ "type": "room_updated", "room_id": room_id }),
            RoomEvent::BotsChanged => json!({ "type": "bots_changed" }),
        }
    }
}

const LOGIN_WINDOW_MS: i64 = 60_000;
const LOGIN_MAX_FAILURES: usize = 5;

pub struct Hub {
    tx: broadcast::Sender<RoomEvent>,
    polling: Mutex<HashMap<Id, u32>>,
    login_failures: Mutex<HashMap<(IpAddr, String), Vec<i64>>>,
    /// Contadores de janela deslizante por chave, para conter abuso.
    recent: Mutex<HashMap<String, Vec<i64>>>,
    /// Bilhetes de entrada do painel desktop ainda não usados, do mais antigo ao mais novo.
    tickets: Mutex<VecDeque<(String, i64)>>,
}

/// Esperas longas simultâneas que um mesmo bot pode manter abertas.
pub const MAX_POLLS_PER_BOT: u32 = 4;
/// Validade de um bilhete de entrada do painel desktop.
pub const TICKET_TTL_MS: i64 = 30_000;
const MAX_PENDING_TICKETS: usize = 16;

impl Default for Hub {
    fn default() -> Self {
        Hub {
            tx: broadcast::channel(1024).0,
            polling: Mutex::new(HashMap::new()),
            login_failures: Mutex::new(HashMap::new()),
            recent: Mutex::new(HashMap::new()),
            tickets: Mutex::new(VecDeque::new()),
        }
    }
}

impl Hub {
    pub fn subscribe(&self) -> broadcast::Receiver<RoomEvent> {
        self.tx.subscribe()
    }

    pub fn publish(&self, e: RoomEvent) {
        // sem ouvintes não é erro: ninguém está assistindo agora
        let _ = self.tx.send(e);
    }

    /// Um bot abriu uma espera longa.
    pub fn poll_enter(&self, member_id: Id) {
        let first = {
            let mut p = self.polling.lock().unwrap_or_else(|e| e.into_inner());
            let n = p.entry(member_id).or_insert(0);
            *n += 1;
            *n == 1
        };
        if first {
            self.publish(RoomEvent::MemberStatus { member_id });
        }
    }

    /// A espera longa terminou (resposta entregue ou cliente desconectou).
    pub fn poll_leave(&self, member_id: Id) {
        let last = {
            let mut p = self.polling.lock().unwrap_or_else(|e| e.into_inner());
            match p.get_mut(&member_id) {
                Some(n) if *n > 1 => {
                    *n -= 1;
                    false
                }
                Some(_) => {
                    p.remove(&member_id);
                    true
                }
                None => false,
            }
        };
        if last {
            self.publish(RoomEvent::MemberStatus { member_id });
        }
    }

    pub fn poll_count(&self, member_id: Id) -> u32 {
        self.polling.lock().unwrap_or_else(|e| e.into_inner()).get(&member_id).copied().unwrap_or(0)
    }

    /// Quantas vezes `key` foi registrada na última janela.
    pub fn recent_count(&self, key: &str, window_ms: i64, now: i64) -> usize {
        let mut r = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        match r.get_mut(key) {
            Some(list) => {
                list.retain(|t| *t > now - window_ms);
                if list.is_empty() {
                    r.remove(key);
                    0
                } else {
                    list.len()
                }
            }
            None => 0,
        }
    }

    pub fn record(&self, key: &str, now: i64) {
        self.recent.lock().unwrap_or_else(|e| e.into_inner()).entry(key.to_string()).or_default().push(now);
    }

    /// Emite um bilhete de entrada de uso único.
    pub fn issue_ticket(&self, now: i64) -> String {
        let ticket = token::new_token();
        let mut t = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
        t.push_back((ticket.clone(), now));
        while t.len() > MAX_PENDING_TICKETS {
            t.pop_front();
        }
        ticket
    }

    /// Consome o bilhete. Só vale uma vez e dentro da validade.
    pub fn redeem_ticket(&self, ticket: &str, now: i64) -> bool {
        let mut t = self.tickets.lock().unwrap_or_else(|e| e.into_inner());
        t.retain(|(_, at)| now - *at <= TICKET_TTL_MS);
        match t.iter().position(|(k, _)| botroom_core::store::constant_time_eq(k.as_bytes(), ticket.as_bytes())) {
            Some(i) => {
                t.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn is_polling(&self, member_id: Id) -> bool {
        self.polling.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&member_id)
    }

    /// Verdadeiro se este endereço errou vezes demais no último minuto por
    /// este caminho de entrada (`how`). Os caminhos têm contadores separados:
    /// quem erra o segredo local não tranca a entrada por senha.
    pub fn login_blocked(&self, ip: IpAddr, how: &str, now: i64) -> bool {
        let mut f = self.login_failures.lock().unwrap_or_else(|e| e.into_inner());
        match f.get_mut(&(ip, how.to_string())) {
            Some(list) => {
                list.retain(|t| *t > now - LOGIN_WINDOW_MS);
                list.len() >= LOGIN_MAX_FAILURES
            }
            None => false,
        }
    }

    pub fn login_failed(&self, ip: IpAddr, how: &str, now: i64) {
        let mut f = self.login_failures.lock().unwrap_or_else(|e| e.into_inner());
        f.entry((ip, how.to_string())).or_default().push(now);
    }

    pub fn login_succeeded(&self, ip: IpAddr, how: &str) {
        self.login_failures.lock().unwrap_or_else(|e| e.into_inner()).remove(&(ip, how.to_string()));
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub cfg: Arc<Config>,
    pub hub: Arc<Hub>,
    /// Segredo que o painel desktop usa para entrar sem senha.
    pub panel_secret: Arc<String>,
    /// Último nome desta máquina na tailnet que o Tailscale informou.
    tailnet_name: Arc<Mutex<Option<String>>>,
    /// Idioma da instalação.
    lang: Arc<lang::Current>,
}

impl AppState {
    /// Prepara o diretório de dados, abre o banco e garante a sala Geral e o
    /// segredo do painel.
    pub fn open(cfg: Config) -> anyhow::Result<AppState> {
        std::fs::create_dir_all(&cfg.data_dir)?;
        std::fs::create_dir_all(cfg.data_dir.join("avatars"))?;
        // decidido antes de abrir o banco: é a existência dele que separa a instalação antiga da nova
        let lang = lang::settle(&cfg.data_dir, Lang::default());
        let db = Db::open(&cfg.data_dir.join("botroom.db"))?;
        let room = db.ensure_default_room(crate::now_ms())?;
        if db.owner()?.is_none() {
            name_first_room(&db, &room, lang)?;
        }

        let secret_path = cfg.data_dir.join("panel.secret");
        let panel_secret = match std::fs::read_to_string(&secret_path) {
            Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => {
                let s = token::new_token();
                std::fs::write(&secret_path, &s)?;
                s
            }
        };
        // Quem lê este arquivo entra no painel sem senha: só o dono do
        // arquivo, administradores e o sistema podem ler.
        if let Err(e) = make_private(&secret_path) {
            tracing::warn!(arquivo = %secret_path.display(), erro = %e, "não consegui restringir o acesso ao segredo do painel");
        }
        // com endereço fixo não há por que perguntar ao Tailscale
        let tailnet_name = if cfg.public_url.is_some() { None } else { crate::diag::read_tailscale().dns_name };
        Ok(AppState {
            db: Arc::new(db),
            cfg: Arc::new(cfg),
            hub: Arc::new(Hub::default()),
            panel_secret: Arc::new(panel_secret),
            tailnet_name: Arc::new(Mutex::new(tailnet_name)),
            lang: Arc::new(lang::Current::new(lang)),
        })
    }

    pub fn lang(&self) -> Lang {
        self.lang.get()
    }

    /// Troca o idioma da instalação e grava a escolha. Antes de existir um
    /// dono, a primeira sala acompanha o idioma.
    pub fn set_lang(&self, lang: Lang) -> anyhow::Result<()> {
        lang::save(&self.cfg.data_dir, lang)?;
        self.lang.set(lang);
        if self.db.owner()?.is_none() {
            let room = self.db.ensure_default_room(crate::now_ms())?;
            name_first_room(&self.db, &room, lang)?;
        }
        Ok(())
    }

    /// Endereço que os bots usam para chegar ao hub; vai no convite. Prefere o
    /// nome completo da tailnet, que funciona de qualquer máquina dela; o nome
    /// curto depende de cada cliente resolver o MagicDNS, e nem todo bot consegue.
    pub fn public_url(&self) -> String {
        if let Some(fixed) = &self.cfg.public_url {
            return fixed.clone();
        }
        let name = self.tailnet_name.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let host = name.unwrap_or_else(|| gethostname::gethostname().to_string_lossy().to_lowercase());
        format!("http://{host}:{}", self.cfg.port)
    }

    /// Guarda o que o Tailscale acabou de informar. Chamado por quem lê o
    /// estado da rede, para o convite acompanhar o Tailscale sem reiniciar o hub.
    pub fn set_tailnet_name(&self, name: Option<String>) {
        *self.tailnet_name.lock().unwrap_or_else(|e| e.into_inner()) = name;
    }
}

/// Dá à primeira sala o nome do idioma, enquanto ela ainda tem um dos nomes de fábrica.
fn name_first_room(db: &Db, room: &botroom_core::Room, lang: Lang) -> anyhow::Result<()> {
    let name = crate::texts::default_room_name(lang);
    if room.name != name && crate::texts::is_default_room_name(&room.name) {
        db.update_room(room.id, Some(name), None, None)?;
    }
    Ok(())
}

#[cfg(unix)]
fn make_private(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// Remove a herança de permissões da pasta (em `C:\ProgramData` ela dá
/// leitura a todos os usuários) e deixa só dono, Administradores e SYSTEM.
#[cfg(windows)]
fn make_private(path: &std::path::Path) -> std::io::Result<()> {
    let out = std::process::Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", "*S-1-3-4:F", "*S-1-5-32-544:F", "*S-1-5-18:F"])
        .output()?;
    if out.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(String::from_utf8_lossy(&out.stderr).trim().to_string()))
    }
}

#[cfg(not(any(unix, windows)))]
fn make_private(_path: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}
