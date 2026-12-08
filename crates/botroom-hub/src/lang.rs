//! Idioma da instalação: um só, escolhido pelo dono, usado no painel, no
//! convite e nas mensagens que o hub escreve para os bots.
use std::path::Path;

/// Arquivo da pasta de dados que guarda o código do idioma. O painel desktop
/// lê o mesmo arquivo.
pub const FILE_NAME: &str = "lang";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    PtBr,
    Es,
    ZhCn,
}

impl Lang {
    pub const ALL: [Lang; 4] = [Lang::En, Lang::PtBr, Lang::Es, Lang::ZhCn];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::PtBr => "pt-BR",
            Lang::Es => "es",
            Lang::ZhCn => "zh-CN",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code.trim()))
    }

    /// Idioma escolhido no instalador do Windows, que informa um LCID.
    /// Qualquer outro número cai no padrão.
    pub fn from_lcid(lcid: u32) -> Lang {
        match lcid {
            1046 => Lang::PtBr,
            1034 | 3082 => Lang::Es,
            2052 => Lang::ZhCn,
            _ => Lang::En,
        }
    }

    /// Escolhe o texto deste idioma, na ordem inglês, português, espanhol, chinês.
    pub fn pick(self, texts: [&'static str; 4]) -> &'static str {
        texts[self as usize]
    }

    fn from_index(i: u8) -> Lang {
        Lang::ALL.get(i as usize).copied().unwrap_or_default()
    }
}

/// Idioma gravado; ausente ou ilegível devolve `None`.
pub fn load(data_dir: &Path) -> Option<Lang> {
    Lang::from_code(&std::fs::read_to_string(data_dir.join(FILE_NAME)).ok()?)
}

pub fn save(data_dir: &Path, lang: Lang) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(data_dir.join(FILE_NAME), lang.code())
}

/// Idioma de uma pasta de dados que ainda não escolheu nenhum: a instalação
/// que já tinha banco nasceu em português e continua assim; a nova usa `fresh`.
/// A escolha fica gravada.
pub fn settle(data_dir: &Path, fresh: Lang) -> Lang {
    if let Some(lang) = load(data_dir) {
        return lang;
    }
    let lang = if data_dir.join("botroom.db").exists() { Lang::PtBr } else { fresh };
    if let Err(e) = save(data_dir, lang) {
        tracing::warn!(erro = %e, "não consegui gravar o idioma");
    }
    lang
}

/// Idioma em uso, trocável com o hub rodando.
#[derive(Debug, Default)]
pub struct Current(std::sync::atomic::AtomicU8);

impl Current {
    pub fn new(lang: Lang) -> Current {
        Current(std::sync::atomic::AtomicU8::new(lang as u8))
    }
    pub fn get(&self) -> Lang {
        Lang::from_index(self.0.load(std::sync::atomic::Ordering::Relaxed))
    }
    pub fn set(&self, lang: Lang) {
        self.0.store(lang as u8, std::sync::atomic::Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_english_is_the_default() {
        assert_eq!(Lang::default(), Lang::En);
        for lang in Lang::ALL {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code(" PT-br\n"), Some(Lang::PtBr));
        for junk in ["", "pt", "fr", "english"] {
            assert_eq!(Lang::from_code(junk), None, "{junk}");
        }
    }

    #[test]
    fn installer_language_ids_map_to_the_four_languages() {
        assert_eq!(Lang::from_lcid(1033), Lang::En);
        assert_eq!(Lang::from_lcid(1046), Lang::PtBr);
        assert_eq!(Lang::from_lcid(3082), Lang::Es);
        assert_eq!(Lang::from_lcid(1034), Lang::Es);
        assert_eq!(Lang::from_lcid(2052), Lang::ZhCn);
        assert_eq!(Lang::from_lcid(1036), Lang::En);
    }

    #[test]
    fn pick_follows_the_declared_order() {
        let texts = ["en", "pt", "es", "zh"];
        assert_eq!(Lang::ALL.map(|l| l.pick(texts)), texts);
    }

    #[test]
    fn new_install_takes_the_given_language_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), None);
        assert_eq!(settle(dir.path(), Lang::Es), Lang::Es);
        // a escolha já gravada vence qualquer pedido posterior
        assert_eq!(settle(dir.path(), Lang::ZhCn), Lang::Es);
        assert_eq!(load(dir.path()), Some(Lang::Es));
    }

    #[test]
    fn install_that_already_had_a_database_stays_in_portuguese() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("botroom.db"), b"").unwrap();
        assert_eq!(settle(dir.path(), Lang::En), Lang::PtBr);
        assert_eq!(load(dir.path()), Some(Lang::PtBr));
    }

    #[test]
    fn unreadable_file_counts_as_no_choice() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE_NAME), "klingon").unwrap();
        assert_eq!(load(dir.path()), None);
        assert_eq!(settle(dir.path(), Lang::En), Lang::En);
    }

    #[test]
    fn current_language_can_be_swapped_while_running() {
        let current = Current::new(Lang::PtBr);
        assert_eq!(current.get(), Lang::PtBr);
        current.set(Lang::ZhCn);
        assert_eq!(current.get(), Lang::ZhCn);
    }
}
