//! Domínio do BotRoom: tipos, regras da sala e persistência em SQLite.
pub mod db;
pub mod mention;
pub mod model;
pub mod rules;
pub mod token;

pub use db::{CoreError, Db, Result};
pub use model::*;
