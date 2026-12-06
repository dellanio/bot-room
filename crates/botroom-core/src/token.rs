//! Geração e hash de tokens de bot, códigos de convite e de sessão.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};

/// Token de bot: "br_" + 32 bytes aleatórios em base64url.
pub fn new_token() -> String {
    let bytes: [u8; 32] = rand::random();
    format!("br_{}", URL_SAFE_NO_PAD.encode(bytes))
}

/// Código curto (16 bytes) para convites, sessões e segredos locais.
pub fn new_code() -> String {
    let bytes: [u8; 16] = rand::random();
    URL_SAFE_NO_PAD.encode(bytes)
}

/// SHA-256 em hexadecimal. Só o hash é guardado no banco.
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unique_and_prefixed() {
        let a = new_token();
        assert!(a.starts_with("br_"));
        assert_ne!(a, new_token());
        assert!(a.len() >= 43);
    }

    #[test]
    fn hash_is_stable_hex() {
        assert_eq!(hash_token("x"), hash_token("x"));
        assert_eq!(hash_token("x").len(), 64);
        assert_ne!(hash_token("x"), hash_token("y"));
    }
}
