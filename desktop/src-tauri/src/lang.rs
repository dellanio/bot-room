//! Idioma da instalação. Quem escolhe e guarda é o hub, no arquivo `lang` da
//! pasta de dados; o painel só lê, para o menu e os avisos falarem a mesma
//! língua da sala.
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    PtBr,
    Es,
    ZhCn,
}

impl Lang {
    pub fn code(self) -> &'static str {
        self.pick(["en", "pt-BR", "es", "zh-CN"])
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        [Lang::En, Lang::PtBr, Lang::Es, Lang::ZhCn].into_iter().find(|l| l.code() == code.trim())
    }

    /// Escolhe o texto deste idioma, na ordem inglês, português, espanhol, chinês.
    pub fn pick<T>(self, texts: [T; 4]) -> T {
        let [en, pt, es, zh] = texts;
        match self {
            Lang::En => en,
            Lang::PtBr => pt,
            Lang::Es => es,
            Lang::ZhCn => zh,
        }
    }
}

/// O idioma guardado pelo hub. Sem arquivo, ou com um que não dá para entender, inglês.
pub fn read(data_dir: &Path) -> Lang {
    std::fs::read_to_string(data_dir.join("lang")).ok().and_then(|text| Lang::from_code(&text)).unwrap_or_default()
}

/// O idioma de agora, lido de novo a cada chamada: o dono pode trocar com o painel aberto.
pub fn current() -> Lang {
    read(&crate::panel::data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_until_the_hub_says_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), Lang::En);
        for junk in ["", "klingon", "PT-br", "pt_BR"] {
            std::fs::write(dir.path().join("lang"), junk).unwrap();
            assert_eq!(read(dir.path()), Lang::En, "{junk}");
        }
    }

    #[test]
    fn reads_the_four_languages_the_hub_writes() {
        let dir = tempfile::tempdir().unwrap();
        for (code, lang) in [("en", Lang::En), ("pt-BR", Lang::PtBr), ("es", Lang::Es), ("zh-CN", Lang::ZhCn)] {
            std::fs::write(dir.path().join("lang"), format!("{code}\n")).unwrap();
            assert_eq!(read(dir.path()), lang);
            assert_eq!(lang.code(), code);
        }
    }
}
