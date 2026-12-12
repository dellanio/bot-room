use super::events::log_event;
use super::members::{get_member, is_in_room};
use super::rooms::get_room;
use crate::db::{CoreError, Db, Result};
use crate::mention::parse_mentions;
use crate::model::{Audience, Id, MemberKind, Message};
use crate::rules::{evaluate, PendingTurn, PostInput, Rejection};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::Serialize;
use serde_json::json;

/// Por que uma publicação não aconteceu.
#[derive(Debug)]
pub enum PostError {
    /// O autor não é membro da sala (ou a sala não existe).
    NotInRoom,
    /// Uma regra da sala recusou a mensagem.
    Rejected(Rejection),
    Core(CoreError),
}

impl From<CoreError> for PostError {
    fn from(e: CoreError) -> Self {
        PostError::Core(e)
    }
}

impl From<rusqlite::Error> for PostError {
    fn from(e: rusqlite::Error) -> Self {
        PostError::Core(e.into())
    }
}

const MSG_COLS: &str = "id, room_id, author_id, text, audience, reply_to, depth, created_at, retracted_at";
const WINDOW_MS: i64 = 60_000;
const MAX_THREAD: usize = 200;

fn message_from_row(r: &Row) -> rusqlite::Result<Message> {
    let audience: String = r.get(4)?;
    Ok(Message {
        id: r.get(0)?,
        room_id: r.get(1)?,
        author_id: r.get(2)?,
        text: r.get(3)?,
        audience: serde_json::from_str(&audience).unwrap_or(Audience::Nobody),
        reply_to: r.get(5)?,
        depth: r.get(6)?,
        created_at: r.get(7)?,
        retracted_at: r.get(8)?,
    })
}

fn pending_turns(c: &Connection, room_id: Id, member_id: Id) -> Result<Vec<PendingTurn>> {
    let mut st = c.prepare(
        "SELECT t.message_id, m.depth FROM turns t JOIN messages m ON m.id = t.message_id \
         WHERE t.member_id = ?1 AND m.room_id = ?2 AND t.answered_by IS NULL ORDER BY m.id",
    )?;
    let rows = st
        .query_map([member_id, room_id], |r| Ok(PendingTurn { message_id: r.get(0)?, depth: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Quantas mensagens ainda cabem numa janela de um minuto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RateBudget {
    pub left: u32,
    pub limit: u32,
    /// Segundos até a mensagem mais antiga da janela sair dela (0 se a janela está vazia).
    pub resets_in_s: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChainBudget {
    /// Profundidade que a resposta do bot teria; nulo quando nada espera resposta dele
    /// (o que ele publicar é mensagem nova, de profundidade 0).
    pub reply_depth: Option<u32>,
    pub limit: u32,
}

/// O que um bot ainda pode gastar numa sala, para ele decidir antes de falar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Budget {
    pub can_post: bool,
    /// Código da recusa que uma publicação receberia agora; nulo se passaria.
    pub blocked_by: Option<&'static str>,
    pub chain: ChainBudget,
    pub you: RateBudget,
    pub room: RateBudget,
}

/// Mensagens de bots na janela: (quantas, instante da mais antiga).
fn window(c: &Connection, room_id: Id, author: Option<Id>, now: i64) -> Result<(u32, Option<i64>)> {
    Ok(c.query_row(
        "SELECT COUNT(*), MIN(m.created_at) FROM messages m JOIN members a ON a.id = m.author_id \
         WHERE m.room_id = ?1 AND m.created_at > ?2 AND a.kind = 'bot' AND (?3 IS NULL OR m.author_id = ?3)",
        params![room_id, now - WINDOW_MS, author],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

fn rate_budget(limit: u32, (used, oldest): (u32, Option<i64>), now: i64) -> RateBudget {
    let ms = oldest.map(|t| (t + WINDOW_MS - now).max(0)).unwrap_or(0);
    RateBudget { left: limit.saturating_sub(used), limit, resets_in_s: ((ms + 999) / 1000) as u64 }
}

/// Por que uma retirada não aconteceu.
#[derive(Debug)]
pub enum RetractError {
    NotFound,
    /// A mensagem é de outro membro.
    NotYours,
    /// Passou do prazo para retirar.
    WindowClosed,
    Core(CoreError),
}

impl From<CoreError> for RetractError {
    fn from(e: CoreError) -> Self {
        RetractError::Core(e)
    }
}

impl From<rusqlite::Error> for RetractError {
    fn from(e: rusqlite::Error) -> Self {
        RetractError::Core(e.into())
    }
}

/// Minúsculas e sem acentos do português, para a busca não depender deles.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

fn retract(c: &mut Connection, id: Id, member_id: Id, now: i64, window_ms: i64) -> std::result::Result<Message, RetractError> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let msg = tx
        .query_row(&format!("SELECT {MSG_COLS} FROM messages WHERE id = ?1"), [id], message_from_row)
        .optional()?
        .ok_or(RetractError::NotFound)?;
    if msg.author_id != member_id {
        return Err(RetractError::NotYours);
    }
    if msg.retracted_at.is_some() {
        return Ok(msg);
    }
    if now - msg.created_at > window_ms {
        return Err(RetractError::WindowClosed);
    }
    tx.execute("UPDATE messages SET text = '', retracted_at = ?1 WHERE id = ?2", params![now, id])?;
    // ninguém mais deve responder a uma mensagem que foi retirada
    tx.execute("UPDATE turns SET answered_by = 0 WHERE message_id = ?1 AND answered_by IS NULL", [id])?;
    // o dono continua podendo ver o que foi dito
    log_event(&tx, "message_retracted", Some(member_id), Some(msg.room_id), json!({ "message_id": id, "text": msg.text }), now)?;
    tx.commit()?;
    Ok(Message { text: String::new(), retracted_at: Some(now), ..msg })
}

fn excerpt(text: &str) -> String {
    text.chars().take(200).collect()
}

fn post(
    c: &mut Connection,
    room_id: Id,
    author_id: Id,
    text: &str,
    reply_to: Option<Id>,
    now: i64,
) -> std::result::Result<Message, PostError> {
    // IMMEDIATE: a leitura das vezes pendentes e a gravação da resposta
    // acontecem sob o mesmo bloqueio, então duas respostas simultâneas não
    // consomem a mesma vez.
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let room = get_room(&tx, room_id)?.ok_or(PostError::NotInRoom)?;
    let author = get_member(&tx, author_id)?.ok_or(PostError::NotInRoom)?;
    if !is_in_room(&tx, room_id, author_id)? {
        return Err(PostError::NotInRoom);
    }

    // membros da sala: (id, apelido, é bot)
    let roster: Vec<(Id, String, bool)> = {
        let mut st = tx.prepare(
            "SELECT m.id, m.handle, m.kind = 'bot' FROM members m JOIN room_members rm ON rm.member_id = m.id \
             WHERE rm.room_id = ?1",
        )?;
        let rows = st
            .query_map([room_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };
    let mentions = parse_mentions(text);
    let mentioned: Vec<Id> = mentions
        .handles
        .iter()
        .filter_map(|h| roster.iter().find(|(_, handle, _)| handle.eq_ignore_ascii_case(h)).map(|(id, _, _)| *id))
        .collect();

    let pending = pending_turns(&tx, room_id, author_id)?;
    let since = now - WINDOW_MS;
    let author_msgs: u32 = tx.query_row(
        "SELECT COUNT(*) FROM messages WHERE room_id = ?1 AND author_id = ?2 AND created_at > ?3",
        params![room_id, author_id, since],
        |r| r.get(0),
    )?;
    let room_bot_msgs: u32 = tx.query_row(
        "SELECT COUNT(*) FROM messages m JOIN members a ON a.id = m.author_id \
         WHERE m.room_id = ?1 AND a.kind = 'bot' AND m.created_at > ?2",
        params![room_id, since],
        |r| r.get(0),
    )?;
    // resposta a uma mensagem que não existe nesta sala é ignorada: vira mensagem nova
    let reply_depth: Option<u32> = match reply_to {
        Some(id) => tx
            .query_row("SELECT depth FROM messages WHERE id = ?1 AND room_id = ?2", [id, room_id], |r| r.get(0))
            .optional()?,
        None => None,
    };
    let reply_to = reply_to.filter(|_| reply_depth.is_some());

    let verdict = evaluate(&PostInput {
        settings: &room.settings,
        room_paused: room.paused,
        author: &author,
        text,
        mention_all: mentions.all,
        mentioned: &mentioned,
        reply_to,
        reply_depth,
        pending: &pending,
        author_msgs_last_min: author_msgs,
        room_bot_msgs_last_min: room_bot_msgs,
    });

    let accepted = match verdict {
        Ok(a) => a,
        Err(rej) => {
            log_event(
                &tx,
                "message_rejected",
                Some(author_id),
                Some(room_id),
                json!({ "code": rej.code(), "excerpt": excerpt(text) }),
                now,
            )?;
            if let Rejection::ChainTooDeep { limit } = rej {
                log_event(&tx, "chain_stopped", Some(author_id), Some(room_id), json!({ "limit": limit }), now)?;
                // As vezes deste bot que já estão no limite nunca poderão ser
                // respondidas. Se ficassem pendentes, um bot que responde sem
                // `reply_to` cairia nelas para sempre, mesmo depois de o dono falar.
                tx.execute(
                    "UPDATE turns SET answered_by = 0 WHERE member_id = ?1 AND answered_by IS NULL AND message_id IN \
                     (SELECT id FROM messages WHERE room_id = ?2 AND depth >= ?3)",
                    params![author_id, room_id, limit],
                )?;
            }
            tx.commit()?;
            return Err(PostError::Rejected(rej));
        }
    };

    tx.execute(
        "INSERT INTO messages(room_id, author_id, text, audience, reply_to, depth, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            room_id,
            author_id,
            text,
            serde_json::to_string(&accepted.audience).map_err(CoreError::from)?,
            accepted.reply_to,
            accepted.depth,
            now
        ],
    )?;
    let id = tx.last_insert_rowid();

    if author.kind == MemberKind::Bot {
        if let Some(answered) = accepted.reply_to {
            tx.execute(
                "UPDATE turns SET answered_by = ?1 WHERE message_id = ?2 AND member_id = ?3",
                params![id, answered, author_id],
            )?;
        }
    }
    // só bots recebem vez: humano fala quando quer
    let addressed = |mid: &Id| match &accepted.audience {
        Audience::All => true,
        Audience::Members(ids) => ids.contains(mid),
        Audience::Nobody => false,
    };
    for (mid, _, is_bot) in &roster {
        if *is_bot && *mid != author_id && addressed(mid) {
            tx.execute("INSERT INTO turns(message_id, member_id) VALUES (?1, ?2)", [id, *mid])?;
        }
    }
    log_event(&tx, "message_accepted", Some(author_id), Some(room_id), json!({ "message_id": id }), now)?;
    tx.commit()?;

    Ok(Message {
        id,
        room_id,
        author_id,
        text: text.to_string(),
        audience: accepted.audience,
        reply_to: accepted.reply_to,
        depth: accepted.depth,
        created_at: now,
        retracted_at: None,
    })
}

impl Db {
    /// Publica uma mensagem aplicando as regras da sala. Aceita ou recusada,
    /// a tentativa fica no log de auditoria.
    pub fn post_message(
        &self,
        room_id: Id,
        author_id: Id,
        text: &str,
        reply_to: Option<Id>,
        now: i64,
    ) -> std::result::Result<Message, PostError> {
        let mut out = None;
        let locked = self.with(|c| {
            out = Some(post(c, room_id, author_id, text, reply_to, now));
            Ok(())
        });
        match (locked, out) {
            (Ok(()), Some(res)) => res,
            (Err(e), _) => Err(PostError::Core(e)),
            (Ok(()), None) => Err(PostError::Core(CoreError::Invalid("publicação não executada".into()))),
        }
    }

    /// Mensagens com id maior que `after`, em ordem crescente.
    pub fn messages_after(&self, room_id: Id, after: Id, limit: u32) -> Result<Vec<Message>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {MSG_COLS} FROM messages WHERE room_id = ?1 AND id > ?2 ORDER BY id LIMIT ?3"
            ))?;
            let rows = st
                .query_map(params![room_id, after, limit], message_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    /// As `limit` mensagens mais recentes anteriores a `before`, em ordem crescente.
    pub fn messages_before(&self, room_id: Id, before: Option<Id>, limit: u32) -> Result<Vec<Message>> {
        self.with(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {MSG_COLS} FROM messages WHERE room_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT ?3"
            ))?;
            let mut rows = st
                .query_map(params![room_id, before.unwrap_or(i64::MAX), limit], message_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows.reverse();
            Ok(rows)
        })
    }

    /// O autor retira a própria mensagem, dentro do prazo. O texto sai da
    /// sala e fica só na auditoria; repetir a retirada não é erro.
    pub fn retract_message(&self, id: Id, member_id: Id, now: i64, window_ms: i64) -> std::result::Result<Message, RetractError> {
        let mut out = None;
        let locked = self.with(|c| {
            out = Some(retract(c, id, member_id, now, window_ms));
            Ok(())
        });
        match (locked, out) {
            (Ok(()), Some(res)) => res,
            (Err(e), _) => Err(RetractError::Core(e)),
            (Ok(()), None) => Err(RetractError::Core(CoreError::Invalid("retirada não executada".into()))),
        }
    }

    /// As `limit` mensagens mais recentes da sala, anteriores a `before`, cujo
    /// texto contém `query` (sem diferenciar maiúsculas nem acentos), em ordem
    /// crescente. `author` restringe a um autor. Mensagens retiradas ficam de fora.
    pub fn search_messages(&self, room_id: Id, query: &str, author: Option<Id>, before: Option<Id>, limit: u32) -> Result<Vec<Message>> {
        let needle = fold(query);
        self.with(|c| {
            // O volume de uma sala é pequeno: comparar em Rust dá a busca sem
            // acentos que o LIKE do SQLite não dá.
            let mut st = c.prepare(&format!(
                "SELECT {MSG_COLS} FROM messages WHERE room_id = ?1 AND id < ?2 AND retracted_at IS NULL \
                 AND (?3 IS NULL OR author_id = ?3) ORDER BY id DESC"
            ))?;
            let mut rows = st.query(params![room_id, before.unwrap_or(i64::MAX), author])?;
            let mut found = Vec::new();
            while let Some(r) = rows.next()? {
                let m = message_from_row(r)?;
                if fold(&m.text).contains(&needle) {
                    found.push(m);
                    if found.len() as u32 >= limit {
                        break;
                    }
                }
            }
            found.reverse();
            Ok(found)
        })
    }

    /// Id da última mensagem da sala (0 se a sala está vazia).
    pub fn last_message_id(&self, room_id: Id) -> Result<Id> {
        self.with(|c| {
            Ok(c.query_row("SELECT COALESCE(MAX(id), 0) FROM messages WHERE room_id = ?1", [room_id], |r| r.get(0))?)
        })
    }

    pub fn get_message(&self, id: Id) -> Result<Option<Message>> {
        self.with(|c| {
            Ok(c.query_row(&format!("SELECT {MSG_COLS} FROM messages WHERE id = ?1"), [id], message_from_row)
                .optional()?)
        })
    }

    /// A cadeia de respostas que termina em `id`, da mensagem que a iniciou
    /// até ela, em ordem crescente. Vazia se a mensagem não existe.
    pub fn thread_of(&self, id: Id) -> Result<Vec<Message>> {
        self.with(|c| {
            let mut st = c.prepare(&format!("SELECT {MSG_COLS} FROM messages WHERE id = ?1"))?;
            let mut chain: Vec<Message> = Vec::new();
            let mut next = Some(id);
            while let Some(cur) = next {
                // uma resposta sempre aponta para uma mensagem mais antiga; o limite é só precaução
                if chain.len() >= MAX_THREAD || chain.last().is_some_and(|m| cur >= m.id) {
                    break;
                }
                let Some(m) = st.query_row([cur], message_from_row).optional()? else { break };
                next = m.reply_to;
                chain.push(m);
            }
            chain.reverse();
            Ok(chain)
        })
    }

    /// O que o bot ainda pode gastar na sala neste instante. Segue a mesma
    /// ordem de verificação de [`evaluate`].
    pub fn post_budget(&self, room_id: Id, member_id: Id, now: i64) -> Result<Budget> {
        self.with(|c| {
            let room = get_room(c, room_id)?.ok_or(CoreError::NotFound)?;
            let bot = get_member(c, member_id)?.ok_or(CoreError::NotFound)?;
            let s = &room.settings;
            let reply_depth = pending_turns(c, room_id, member_id)?.iter().map(|t| t.depth + 1).min();
            let you = rate_budget(s.bot_msgs_per_min, window(c, room_id, Some(member_id), now)?, now);
            let all = rate_budget(s.room_msgs_per_min, window(c, room_id, None, now)?, now);
            let blocked_by = if bot.paused {
                Some("bot_paused")
            } else if room.paused {
                Some("room_paused")
            } else {
                match reply_depth {
                    Some(d) if d > s.max_chain_depth => Some("chain_too_deep"),
                    _ if you.left == 0 => Some("rate_limited_bot"),
                    _ if all.left == 0 => Some("rate_limited_room"),
                    _ => None,
                }
            };
            Ok(Budget {
                can_post: blocked_by.is_none(),
                blocked_by,
                chain: ChainBudget { reply_depth, limit: s.max_chain_depth },
                you,
                room: all,
            })
        })
    }

    /// Mensagens endereçadas ao membro que ele ainda não respondeu.
    pub fn pending_turns(&self, room_id: Id, member_id: Id) -> Result<Vec<PendingTurn>> {
        self.with(|c| pending_turns(c, room_id, member_id))
    }

    /// Mensagens de todas as salas do membro que ainda esperam resposta dele,
    /// da mais antiga para a mais nova. Uma sala de que ele saiu não entra.
    /// Havendo mais do que `limit`, ficam as mais novas: uma pendência antiga
    /// que o bot nunca vai responder não esconde a que acabou de chegar.
    pub fn pending_messages(&self, member_id: Id, limit: u32) -> Result<Vec<Message>> {
        self.with(|c| {
            let cols = MSG_COLS.split(", ").map(|col| format!("m.{col}")).collect::<Vec<_>>().join(", ");
            let mut st = c.prepare(&format!(
                "SELECT {cols} FROM turns t JOIN messages m ON m.id = t.message_id \
                 JOIN room_members rm ON rm.room_id = m.room_id AND rm.member_id = t.member_id \
                 WHERE t.member_id = ?1 AND t.answered_by IS NULL AND m.retracted_at IS NULL \
                 ORDER BY m.id DESC LIMIT ?2"
            ))?;
            let mut rows = st.query_map(params![member_id, limit], message_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
            rows.reverse();
            Ok(rows)
        })
    }

    /// Quantas mensagens esperam resposta do membro, sem o corte de `pending_messages`.
    pub fn pending_total(&self, member_id: Id) -> Result<u32> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM turns t JOIN messages m ON m.id = t.message_id \
                 JOIN room_members rm ON rm.room_id = m.room_id AND rm.member_id = t.member_id \
                 WHERE t.member_id = ?1 AND t.answered_by IS NULL AND m.retracted_at IS NULL",
                [member_id],
                |r| r.get(0),
            )?)
        })
    }

    /// Quantas mensagens de outros membros chegaram à sala depois do ponto de
    /// leitura do membro. Mensagens retiradas não contam.
    pub fn unread_count(&self, room_id: Id, member_id: Id) -> Result<u32> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM messages m JOIN room_members rm ON rm.room_id = m.room_id AND rm.member_id = ?2 \
                 WHERE m.room_id = ?1 AND m.id > rm.read_cursor AND m.author_id <> ?2 AND m.retracted_at IS NULL",
                [room_id, member_id],
                |r| r.get(0),
            )?)
        })
    }

    pub fn read_cursor(&self, room_id: Id, member_id: Id) -> Result<Id> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT read_cursor FROM room_members WHERE room_id = ?1 AND member_id = ?2",
                [room_id, member_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
        })
    }

    /// Avança o cursor de leitura. Nunca volta atrás.
    pub fn set_read_cursor(&self, room_id: Id, member_id: Id, cursor: Id) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE room_members SET read_cursor = MAX(read_cursor, ?1) WHERE room_id = ?2 AND member_id = ?3",
                [cursor, room_id, member_id],
            )?;
            Ok(())
        })
    }

    /// Recomeça a leitura do início. Só para um cursor que aponta além da
    /// última mensagem da sala, o que nenhuma leitura válida produz.
    pub fn reset_read_cursor(&self, room_id: Id, member_id: Id) -> Result<()> {
        self.with(|c| {
            c.execute(
                "UPDATE room_members SET read_cursor = 0 WHERE room_id = ?1 AND member_id = ?2",
                [room_id, member_id],
            )?;
            Ok(())
        })
    }

    /// Milissegundos até a mensagem mais antiga da janela de um minuto sair
    /// dela. `author` nulo considera todos os bots da sala.
    pub fn rate_window_reset_ms(&self, room_id: Id, author: Option<Id>, now: i64) -> Result<i64> {
        self.with(|c| {
            let oldest: Option<i64> = c.query_row(
                "SELECT MIN(m.created_at) FROM messages m JOIN members a ON a.id = m.author_id \
                 WHERE m.room_id = ?1 AND m.created_at > ?2 AND a.kind = 'bot' AND (?3 IS NULL OR m.author_id = ?3)",
                params![room_id, now - WINDOW_MS, author],
                |r| r.get(0),
            )?;
            Ok(oldest.map(|t| (t + WINDOW_MS - now).max(0)).unwrap_or(0))
        })
    }
}
