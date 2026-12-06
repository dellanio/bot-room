use crate::db::{CoreError, Db, Result};
use crate::model::{Id, Room, RoomSettings};
use rusqlite::{params, Connection, OptionalExtension, Row};

pub(crate) const ROOM_COLS: &str = "r.id, r.slug, r.name, r.settings, r.paused, r.created_at";

pub(crate) fn room_from_row(r: &Row) -> rusqlite::Result<Room> {
    let settings: String = r.get(3)?;
    Ok(Room {
        id: r.get(0)?,
        slug: r.get(1)?,
        name: r.get(2)?,
        settings: serde_json::from_str(&settings).unwrap_or_default(),
        paused: r.get(4)?,
        created_at: r.get(5)?,
    })
}

pub(crate) fn get_room(c: &Connection, id: Id) -> Result<Option<Room>> {
    Ok(c.query_row(&format!("SELECT {ROOM_COLS} FROM rooms r WHERE r.id = ?1"), [id], room_from_row)
        .optional()?)
}

pub(crate) fn is_unique_violation(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation)
}

fn insert_room(c: &Connection, slug: &str, name: &str, now: i64) -> Result<Room> {
    let name = name.trim();
    if name.is_empty() || slug.is_empty() || name.chars().count() > 60 {
        return Err(CoreError::Invalid("o nome da sala precisa ter de 1 a 60 caracteres".into()));
    }
    let settings = serde_json::to_string(&RoomSettings::default())?;
    match c.execute(
        "INSERT INTO rooms(slug, name, settings, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![slug, name, settings, now],
    ) {
        Ok(_) => get_room(c, c.last_insert_rowid())?.ok_or(CoreError::NotFound),
        Err(e) if is_unique_violation(&e) => Err(CoreError::Conflict),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn ensure_default_room(c: &Connection, now: i64) -> Result<Room> {
    let existing = c
        .query_row(&format!("SELECT {ROOM_COLS} FROM rooms r WHERE r.slug = 'geral'"), [], room_from_row)
        .optional()?;
    match existing {
        Some(r) => Ok(r),
        None => insert_room(c, "geral", "Geral", now),
    }
}

impl Db {
    pub fn create_room(&self, slug: &str, name: &str, now: i64) -> Result<Room> {
        self.with(|c| insert_room(c, slug, name, now))
    }

    /// A sala "Geral", criada na primeira vez.
    pub fn ensure_default_room(&self, now: i64) -> Result<Room> {
        self.with(|c| ensure_default_room(c, now))
    }

    pub fn list_rooms(&self) -> Result<Vec<Room>> {
        self.with(|c| {
            let mut st = c.prepare(&format!("SELECT {ROOM_COLS} FROM rooms r ORDER BY r.id"))?;
            let rows = st.query_map([], room_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })
    }

    pub fn get_room(&self, id: Id) -> Result<Option<Room>> {
        self.with(|c| get_room(c, id))
    }

    pub fn get_room_by_slug(&self, slug: &str) -> Result<Option<Room>> {
        self.with(|c| {
            Ok(c.query_row(&format!("SELECT {ROOM_COLS} FROM rooms r WHERE r.slug = ?1"), [slug], room_from_row)
                .optional()?)
        })
    }

    pub fn update_room(
        &self,
        id: Id,
        name: Option<&str>,
        settings: Option<&RoomSettings>,
        paused: Option<bool>,
    ) -> Result<Room> {
        self.with(|c| {
            let tx = c.transaction()?;
            if let Some(name) = name {
                let name = name.trim();
                if name.is_empty() || name.chars().count() > 60 {
                    return Err(CoreError::Invalid("o nome da sala precisa ter de 1 a 60 caracteres".into()));
                }
                tx.execute("UPDATE rooms SET name = ?1 WHERE id = ?2", params![name, id])?;
            }
            if let Some(s) = settings {
                tx.execute(
                    "UPDATE rooms SET settings = ?1 WHERE id = ?2",
                    params![serde_json::to_string(s)?, id],
                )?;
            }
            if let Some(p) = paused {
                tx.execute("UPDATE rooms SET paused = ?1 WHERE id = ?2", params![p, id])?;
            }
            let room = get_room(&tx, id)?.ok_or(CoreError::NotFound)?;
            tx.commit()?;
            Ok(room)
        })
    }
}
