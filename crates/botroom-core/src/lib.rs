//! Domínio do BotRoom: tipos, regras da sala e persistência em SQLite.
pub mod db;
pub mod mention;
pub mod model;
pub mod rules;
pub mod store;
pub mod token;

pub use db::{CoreError, Db, Result};
pub use model::*;
pub use rules::{PendingTurn, Rejection};
pub use store::{Budget, ChainBudget, Event, NewBot, Webhook, PostError, RateBudget, RetractError};
