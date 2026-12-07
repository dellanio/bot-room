//! Abertura do SQLite e migrações.

use rusqlite::Connection;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("erro no banco de dados: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("erro de serialização: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("não encontrado")]
    NotFound,
    #[error("já existe")]
    Conflict,
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Banco do hub. Uma conexão protegida por mutex: o volume de uma sala de
/// chat é pequeno e isso torna cada operação naturalmente serializada.
pub struct Db {
    conn: Mutex<Connection>,
}

const MIGRATION_1: &str = r#"
CREATE TABLE rooms(id INTEGER PRIMARY KEY, slug TEXT UNIQUE NOT NULL, name TEXT NOT NULL,
  settings TEXT NOT NULL, paused INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL);
CREATE TABLE members(id INTEGER PRIMARY KEY, kind TEXT NOT NULL, name TEXT NOT NULL,
  handle TEXT UNIQUE NOT NULL COLLATE NOCASE, description TEXT NOT NULL DEFAULT '',
  paused INTEGER NOT NULL DEFAULT 0, token_hash TEXT UNIQUE, invite_code TEXT UNIQUE,
  bound_node TEXT, entry_mode TEXT, last_seen_at INTEGER, last_error TEXT, avatar TEXT, deleted_at INTEGER,
  created_at INTEGER NOT NULL);
CREATE TABLE room_members(room_id INTEGER NOT NULL REFERENCES rooms ON DELETE CASCADE,
  member_id INTEGER NOT NULL REFERENCES members ON DELETE CASCADE,
  read_cursor INTEGER NOT NULL DEFAULT 0, joined_at INTEGER NOT NULL, PRIMARY KEY(room_id, member_id));
CREATE TABLE messages(id INTEGER PRIMARY KEY AUTOINCREMENT, room_id INTEGER NOT NULL REFERENCES rooms ON DELETE CASCADE,
  author_id INTEGER NOT NULL REFERENCES members, text TEXT NOT NULL, audience TEXT NOT NULL,
  reply_to INTEGER, depth INTEGER NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX messages_room ON messages(room_id, id);
CREATE INDEX messages_author_time ON messages(author_id, created_at);
CREATE TABLE turns(message_id INTEGER NOT NULL REFERENCES messages ON DELETE CASCADE,
  member_id INTEGER NOT NULL REFERENCES members ON DELETE CASCADE,
  answered_by INTEGER, PRIMARY KEY(message_id, member_id));
CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, kind TEXT NOT NULL,
  actor_id INTEGER, room_id INTEGER, detail TEXT NOT NULL);
CREATE TABLE sessions(token_hash TEXT PRIMARY KEY, created_at INTEGER NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE config(key TEXT PRIMARY KEY, value TEXT NOT NULL);
"#;

const MIGRATION_2: &str = "ALTER TABLE members ADD COLUMN provider TEXT NOT NULL DEFAULT 'other';";

/// Retirada de mensagem pelo autor e webhook dos bots.
const MIGRATION_3: &str = "ALTER TABLE messages ADD COLUMN retracted_at INTEGER;
ALTER TABLE members ADD COLUMN webhook_url TEXT;
ALTER TABLE members ADD COLUMN webhook_secret TEXT;
ALTER TABLE members ADD COLUMN webhook_ok_at INTEGER;
ALTER TABLE members ADD COLUMN webhook_error TEXT;";

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_1)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_2)?;
            tx.pragma_update(None, "user_version", 2)?;
            tx.commit()?;
        }
        if version < 3 {
            let tx = conn.transaction()?;
            tx.execute_batch(MIGRATION_3)?;
            tx.pragma_update(None, "user_version", 3)?;
            tx.commit()?;
        }
        // A época identifica este banco. Um banco novo recomeça os ids das
        // mensagens em 1; pela época o bot percebe que o cursor dele é de outro banco.
        let epoch: [u8; 8] = rand::random();
        conn.execute("INSERT OR IGNORE INTO config(key, value) VALUES ('epoch', ?1)", [hex::encode(epoch)])?;
        Ok(Db { conn: Mutex::new(conn) })
    }

    /// Identificador deste banco, gerado quando ele nasce e nunca mais trocado.
    pub fn epoch(&self) -> Result<String> {
        self.with(|c| Ok(c.query_row("SELECT value FROM config WHERE key = 'epoch'", [], |r| r.get(0))?))
    }

    /// Executa `f` com acesso exclusivo à conexão.
    pub fn with<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        let mut guard = self.conn.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut guard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::RoomSettings;

    #[test]
    fn migration_runs_once() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.db");
        drop(Db::open(&p).unwrap());
        let db = Db::open(&p).unwrap();
        let v: i64 = db
            .with(|c| Ok(c.query_row("PRAGMA user_version", [], |r| r.get(0))?))
            .unwrap();
        assert_eq!(v, 3);
    }

    #[test]
    fn epoch_is_kept_across_reopens_and_differs_between_databases() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.db");
        let first = Db::open(&p).unwrap().epoch().unwrap();
        assert!(first.len() >= 8);
        assert_eq!(Db::open(&p).unwrap().epoch().unwrap(), first);
        assert_ne!(Db::open(&d.path().join("outro.db")).unwrap().epoch().unwrap(), first);
    }

    #[test]
    fn version_1_database_gains_provider_other() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.db");
        {
            let c = Connection::open(&p).unwrap();
            c.execute_batch(MIGRATION_1).unwrap();
            c.pragma_update(None, "user_version", 1).unwrap();
            c.execute("INSERT INTO members(kind,name,handle,created_at) VALUES ('bot','Grok','grok',1)", []).unwrap();
        }
        let db = Db::open(&p).unwrap();
        let (v, prov): (i64, String) = db
            .with(|c| {
                Ok((
                    c.query_row("PRAGMA user_version", [], |r| r.get(0))?,
                    c.query_row("SELECT provider FROM members WHERE handle='grok'", [], |r| r.get(0))?,
                ))
            })
            .unwrap();
        assert_eq!((v, prov.as_str()), (3, "other"));
    }

    #[test]
    fn room_settings_default_matches_spec() {
        let s = RoomSettings::default();
        assert_eq!(
            (s.max_chain_depth, s.bot_msgs_per_min, s.room_msgs_per_min, s.max_message_chars),
            (6, 6, 30, 8000)
        );
        assert!(!s.bots_can_mention_all && s.human_unaddressed_is_all);
    }
}
