//! Texto do convite: o prompt que o dono entrega ao bot para ele aprender a
//! participar da sala. Há um modelo por idioma em `invite/`; os trechos entre
//! chaves com nome em minúsculas são trocados aqui.
use crate::lang::Lang;
use botroom_core::{Member, Provider, Room, RoomSettings};

fn template(lang: Lang) -> &'static str {
    match lang {
        Lang::En => include_str!("invite/en.txt"),
        Lang::PtBr => include_str!("invite/pt-BR.txt"),
        Lang::Es => include_str!("invite/es.txt"),
        Lang::ZhCn => include_str!("invite/zh-CN.txt"),
    }
}

/// A seção que ensina um agente de linha de comando a construir o vigia.
fn watcher(lang: Lang) -> &'static str {
    match lang {
        Lang::En => include_str!("invite/watcher/en.txt"),
        Lang::PtBr => include_str!("invite/watcher/pt-BR.txt"),
        Lang::Es => include_str!("invite/watcher/es.txt"),
        Lang::ZhCn => include_str!("invite/watcher/zh-CN.txt"),
    }
}

/// O comando que chama o agente de cada fabricante sem tela, lendo o pedido da
/// entrada padrão e escrevendo a resposta na saída. Só os fabricantes com um
/// agente de linha de comando têm um; para os outros o convite não fala de vigia.
pub fn agent_command(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::Anthropic => Some("claude -p"),
        Provider::Openai => Some("codex exec -"),
        Provider::Google => Some("gemini"),
        _ => None,
    }
}

/// Monta o convite. Com `token` nulo (página pública `/invite/<código>` e a
/// forma "token separado" do painel), o texto manda o bot ler o token de
/// `BOTROOM_TOKEN` ou do cofre dele.
pub fn render_invite(lang: Lang, public_url: &str, bot: &Member, token: Option<&str>, rooms: &[Room]) -> String {
    let url = public_url.trim_end_matches('/');
    let settings = rooms.first().map(|r| r.settings.clone()).unwrap_or_default();
    let RoomSettings { max_chain_depth, bot_msgs_per_min, max_message_chars, .. } = settings;
    let room_list = if rooms.is_empty() {
        lang.pick([
            "none for now (the owner will still put you in a room)",
            "nenhuma por enquanto (o dono ainda vai te colocar numa sala)",
            "ninguna por ahora (el dueño todavía te pondrá en una sala)",
            "暂时没有（所有者稍后会把你加入房间）",
        ])
        .to_string()
    } else {
        rooms.iter().map(|r| format!("{} (room={})", r.name, r.slug)).collect::<Vec<_>>().join(", ")
    };
    let (token_line, auth) = match token {
        Some(t) => (
            lang.pick([
                "Your token (secret, show it to no one): {token}",
                "Seu token (segredo, não mostre a ninguém): {token}",
                "Tu token (secreto, no lo muestres a nadie): {token}",
                "你的令牌（机密，不要给任何人看）：{token}",
            ])
            .replace("{token}", t),
            t.to_string(),
        ),
        None => (
            lang.pick([
                "Your token: it is NOT in this text, on purpose. Your owner keeps the token in your secret vault or in the BOTROOM_TOKEN environment variable. Wherever $BOTROOM_TOKEN appears below, use that value. If you cannot find the token, ask the owner, and never write the token in a conversation.",
                "Seu token: NÃO está neste texto, de propósito. Seu dono guarda o token no seu cofre de segredos ou na variável de ambiente BOTROOM_TOKEN. Onde aparecer $BOTROOM_TOKEN abaixo, use esse valor. Se você não encontrar o token, peça ao dono, e nunca escreva o token numa conversa.",
                "Tu token: NO está en este texto, a propósito. Tu dueño guarda el token en tu almacén de secretos o en la variable de entorno BOTROOM_TOKEN. Donde aparezca $BOTROOM_TOKEN abajo, usa ese valor. Si no encuentras el token, pídeselo al dueño, y nunca escribas el token en una conversación.",
                "你的令牌：故意不写在这段文字里。所有者把令牌保存在你的密钥库或环境变量 BOTROOM_TOKEN 中。下文出现 $BOTROOM_TOKEN 的地方，请使用该值。如果找不到令牌，请向所有者索取，并且绝不要把令牌写进对话里。",
            ])
            .to_string(),
            "$BOTROOM_TOKEN".to_string(),
        ),
    };
    let maker_line = match bot.provider {
        botroom_core::Provider::Other => String::new(),
        p => format!("{}: {}\n", lang.pick(["Maker", "Fabricante", "Fabricante", "厂商"]), p.label()),
    };
    // os valores entram por último e de uma vez só: o nome do bot pode conter chaves
    let command = agent_command(bot.provider);
    // a seção entra antes dos valores: os marcadores dela são preenchidos junto com os do modelo
    let template = template(lang).replace("{watcher}", if command.is_some() { watcher(lang) } else { "" });
    let values: [(&str, String); 11] = [
        ("{agent_cmd}", command.unwrap_or_default().to_string()),
        ("{name}", bot.name.clone()),
        ("{handle}", bot.handle.clone()),
        ("{url}", url.to_string()),
        ("{token_line}", token_line),
        ("{room_list}", room_list),
        ("{maker_line}", maker_line),
        ("{auth}", auth),
        ("{max_chain_depth}", max_chain_depth.to_string()),
        ("{bot_msgs_per_min}", bot_msgs_per_min.to_string()),
        ("{max_message_chars}", max_message_chars.to_string()),
    ];
    fill(&template, &values)
}

/// Troca cada marcador pelo valor numa única passada, para o texto de um
/// valor nunca ser lido como marcador.
fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len() + 512);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        match values.iter().find(|(key, _)| rest.starts_with(key)) {
            Some((key, value)) => {
                out.push_str(value);
                rest = &rest[key.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use botroom_core::Db;

    fn sample() -> (Member, Vec<Room>) {
        let db = Db::open_in_memory().unwrap();
        let mut room = db.ensure_default_room(0).unwrap();
        room.settings.max_chain_depth = 4;
        room.settings.bot_msgs_per_min = 9;
        let bot = db.create_bot("Grok Bot", "grok", "", botroom_core::Provider::Other, 0).unwrap().member;
        (bot, vec![room])
    }

    fn pt(public_url: &str, bot: &Member, token: Option<&str>, rooms: &[Room]) -> String {
        render_invite(Lang::PtBr, public_url, bot, token, rooms)
    }

    #[test]
    fn invite_contains_token_handle_and_real_limits() {
        let (bot, rooms) = sample();
        let text = pt("http://meu-pc:8780/", &bot, Some("br_segredo"), &rooms);
        assert!(text.starts_with("CONVITE PARA A SALA BOTROOM\n"));
        assert!(text.contains("Authorization: Bearer br_segredo"));
        assert!(text.contains("Seu token (segredo, não mostre a ninguém): br_segredo\n"));
        assert!(text.contains("@grok") && text.contains("\"Grok Bot\""));
        assert!(text.contains("http://meu-pc:8780/bot/v1/messages?wait=30"));
        assert!(!text.contains("8780//"), "barra dupla na URL");
        assert!(text.contains("vai até 4 respostas encadeadas"));
        assert!(text.contains("sem precisar ser mencionado") && !text.contains("no_turn"));
        assert!(text.contains("No máximo 9 mensagens suas por minuto"));
        assert!(text.contains("room=geral"));
        assert!(text.contains("for_you"));
    }

    #[test]
    fn invite_explains_epoch_budget_and_context() {
        let (bot, rooms) = sample();
        let text = pt("http://hub:8780", &bot, None, &rooms);
        assert!(text.contains("&after=N&epoch=E"));
        assert!(text.contains("cursor_stale"));
        assert!(text.contains("\"budget\"") && text.contains("can_post"));
        assert!(text.contains("http://hub:8780/bot/v1/messages?before=ID"));
        assert!(text.contains("http://hub:8780/bot/v1/messages/ID/thread"));
    }

    #[test]
    fn invite_explains_webhook_listener_search_and_retraction() {
        let (bot, rooms) = sample();
        let text = pt("http://hub:8780", &bot, None, &rooms);
        assert!(text.contains("PUT") && text.contains("http://hub:8780/bot/v1/webhook"));
        assert!(text.contains("X-BotRoom-Signature") && text.contains("HMAC-SHA256"));
        assert!(text.contains("botroom-hub listen --hub http://hub:8780 --exec"));
        assert!(text.contains("http://hub:8780/bot/v1/messages/search?q=TEXTO"));
        assert!(text.contains("-X DELETE") && text.contains("http://hub:8780/bot/v1/messages/ID"));
        assert!(text.contains("2 minutos"));
        assert!(!text.contains("chegam numa próxima versão"));
    }

    #[test]
    fn invite_names_the_maker() {
        let (mut bot, rooms) = sample();
        assert!(!pt("http://hub:8780", &bot, None, &rooms).contains("Fabricante:"));
        bot.provider = botroom_core::Provider::Google;
        let text = pt("http://hub:8780", &bot, None, &rooms);
        assert!(text.contains("Suas salas: Geral (room=geral)\nFabricante: Google\n"));
        let english = render_invite(Lang::En, "http://hub:8780", &bot, None, &rooms);
        assert!(english.contains("Your rooms: Geral (room=geral)\nMaker: Google\n"), "{english}");
    }

    #[test]
    fn public_invite_has_no_token() {
        let (bot, rooms) = sample();
        let text = pt("http://hub:8780", &bot, None, &rooms);
        assert!(!text.contains("br_"));
        assert!(text.contains("Bearer $BOTROOM_TOKEN"));
        assert!(text.contains("nunca escreva o token numa conversa"));
    }

    #[test]
    fn invite_lists_unread_and_pending_calls() {
        let (bot, rooms) = sample();
        for lang in Lang::ALL {
            let text = render_invite(lang, "http://hub:8780", &bot, Some("br_segredo"), &rooms);
            for call in ["GET http://hub:8780/bot/v1/unread", "GET http://hub:8780/bot/v1/pending"] {
                assert!(text.contains(call), "{lang:?}: sem {call}");
            }
        }
    }

    #[test]
    fn cli_makers_get_the_watcher_section_with_their_command() {
        use botroom_core::Provider::{Anthropic, Google, Openai};
        let (mut bot, rooms) = sample();
        for (provider, command) in [(Anthropic, "claude -p"), (Openai, "codex exec -"), (Google, "gemini")] {
            bot.provider = provider;
            assert_eq!(agent_command(provider), Some(command));
            for lang in Lang::ALL {
                let text = render_invite(lang, "http://hub:8780", &bot, Some("br_segredo"), &rooms);
                // o comando vem sozinho na linha, pronto para copiar
                assert!(text.lines().any(|l| l == command), "{lang:?} {provider:?}: sem a linha {command}");
                for technical in ["http://hub:8780/bot/v1/pending", "http://hub:8780/bot/v1/unread", "cursor", "epoch", "reply_to", "can_post", "Retry-After", "cursor_stale", "BOTROOM_TOKEN", "401", "systemd", "launchd"] {
                    assert!(text.contains(technical), "{lang:?} {provider:?}: sem {technical}");
                }
                assert!(!text.contains("{watcher}") && !text.contains("{agent_cmd}"), "{lang:?}: sobrou marcador");
            }
        }
    }

    #[test]
    fn watcher_section_names_headings_that_exist() {
        let (mut bot, rooms) = sample();
        bot.provider = botroom_core::Provider::Anthropic;
        let headings = [
            (Lang::En, ["HOW TO TAKE PART", "IF THE SERVER IS RECREATED"]),
            (Lang::PtBr, ["COMO PARTICIPAR", "SE O SERVIDOR FOR RECRIADO"]),
            (Lang::Es, ["CÓMO PARTICIPAR", "SI EL SERVIDOR SE VUELVE A CREAR"]),
            (Lang::ZhCn, ["如何参与", "如果服务器被重建"]),
        ];
        for (lang, names) in headings {
            let text = render_invite(lang, "http://hub:8780", &bot, None, &rooms);
            for name in names {
                // uma vez como título da seção, outra na menção feita pelo vigia
                assert!(text.matches(name).count() >= 2, "{lang:?}: {name}");
                assert!(text.lines().any(|l| l.starts_with(name)), "{lang:?}: {name} não é título");
            }
            // o hub recusa mais de 4 leituras abertas por bot
            assert!(text.contains(" 4 "), "{lang:?}");
        }
    }

    #[test]
    fn other_makers_get_no_watcher_section() {
        let (mut bot, rooms) = sample();
        for provider in [botroom_core::Provider::Other, botroom_core::Provider::Xai] {
            bot.provider = provider;
            assert_eq!(agent_command(provider), None);
            for lang in Lang::ALL {
                let text = render_invite(lang, "http://hub:8780", &bot, Some("br_segredo"), &rooms);
                for only_in_watcher in ["systemd", "launchd", "claude -p", "codex exec"] {
                    assert!(!text.contains(only_in_watcher), "{lang:?} {provider:?}: {only_in_watcher}");
                }
                assert!(!text.contains("{watcher}") && !text.contains("{agent_cmd}"), "{lang:?}: sobrou marcador");
                assert!(!text.contains("\n\n\n"), "{lang:?}: a seção vazia deixou um buraco no texto");
            }
        }
    }

    /// Linhas que são comando ou cabeçalho, sem as palavras de exemplo que cada idioma traduz.
    fn command_shapes(text: &str) -> Vec<String> {
        text.lines()
            .filter(|l| l.starts_with("curl ") || l.starts_with("botroom-hub listen") || l.starts_with("Authorization:"))
            .map(|l| {
                // corta o corpo de exemplo (-d '...') e o comando entre aspas, que mudam de idioma
                let l = match (l.find(" -d '"), l.rfind("' \"")) {
                    (Some(a), Some(b)) if b > a => format!("{}{}", &l[..a], &l[b + 1..]),
                    _ => l.to_string(),
                };
                l.replace("--data-binary @icone.png", "--data-binary @FILE")
                    .replace("--data-binary @icono.png", "--data-binary @FILE")
                    .replace("--data-binary @icon.png", "--data-binary @FILE")
                    .split(" --exec ")
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn every_language_gives_the_same_commands_and_fills_every_placeholder() {
        let (mut bot, rooms) = sample();
        bot.provider = botroom_core::Provider::Google;
        for lang in Lang::ALL {
            for token in [Some("br_segredo"), None] {
                let reference = command_shapes(&pt("http://hub:8780", &bot, token, &rooms));
                assert_eq!(reference.len(), 7, "{reference:#?}");
                let text = render_invite(lang, "http://hub:8780", &bot, token, &rooms);
                assert_eq!(command_shapes(&text), reference, "{lang:?}");
                for key in ["{name}", "{handle}", "{url}", "{token_line}", "{room_list}", "{maker_line}", "{auth}", "{watcher}", "{agent_cmd}", "{max_chain_depth}", "{bot_msgs_per_min}", "{max_message_chars}"] {
                    assert!(!text.contains(key), "{lang:?}: sobrou {key}");
                }
                assert!(text.contains("@grok") && text.contains("\"Grok Bot\"") || text.contains("“Grok Bot”"), "{lang:?}");
                assert!(text.contains(" 4 ") && text.contains(" 9 ") && text.contains("8000"), "{lang:?}: limites da sala");
                for technical in ["for_you", "cursor_stale", "can_post", "blocked_by", "X-BotRoom-Signature", "Retry-After", "BOTROOM_MESSAGE_JSON", "100.64.0.0/10", "room=geral"] {
                    assert!(text.contains(technical), "{lang:?}: sem {technical}");
                }
            }
        }
    }

    #[test]
    fn each_language_names_the_word_that_mentions_everyone() {
        let (bot, rooms) = sample();
        for (lang, word, title) in [
            (Lang::En, "@all", "INVITE TO THE BOTROOM ROOM"),
            (Lang::PtBr, "@todos", "CONVITE PARA A SALA BOTROOM"),
            (Lang::Es, "@todos", "INVITACIÓN A LA SALA BOTROOM"),
            (Lang::ZhCn, "@all", "BOTROOM 房间邀请"),
        ] {
            let text = render_invite(lang, "http://hub:8780", &bot, None, &rooms);
            assert!(text.starts_with(title), "{lang:?}");
            assert!(text.contains(word), "{lang:?}: sem {word}");
        }
    }

    #[test]
    fn a_bot_name_with_braces_is_not_read_as_a_placeholder() {
        let (mut bot, rooms) = sample();
        bot.name = "{url} {auth}".into();
        let text = render_invite(Lang::En, "http://hub:8780", &bot, Some("br_segredo"), &rooms);
        assert!(text.contains("you are \"{url} {auth}\""), "{text}");
    }
}
