//! `hub.json`: o que o painel desktop precisa saber para achar o hub.
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE_NAME: &str = "hub.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubFile {
    /// Porta em que o hub está (ou vai estar) escutando.
    pub port: u16,
}

impl HubFile {
    /// Lê o arquivo; ausente ou ilegível devolve `None`.
    pub fn load(data_dir: &Path) -> Option<HubFile> {
        let text = std::fs::read_to_string(data_dir.join(FILE_NAME)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        std::fs::write(data_dir.join(FILE_NAME), serde_json::to_string(self).map_err(std::io::Error::other)?)
    }
}
