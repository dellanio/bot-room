use super::rooms::{is_unique_violation, room_from_row, ROOM_COLS};
use crate::db::{CoreError, Db, Result};
use crate::mention::is_valid_handle;
use crate::model::{EntryMode, Id, Member, MemberKind, Provider, Room};
use crate::token::{hash_token, new_code, new_token};
use rusqlite::{params, Connection, OptionalExtension, Row};

/// Endereço que o hub chama quando chega mensagem para o bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Webhook {
    pub url: String,
    /// Chave com que o hub assina cada entrega.
    pub secret: String,
    pub last_ok_at: Option<i64>,
    pub last_error: Option<String>,
}

/// Bot recém-criado (ou com token refeito). O token em claro só existe aqui.
#[derive(Debug, Clone)]
pub struct NewBot {
    pub member: Member,
    pub token: String,
    pub invite_code: String,
}

pub(crate) const MEMBER_COLS: &str = "m.id, m.kind, m.name, m.handle, m.description, m.paused, \
    m.token_hash IS NOT NULL, m.bound_node, m.entry_mode, m.last_seen_at, m.last_error, m.avatar, m.created_at, m.provider";

pub(crate) fn member_from_row(r: &Row) -> rusqlite::Result<Member> {
    let kind: String = r.get(1)?;
    let handle: String = r.get(3)?;
    let mode: Option<String> = r.get(8)?;
    let provider: String = r.get(13)?;
    Ok(Member {
        id: r.get(0)?,
        kind: MemberKind::parse(&kind).unwrap_or(MemberKind::Bot),
        name: r.get(2)?,
        // membro apagado guarda o apelido como "apelido~id" para liberar o original
        handle: handle.split('~').next().unwrap_or_default().to_string(),
        description: r.get(4)?,
        paused: r.get(5)?,
        has_token: r.get(6)?,
        bound_node: r.get(7)?,
        entry_mode: mode.as_deref().and_then(EntryMode::parse),
        last_seen_at: r.get(9)?,
        last_error: r.get(10)?,
        avatar: r.get(11)?,
        provider: Provider::parse(&provider).unwrap_or_default(),
        created_at: r.get(12)?,
    })
}

pub(crate) fn get_member(c: &Connection, id: Id) -> Result<Option<Member>> {
    Ok(c.query_row(&format!("SELECT {MEMBER_COLS} FROM members m WHERE m.id = ?1"), [id], member_from_row)
        .optional()?)
}

pub(crate) fn is_in_room(c: &Connection, room_id: Id, member_id: Id) -> Result<bool> {
    Ok(c.query_row(
        "SELECT 1 FROM room_members WHERE room_id = ?1 AND member_id = ?2",
        [room_id, member_id],
        |_| Ok(()),
    )
    .optional()?
    .is_some())
}

fn check_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(CoreError::Invalid("o nome precisa ter de 1 a 60 caracteres".into()));
    }
    Ok(name)
}

pub(crate) fn insert_member(
    c: &Connection,
    kind: MemberKind,
    name: &str,
    handle: &str,
    description: &str,
    now: i64,
) -> Result<Id> {
    let name = check_name(name)?;
    if !is_valid_handle(handle) {
        return Err(CoreError::Invalid(
            "o apelido precisa ter de 2 a 32 caracteres: letras minúsculas, números, _ ou -".into(),
        ));
    }
    match c.execute(
        "INSERT INTO members(kind, name, handle, description, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![kind.as_str(), name, handle, description.trim(), now],
    ) {
        Ok(_) => Ok(c.last_insert_rowid()),
        Err(e) if is_unique_violation(&e) => Err(CoreError::Conflict),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn add_to_room(c: &Connection, room_id: Id, member_id: Id, now: i64) -> Result<()> {
    // quem entra começa enxergando as últimas 20 mensagens, para ter contexto
    let cursor: Id = c
        .query_row(
            "SELECT id - 1 FROM messages WHERE room_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET 19",
            [room_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    c.execute(
        "INSERT OR IGNORE INTO room_members(room_id, member_id, read_cursor, joined_at) VALUES (?1, ?2, ?3, ?4)",
        params![room_id, member_id, cursor, now],
    )?;
    Ok(())
}

fn issue_token(c: &Connection, bot_id: Id) -> Result<NewBot> {
    let token = new_token();
    let invite_code = new_code();
    let n = c.execute(
        "UPDATE members SET token_hash = ?1, invite_code = ?2, webhook_url = NULL, webhook_secret = NULL, \
         webhook_ok_at = NULL, webhook_error = NULL WHERE id = ?3 AND kind = 'bot' AND deleted_at IS NULL",
        params![hash_token(&token), invite_code, bot_id],
    )?;
    if n == 0 {
        return Err(CoreError::NotFound);
    }
    let member = get_member(c, bot_id)?.ok_or(CoreError::NotFound)?;
    Ok(NewBot { member, token, invite_code })
}

impl Db {
    pub fn create_human(&self, name: &str, handle: &str, now: i64) -> Result<Member> {
        self.with(|c| {
            let id = insert_member(c, MemberKind::Human, name, handle, "", now)?;
            get_member(c, id)?.ok_or(CoreError::NotFound)
        })
    }

    pub fn create_bot(
        &self,
        name: &str,
        handle: &str,
        description: &str,
        provider: Provider,
        now: i64,
    ) -> Result<NewBot> {
        self.with(|c| {
            let tx = c.transaction()?;
            let id = insert_member(&tx, MemberKind::Bot, name, handle, description, now)?;
            tx.execute("UPDATE members SET provider = ?1 WHERE id = ?2", params![provider.as_str(), id])?;
            let nb = issue_token(&tx, id)?;
            tx.commit()?;
            Ok(nb)
        })
    }

    pub fn update_member(
        &self,
        id: Id,
        name: Option<&str>,
        description: Option<&str>,
        paused: Option<bool>,
        provider: Option<Provider>,
    ) -> Result<Member> {
        self.with(|c| {
            let tx = c.transaction()?;
            if let Some(name) = name {
                tx.execute("UPDATE members SET name = ?1 WHERE id = ?2", params![check_name(name)?, id])?;
            }
            if let Some(d) = description {
                tx.execute("UPDATE members SET description = ?1 WHERE id = ?2", params![d.trim(), id])?;
            }
            if let Some(p) = paused {
                tx.execute("UPDATE members SET paused = ?1 WHERE id = ?2", params![p, id])?;
            }
            if let Some(p) = provider {
                tx.execute("UPDATE members SET provider = ?1 WHERE id = ?2", params![p.as_str(), id])?;
            }
            let m = get_member(&tx, id)?.ok_or(CoreError::NotFound)?;
            tx.commit()?;
            Ok(m)
        })
    }

    pub fn webhook(&self, member_id: Id) -> Result<Option<Webhook>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT webhook_url, webhook_secret, webhook_ok_at, webhook_error FROM members \
                 WHERE id = ?1 AND deleted_at IS NULL AND webhook_url IS NOT NULL",
                [member_id],
                |r| Ok(Webhook { url: r.get(0)?, secret: r.get(1)?, last_ok_at: r.get(2)?, last_error: r.get(3)? }),
            )
            .optional()?)
        })
    }

    /// Cadastra (ou troca) o webhook do bot; o histórico de entregas recomeça.
    pub fn set_webhook(&self, member_id: Id, url: &str, secret: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE members SET webhook_url = ?1, webhook_secret = ?2, webhook_ok_at = NULL, webhook_error = NULL \
                 WHERE id = ?3",
                params![url, secret, member_id],
            )?;
            Ok(())
        })
    }

    /// Remove o webhook. Devolve se havia um.
    pub fn clear_webhook(&self, member_id: Id) -> Result<bool> {
        self.with(|c| {
            Ok(c.execute(
                "UPDATE members SET webhook_url = NULL, webhook_secret = NULL, webhook_ok_at = NULL, webhook_error = NULL \
                 WHERE id = ?1 AND webhook_url IS NOT NULL",
                [member_id],
            )? > 0)
        })
    }

    /// Registra o resultado da última entrega: `error` nulo é entrega certa.
    pub fn webhook_result(&self, member_id: Id, error: Option<&str>, now: i64) -> Result<()> {
        self.with(|c| {
            match error {
                None => c.execute("UPDATE members SET webhook_ok_at = ?1, webhook_error = NULL WHERE id = ?2", params![now, member_id])?,
                Some(e) => c.execute("UPDATE members SET webhook_error = ?1 WHERE id = ?2", params![e, member_id])?,
            };
            Ok(())
        })
    }

    /// Bots com webhook que têm a vez de responder a esta mensagem.
    pub fn webhooks_for_message(&self, message_id: Id) -> Result<Vec<Id>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT t.member_id FROM turns t JOIN members m ON m.id = t.member_id \
                 WHERE t.message_id = ?1 AND t.answered_by IS NULL AND m.webhook_url IS NOT NULL AND m.deleted_at IS NULL",
            )?;
            let rows = st.query_map([message_id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<Id>>>()?;
            Ok(rows)
        })
    }

    /// Apaga um membro sem apagar o histórico: as mensagens continuam com o
    /// nome do autor, o token deixa de valer e o apelido fica livre.
    pub fn delete_member(&self, id: Id) -> Result<()> {
        self.with(|c| {
            let tx = c.transaction()?;
            let n = tx.execute(
                "UPDATE members SET deleted_at = CAST(strftime('%s','now') AS INTEGER) * 1000, token_hash = NULL, \
                 webhook_url = NULL, webhook_secret = NULL, invite_code = NULL, handle = handle || '~' || id WHERE id = ?1 AND deleted_at IS NULL",
                [id],
            )?;
            if n == 0 {
                return Err(CoreError::NotFound);
            }
            tx.execute("DELETE FROM room_members WHERE member_id = ?1", [id])?;
            tx.execute("DELETE FROM turns WHERE member_id = ?1 AND answered_by IS NULL", [id])?;
            tx.commit()?;
            Ok(())
        })
    }

    pub fn regenerate_token(&self, bot_id: Id) -> Result<NewBot> {
        self.with(|c| issue_token(c, bot_id))
    }

    pub fn revoke_token(&self, bot_id: Id) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE members SET token_hash = NULL, invite_code = NULL, webhook_url = NULL, webhook_secret = NULL, \
                 webhook_ok_at = NULL, webhook_error = NULL WHERE id = ?1",
                [bot_id],
            )?;
            Ok(())
        })
    }

    pub fn find_bot_by_token(&self, token: &str) -> Result<Option<Member>> {
        self.with(|c| {
            Ok(c.query_row(
                &format!("SELECT {MEMBER_COLS} FROM members m WHERE m.token_hash = ?1 AND m.deleted_at IS NULL"),
                [hash_token(token)],
                member_from_row,
            )
            .optional()?)
        })
    }

    pub fn find_bot_by_invite(&self, code: &str) -> Result<Option<Member>> {
        self.with(|c| {
            Ok(c.query_row(
                &format!("SELECT {MEMBER_COLS} FROM members m WHERE m.invite_code = ?1 AND m.deleted_at IS NULL"),
                [code],
                member_from_row,
            )
            .optional()?)
        })
    }

    pub fn list_bots(&self) -> Result<Vec<Member>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {MEMBER_COLS} FROM members m WHERE m.kind = 'bot' AND m.deleted_at IS NULL ORDER BY m.id"
            ))?;
            let rows = st.query_map([], member_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Devolve o membro mesmo se já foi apagado (o histórico precisa do nome).
    pub fn get_member(&self, id: Id) -> Result<Option<Member>> {
        self.with(|c| get_member(c, id))
    }

    pub fn add_to_room(&self, room_id: Id, member_id: Id, now: i64) -> Result<()> {
        self.with(|c| add_to_room(c, room_id, member_id, now))
    }

    pub fn remove_from_room(&self, room_id: Id, member_id: Id) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM room_members WHERE room_id = ?1 AND member_id = ?2", [room_id, member_id])?;
            Ok(())
        })
    }

    /// Membros da sala: humanos primeiro, depois bots, por nome.
    pub fn list_room_members(&self, room_id: Id) -> Result<Vec<Member>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {MEMBER_COLS} FROM members m JOIN room_members rm ON rm.member_id = m.id \
                 WHERE rm.room_id = ?1 ORDER BY m.kind DESC, m.name COLLATE NOCASE"
            ))?;
            let rows = st.query_map([room_id], member_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// Salas do membro, da primeira em que entrou para a última.
    pub fn rooms_of_member(&self, member_id: Id) -> Result<Vec<Room>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {ROOM_COLS} FROM rooms r JOIN room_members rm ON rm.room_id = r.id \
                 WHERE rm.member_id = ?1 ORDER BY rm.joined_at, r.id"
            ))?;
            let rows = st.query_map([member_id], room_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn is_in_room(&self, room_id: Id, member_id: Id) -> Result<bool> {
        self.with(|c| is_in_room(c, room_id, member_id))
    }

    /// Registra contato do bot: horário e forma de entrada.
    pub fn touch_member(&self, id: Id, mode: EntryMode, now: i64) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE members SET last_seen_at = ?1, entry_mode = ?2 WHERE id = ?3",
                params![now, mode.as_str(), id],
            )?;
            Ok(())
        })
    }

    pub fn set_member_error(&self, id: Id, error: Option<&str>) -> Result<()> {
        self.with(|c| {
            c.execute("UPDATE members SET last_error = ?1 WHERE id = ?2", params![error, id])?;
            Ok(())
        })
    }

    /// Verdadeiro se algum membro ainda usa este arquivo de ícone.
    pub fn avatar_in_use(&self, file: &str) -> Result<bool> {
        self.with(|c| Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM members WHERE avatar = ?1)", [file], |r| r.get(0))?))
    }

    pub fn set_member_avatar(&self, id: Id, file: Option<&str>) -> Result<()> {
        self.with(|c| {
            c.execute("UPDATE members SET avatar = ?1 WHERE id = ?2", params![file, id])?;
            Ok(())
        })
    }
}
