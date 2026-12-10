use super::members::{add_to_room, get_member, insert_member};
use super::rooms::ensure_default_room;
use crate::db::{CoreError, Db, Result};
use crate::model::{Id, Member, MemberKind};
use crate::token::{hash_token, new_token};
use argon2::Argon2;
use rusqlite::{params, Connection, OptionalExtension};

const SESSION_MS: i64 = 30 * 86_400_000;

fn config_get(c: &Connection, key: &str) -> Result<Option<String>> {
    Ok(c.query_row("SELECT value FROM config WHERE key = ?1", [key], |r| r.get(0)).optional()?)
}

fn config_set(c: &Connection, key: &str, value: &str) -> Result<()> {
    c.execute(
        "INSERT INTO config(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Deriva a senha com Argon2id e devolve "sal:hash" em hexadecimal.
fn hash_password(password: &str) -> Result<String> {
    let salt: [u8; 16] = rand::random();
    Ok(format!("{}:{}", hex::encode(salt), hex::encode(derive(password, &salt)?)))
}

fn derive(password: &str, salt: &[u8]) -> Result<[u8; 32]> {
    let mut out = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut out)
        .map_err(|e| CoreError::Invalid(format!("falha ao derivar a senha: {e}")))?;
    Ok(out)
}

/// Comparação que não revela, pelo tempo gasto, onde está a primeira diferença.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Db {
    /// O humano criado no assistente de primeira execução.
    pub fn owner(&self) -> Result<Option<Member>> {
        self.with(|c| match config_get(c, "owner_id")? {
            Some(id) => get_member(c, id.parse::<Id>().unwrap_or(0)),
            None => Ok(None),
        })
    }

    pub fn is_setup_done(&self) -> Result<bool> {
        self.with(|c| Ok(config_get(c, "owner_id")?.is_some()))
    }

    /// Cria o dono, define a senha do painel e o coloca na sala Geral.
    pub fn setup_owner(&self, name: &str, handle: &str, password: &str, now: i64) -> Result<Member> {
        let stored = hash_password(password)?;
        self.with(|c| {
            let tx = c.transaction()?;
            if config_get(&tx, "owner_id")?.is_some() {
                return Err(CoreError::Conflict);
            }
            let id = insert_member(&tx, MemberKind::Human, name, handle, "", now)?;
            let room = ensure_default_room(&tx, now)?;
            add_to_room(&tx, room.id, id, now)?;
            config_set(&tx, "owner_id", &id.to_string())?;
            config_set(&tx, "owner_password", &stored)?;
            let m = get_member(&tx, id)?.ok_or(CoreError::NotFound)?;
            tx.commit()?;
            Ok(m)
        })
    }

    pub fn verify_owner_password(&self, password: &str) -> Result<bool> {
        let Some(stored) = self.config_get("owner_password")? else { return Ok(false) };
        let Some((salt, hash)) = stored.split_once(':') else { return Ok(false) };
        let (Ok(salt), Ok(hash)) = (hex::decode(salt), hex::decode(hash)) else { return Ok(false) };
        Ok(constant_time_eq(&derive(password, &salt)?, &hash))
    }

    /// Troca a senha do painel e encerra as outras sessões: só continua dentro
    /// quem pediu a troca (`keep_session` é o token em claro dessa sessão).
    pub fn set_owner_password(&self, password: &str, keep_session: &str) -> Result<()> {
        let stored = hash_password(password)?;
        self.with(|c| {
            let tx = c.transaction()?;
            config_set(&tx, "owner_password", &stored)?;
            tx.execute("DELETE FROM sessions WHERE token_hash <> ?1", [hash_token(keep_session)])?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Cria uma sessão do painel, válida por 30 dias. Devolve o token em claro.
    pub fn create_session(&self, now: i64) -> Result<String> {
        let token = new_token();
        self.with(|c| {
            c.execute("DELETE FROM sessions WHERE expires_at < ?1", [now])?;
            c.execute(
                "INSERT INTO sessions(token_hash, created_at, expires_at) VALUES (?1, ?2, ?3)",
                params![hash_token(&token), now, now + SESSION_MS],
            )?;
            Ok(())
        })?;
        Ok(token)
    }

    pub fn verify_session(&self, token: &str, now: i64) -> Result<bool> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT 1 FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
                params![hash_token(token), now],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
        })
    }

    pub fn delete_session(&self, token: &str) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM sessions WHERE token_hash = ?1", [hash_token(token)])?;
            Ok(())
        })
    }

    pub fn config_get(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| config_get(c, key))
    }

    pub fn config_set(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| config_set(c, key, value))
    }
}
