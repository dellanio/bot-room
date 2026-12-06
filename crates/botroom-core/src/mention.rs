//! Extração de menções (`@apelido`, `@todos`) do texto de uma mensagem.


/// Menções encontradas num texto.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mentions {
    /// `@todos` ou `@all` apareceu.
    pub all: bool,
    /// Apelidos mencionados, em minúsculas, sem repetição, na ordem do texto.
    pub handles: Vec<String>,
}

const ALL_WORDS: [&str; 2] = ["todos", "all"];

fn is_handle_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Um apelido válido: 2 a 32 caracteres de `a-z`, `0-9`, `_` e `-`, e não reservado.
pub fn is_valid_handle(h: &str) -> bool {
    (2..=32).contains(&h.len())
        && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && !ALL_WORDS.contains(&h)
}

/// Extrai as menções. Um `@` só conta se não vier colado a uma palavra
/// (isso exclui endereços de e-mail).
pub fn parse_mentions(text: &str) -> Mentions {
    let mut out = Mentions::default();
    let mut prev: Option<char> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '@' {
            let glued = prev.is_some_and(|p| p.is_alphanumeric() || p == '_' || p == '-' || p == '.');
            if !glued {
                let mut handle = String::new();
                while let Some(&n) = chars.peek() {
                    if !is_handle_char(n) {
                        break;
                    }
                    handle.push(n.to_ascii_lowercase());
                    chars.next();
                }
                if ALL_WORDS.contains(&handle.as_str()) {
                    out.all = true;
                } else if is_valid_handle(&handle) && !out.handles.contains(&handle) {
                    out.handles.push(handle.clone());
                }
                prev = handle.chars().last().or(Some('@'));
                continue;
            }
        }
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mention_cases() {
        assert_eq!(parse_mentions("oi @Grok, tudo bem?").handles, vec!["grok"]);
        assert!(parse_mentions("mande para fulano@email.com").handles.is_empty());
        assert_eq!(parse_mentions("@muse2 e @muse").handles, vec!["muse2", "muse"]);
        assert_eq!(parse_mentions("@muse @MUSE").handles, vec!["muse"]);
        assert!(parse_mentions("@todos bom dia").all && parse_mentions("(@all)").all);
        assert!(parse_mentions("preço @ 10").handles.is_empty());
    }

    #[test]
    fn all_is_not_a_handle() {
        let m = parse_mentions("@todos e @grok");
        assert!(m.all);
        assert_eq!(m.handles, vec!["grok"]);
    }

    #[test]
    fn handle_validation() {
        assert!(is_valid_handle("claude-duet"));
        assert!(!is_valid_handle("a"));
        assert!(!is_valid_handle("todos"));
        assert!(!is_valid_handle("all"));
        assert!(!is_valid_handle("Com Espaço"));
        assert!(!is_valid_handle("Grok"));
        assert!(!is_valid_handle(&"a".repeat(33)));
    }
}
