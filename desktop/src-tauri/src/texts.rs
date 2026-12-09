//! Tudo que o painel desktop escreve para o dono fora da janela: o menu do
//! ícone ao lado do relógio e os avisos de atualização, nos quatro idiomas.
use crate::lang::Lang;

pub fn tray_open(lang: Lang) -> &'static str {
    lang.pick(["Open BotRoom", "Abrir BotRoom", "Abrir BotRoom", "打开 BotRoom"])
}

pub fn tray_quit(lang: Lang) -> &'static str {
    lang.pick(["Quit", "Sair", "Salir", "退出"])
}

pub fn tray_tip(lang: Lang, up: bool) -> &'static str {
    if up {
        lang.pick(["BotRoom: server running", "BotRoom: servidor rodando", "BotRoom: servidor en marcha", "BotRoom：服务器正在运行"])
    } else {
        lang.pick(["BotRoom: server stopped", "BotRoom: servidor parado", "BotRoom: servidor detenido", "BotRoom：服务器已停止"])
    }
}

pub fn auto_menu_label(lang: Lang) -> &'static str {
    lang.pick([
        "Check for updates automatically",
        "Procurar atualizações sozinho",
        "Buscar actualizaciones automáticamente",
        "自动检查更新",
    ])
}

/// No Linux o item do menu só informa: quem atualiza é o apt ou o dnf.
pub fn managed_updates_label(lang: Lang) -> &'static str {
    lang.pick([
        "Updates: through your package manager",
        "Atualizações: pelo gerenciador de pacotes",
        "Actualizaciones: por el gestor de paquetes",
        "更新：通过系统的软件包管理器",
    ])
}

/// Texto do item da bandeja: com versão nova conhecida, ele vira o atalho para instalar.
pub fn menu_label(lang: Lang, new_version: Option<&str>) -> String {
    match new_version {
        Some(v) => lang.pick([
            format!("Update to version {v}"),
            format!("Atualizar para a versão {v}"),
            format!("Actualizar a la versión {v}"),
            format!("更新到版本 {v}"),
        ]),
        None => lang.pick(["Check for updates", "Procurar atualização", "Buscar actualización", "检查更新"]).into(),
    }
}

pub fn consent_text(lang: Lang) -> String {
    let auto = auto_menu_label(lang);
    lang.pick([
        format!(
            "May BotRoom check for updates automatically?\n\n\
             If so, when it opens and every six hours it looks at the project's releases page on GitHub (github.com) to see whether there is a new version. \
             Nothing of yours is sent: no messages, no rooms, no bot data. As with any internet access, \
             the server sees your IP address.\n\n\
             You can change this choice whenever you want, under \"{auto}\", in the menu of the icon next to the clock."
        ),
        format!(
            "O BotRoom pode procurar atualizações sozinho?\n\n\
             Se sim, ao abrir e a cada seis horas ele consulta a página de versões do projeto no GitHub (github.com) para saber se há versão nova. \
             Nada seu é enviado: nem mensagens, nem salas, nem dados dos bots. Como em qualquer acesso à internet, \
             o servidor vê o seu endereço IP.\n\n\
             Você muda essa escolha quando quiser, em \"{auto}\", no menu do ícone ao lado do relógio."
        ),
        format!(
            "¿Puede BotRoom buscar actualizaciones automáticamente?\n\n\
             Si aceptas, al abrirse y cada seis horas consulta la página de versiones del proyecto en GitHub (github.com) para saber si hay una versión nueva. \
             No se envía nada tuyo: ni mensajes, ni salas, ni datos de los bots. Como en cualquier acceso a internet, \
             el servidor ve tu dirección IP.\n\n\
             Puedes cambiar esta elección cuando quieras, en \"{auto}\", en el menú del icono junto al reloj."
        ),
        format!(
            "允许 BotRoom 自动检查更新吗？\n\n\
             如果允许，它会在启动时以及每隔六小时访问项目在 GitHub (github.com) 上的发布页面，查看是否有新版本。\
             不会发送你的任何内容：没有消息，没有房间，也没有机器人的数据。和任何联网访问一样，\
             服务器会看到你的 IP 地址。\n\n\
             你可以随时在时钟旁图标的菜单中，通过“{auto}”更改这个选择。"
        ),
    ])
}

pub fn consent_yes(lang: Lang) -> &'static str {
    lang.pick(["Yes, check", "Sim, procurar", "Sí, buscar", "好，检查"])
}

pub fn consent_no(lang: Lang) -> &'static str {
    lang.pick(["No", "Não", "No", "不"])
}

pub fn offer_text(lang: Lang, current: &str, new_version: &str, notes: Option<&str>) -> String {
    let mut text = lang.pick([
        format!("There is a new version of BotRoom: {new_version} (yours is {current})."),
        format!("Há uma versão nova do BotRoom: {new_version} (a sua é a {current})."),
        format!("Hay una versión nueva de BotRoom: {new_version} (la tuya es la {current})."),
        format!("BotRoom 有新版本：{new_version}（你当前的版本是 {current}）。"),
    ]);
    if let Some(notes) = notes.map(str::trim).filter(|n| !n.is_empty()) {
        let heading = lang.pick(["What changed:", "O que mudou:", "Qué cambió:", "更新内容："]);
        text.push_str(&format!("\n\n{heading}\n{notes}"));
    }
    text.push_str(lang.pick([
        "\n\nUpdate now? The server stops for a few seconds and BotRoom reopens by itself. \
         Windows will ask for administrator permission.",
        "\n\nAtualizar agora? O servidor para por alguns segundos e o BotRoom reabre sozinho. \
         O Windows vai pedir permissão de administrador.",
        "\n\n¿Actualizar ahora? El servidor se detiene unos segundos y BotRoom se vuelve a abrir solo. \
         Windows pedirá permiso de administrador.",
        "\n\n现在更新吗？服务器会暂停几秒钟，然后 BotRoom 会自动重新打开。\
         Windows 会请求管理员权限。",
    ]));
    text
}

pub fn offer_yes(lang: Lang) -> &'static str {
    lang.pick(["Update now", "Atualizar agora", "Actualizar ahora", "现在更新"])
}

pub fn offer_later(lang: Lang) -> &'static str {
    lang.pick(["Later", "Depois", "Después", "以后再说"])
}

pub fn up_to_date_text(lang: Lang, current: &str) -> String {
    lang.pick([
        format!("You already have the latest version of BotRoom ({current})."),
        format!("Você já está na versão mais recente do BotRoom ({current})."),
        format!("Ya tienes la versión más reciente de BotRoom ({current})."),
        format!("你已经在使用 BotRoom 的最新版本（{current}）。"),
    ])
}

pub fn check_failed(lang: Lang) -> &'static str {
    lang.pick([
        "Could not check for updates. Check your internet connection and try again.",
        "Não consegui procurar atualizações. Confira a internet e tente de novo.",
        "No pude buscar actualizaciones. Revisa la conexión a internet e inténtalo de nuevo.",
        "无法检查更新。请检查网络连接后重试。",
    ])
}

pub fn install_failed(lang: Lang) -> String {
    let item = menu_label(lang, None);
    lang.pick([
        format!("The update was not installed. BotRoom stays on the current version; try again with \"{item}\" in the menu of the icon next to the clock."),
        format!("A atualização não foi instalada. O BotRoom continua na versão atual; tente de novo por \"{item}\", no menu do ícone ao lado do relógio."),
        format!("La actualización no se instaló. BotRoom sigue en la versión actual; inténtalo de nuevo con \"{item}\", en el menú del icono junto al reloj."),
        format!("更新没有安装成功。BotRoom 仍是当前版本；请在时钟旁图标的菜单中通过“{item}”重试。"),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Lang; 4] = [Lang::En, Lang::PtBr, Lang::Es, Lang::ZhCn];

    #[test]
    fn tray_item_names_the_new_version_when_there_is_one() {
        assert_eq!(menu_label(Lang::PtBr, None), "Procurar atualização");
        assert_eq!(menu_label(Lang::PtBr, Some("0.3.0")), "Atualizar para a versão 0.3.0");
        assert_eq!(menu_label(Lang::En, None), "Check for updates");
        for lang in ALL {
            assert!(menu_label(lang, Some("0.3.0")).contains("0.3.0"), "{lang:?}");
        }
    }

    #[test]
    fn offer_shows_both_versions_and_warns_about_the_pause() {
        let text = offer_text(Lang::PtBr, "0.2.0", "0.3.0", None);
        assert!(text.contains("0.3.0") && text.contains("a sua é a 0.2.0"), "{text}");
        assert!(text.contains("permissão de administrador") && text.contains("reabre sozinho"), "{text}");
        assert!(!text.contains("O que mudou"), "{text}");
        for lang in ALL {
            let text = offer_text(lang, "0.2.0", "0.3.0", None);
            assert!(text.contains("0.2.0") && text.contains("0.3.0") && text.contains("Windows"), "{lang:?}: {text}");
        }
    }

    #[test]
    fn offer_includes_release_notes_only_when_they_have_text() {
        assert!(offer_text(Lang::PtBr, "0.2.0", "0.3.0", Some(" Busca no painel\n")).contains("O que mudou:\nBusca no painel\n\n"));
        assert!(offer_text(Lang::En, "0.2.0", "0.3.0", Some("Search")).contains("What changed:\nSearch\n\n"));
        assert!(!offer_text(Lang::PtBr, "0.2.0", "0.3.0", Some("  \n")).contains("O que mudou"));
    }

    #[test]
    fn consent_says_what_is_contacted_and_how_to_turn_it_off() {
        let text = consent_text(Lang::PtBr);
        assert!(text.contains("endereço IP") && text.contains("Nada seu é enviado"), "{text}");
        for lang in ALL {
            let text = consent_text(lang);
            assert!(text.contains("github.com") && text.contains("IP") && text.contains(auto_menu_label(lang)), "{lang:?}: {text}");
        }
    }

    #[test]
    fn up_to_date_message_names_the_current_version() {
        assert_eq!(up_to_date_text(Lang::PtBr, "0.2.0"), "Você já está na versão mais recente do BotRoom (0.2.0).");
        assert_eq!(up_to_date_text(Lang::En, "0.2.0"), "You already have the latest version of BotRoom (0.2.0).");
    }

    #[test]
    fn package_manager_notice_exists_in_every_language() {
        assert_eq!(managed_updates_label(Lang::PtBr), "Atualizações: pelo gerenciador de pacotes");
        assert_eq!(managed_updates_label(Lang::En), "Updates: through your package manager");
        let mut seen = std::collections::HashSet::new();
        for lang in ALL {
            assert!(seen.insert(managed_updates_label(lang)), "{lang:?}");
        }
    }

    #[test]
    fn every_language_has_its_own_tray_texts() {
        assert_eq!(tray_open(Lang::En), "Open BotRoom");
        assert_eq!(tray_quit(Lang::PtBr), "Sair");
        for lang in ALL {
            assert_ne!(tray_tip(lang, true), tray_tip(lang, false), "{lang:?}");
            assert!(tray_tip(lang, true).starts_with("BotRoom"), "{lang:?}");
            assert!(install_failed(lang).contains(&menu_label(lang, None)), "{lang:?}");
            for text in [tray_open(lang), tray_quit(lang), consent_yes(lang), consent_no(lang), offer_yes(lang), offer_later(lang), check_failed(lang)] {
                assert!(!text.trim().is_empty(), "{lang:?}");
            }
        }
    }
}
