use crate::db::{Db, Result};
use crate::model::Id;
use rusqlite::{params, Connection};
use serde::Serialize;

/// Linha do log de auditoria. Só inserção: nada aqui é alterado ou apagado.
#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: Id,
    pub at: i64,
    pub kind: String,
    pub actor_id: Option<Id>,
    pub room_id: Option<Id>,
    pub detail: serde_json::Value,
}

pub(crate) fn log_event(
    c: &Connection,
    kind: &str,
    actor_id: Option<Id>,
    room_id: Option<Id>,
    detail: serde_json::Value,
    now: i64,
) -> Result<Id> {
    c.execute(
        "INSERT INTO events(at, kind, actor_id, room_id, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![now, kind, actor_id, room_id, detail.to_string()],
    )?;
    Ok(c.last_insert_rowid())
}

impl Db {
    pub fn log_event(
        &self,
        kind: &str,
        actor_id: Option<Id>,
        room_id: Option<Id>,
        detail: serde_json::Value,
        now: i64,
    ) -> Result<Id> {
        self.with(|c| log_event(c, kind, actor_id, room_id, detail, now))
    }

    /// Eventos mais recentes primeiro. `kind` filtra por tipo.
    pub fn list_events_filtered(&self, before: Option<Id>, limit: u32, kind: Option<&str>) -> Result<Vec<Event>> {
        self.with(|c| {
            let mut st = c.prepare(
                "SELECT id, at, kind, actor_id, room_id, detail FROM events \
                 WHERE id < ?1 AND (?3 IS NULL OR kind = ?3) ORDER BY id DESC LIMIT ?2",
            )?;
            let rows = st
                .query_map(params![before.unwrap_or(i64::MAX), limit, kind], |r| {
                    let detail: String = r.get(5)?;
                    Ok(Event {
                        id: r.get(0)?,
                        at: r.get(1)?,
                        kind: r.get(2)?,
                        actor_id: r.get(3)?,
                        room_id: r.get(4)?,
                        detail: serde_json::from_str(&detail).unwrap_or(serde_json::Value::Null),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn list_events(&self, before: Option<Id>, limit: u32) -> Result<Vec<Event>> {
        self.list_events_filtered(before, limit, None)
    }
}
