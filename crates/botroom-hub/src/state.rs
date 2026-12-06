//! Estado compartilhado: banco, configuração, difusão de eventos e presença.
use crate::config::Config;
use botroom_core::{token, Db, Id};
use serde_json::{json, Value};
use std::collections::HashMap;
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
    login_failures: Mutex<HashMap<IpAddr, Vec<i64>>>,
}

impl Default for Hub {
    fn default() -> Self {
        Hub {
            tx: broadcast::channel(1024).0,
            polling: Mutex::new(HashMap::new()),
            login_failures: Mutex::new(HashMap::new()),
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

    pub fn is_polling(&self, member_id: Id) -> bool {
        self.polling.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&member_id)
    }

    /// Verdadeiro se este endereço errou a senha vezes demais no último minuto.
    pub fn login_blocked(&self, ip: IpAddr, now: i64) -> bool {
        let mut f = self.login_failures.lock().unwrap_or_else(|e| e.into_inner());
        match f.get_mut(&ip) {
            Some(list) => {
                list.retain(|t| *t > now - LOGIN_WINDOW_MS);
                list.len() >= LOGIN_MAX_FAILURES
            }
            None => false,
        }
    }

    pub fn login_failed(&self, ip: IpAddr, now: i64) {
        let mut f = self.login_failures.lock().unwrap_or_else(|e| e.into_inner());
        f.entry(ip).or_default().push(now);
    }

    pub fn login_succeeded(&self, ip: IpAddr) {
        self.login_failures.lock().unwrap_or_else(|e| e.into_inner()).remove(&ip);
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub cfg: Arc<Config>,
    pub hub: Arc<Hub>,
    /// Segredo que o painel desktop usa para entrar sem senha.
    pub panel_secret: Arc<String>,
}

impl AppState {
    /// Prepara o diretório de dados, abre o banco e garante a sala Geral e o
    /// segredo do painel.
    pub fn open(cfg: Config) -> anyhow::Result<AppState> {
        std::fs::create_dir_all(&cfg.data_dir)?;
        std::fs::create_dir_all(cfg.data_dir.join("avatars"))?;
        let db = Db::open(&cfg.data_dir.join("botroom.db"))?;
        db.ensure_default_room(crate::now_ms())?;

        let secret_path = cfg.data_dir.join("panel.secret");
        let panel_secret = match std::fs::read_to_string(&secret_path) {
            Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
            _ => {
                let s = token::new_token();
                std::fs::write(&secret_path, &s)?;
                s
            }
        };
        Ok(AppState {
            db: Arc::new(db),
            cfg: Arc::new(cfg),
            hub: Arc::new(Hub::default()),
            panel_secret: Arc::new(panel_secret),
        })
    }
}
