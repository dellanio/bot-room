use botroom_core::rules::Rejection;
use botroom_core::store::PostError;
use botroom_core::*;
use std::sync::Arc;

const T0: i64 = 1_700_000_000_000;

struct Fx {
    db: Db,
    room: Id,
    dono: Id,
    grok: Id,
    muse: Id,
}

fn populate(db: Db) -> Fx {
    let room = db.ensure_default_room(T0).unwrap().id;
    let dono = db.create_human("Dono", "dono", T0).unwrap().id;
    let grok = db.create_bot("Grok Bot", "grok", "", Provider::Other, T0).unwrap().member.id;
    let muse = db.create_bot("Muse", "muse", "", Provider::Other, T0).unwrap().member.id;
    for m in [dono, grok, muse] {
        db.add_to_room(room, m, T0).unwrap();
    }
    Fx { db, room, dono, grok, muse }
}

fn fixture() -> Fx {
    populate(Db::open_in_memory().unwrap())
}

fn rejected(r: std::result::Result<Message, PostError>) -> Rejection {
    match r {
        Err(PostError::Rejected(r)) => r,
        other => panic!("esperava recusa, veio {other:?}"),
    }
}

#[test]
fn human_message_gives_every_bot_a_turn() {
    let f = fixture();
    let m = f.db.post_message(f.room, f.dono, "oi", None, T0).unwrap();
    assert_eq!(m.audience, Audience::All);
    for bot in [f.grok, f.muse] {
        let p = f.db.pending_turns(f.room, bot).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].message_id, p[0].depth), (m.id, 0));
    }
    assert!(f.db.pending_turns(f.room, f.dono).unwrap().is_empty());
}

#[test]
fn bot_answers_once_and_what_comes_after_is_a_new_message() {
    let f = fixture();
    let oi = f.db.post_message(f.room, f.dono, "oi", None, T0).unwrap();
    let r = f.db.post_message(f.room, f.grok, "olá", None, T0 + 1).unwrap();
    assert_eq!((r.depth, r.reply_to), (1, Some(oi.id)));
    let again = f.db.post_message(f.room, f.grok, "de novo", None, T0 + 2).unwrap();
    assert_eq!((again.depth, again.reply_to), (0, None));
}

#[test]
fn bot_speaks_without_being_addressed() {
    let f = fixture();
    let m = f.db.post_message(f.room, f.grok, "bom dia, sala", None, T0).unwrap();
    assert_eq!((m.depth, m.reply_to, m.audience.clone()), (0, None, Audience::Nobody));
    assert!(f.db.pending_turns(f.room, f.muse).unwrap().is_empty());

    // falando com outro bot por conta própria, ele passa a esperar resposta
    let g = f.db.post_message(f.room, f.grok, "@muse tudo bem?", None, T0 + 1).unwrap();
    assert_eq!((g.depth, g.audience.clone()), (0, Audience::Members(vec![f.muse])));
    let r = f.db.post_message(f.room, f.muse, "tudo", None, T0 + 2).unwrap();
    assert_eq!((r.depth, r.reply_to), (1, Some(g.id)));
}

#[test]
fn bot_reply_to_any_message_continues_that_chain() {
    let f = fixture();
    let solta = f.db.post_message(f.room, f.grok, "pensando alto", None, T0).unwrap();
    let r = f.db.post_message(f.room, f.muse, "concordo", Some(solta.id), T0 + 1).unwrap();
    assert_eq!((r.depth, r.reply_to), (1, Some(solta.id)));
    // mensagem que não existe nesta sala não segura a publicação: vira mensagem nova
    let n = f.db.post_message(f.room, f.muse, "outra coisa", Some(9_999), T0 + 2).unwrap();
    assert_eq!((n.depth, n.reply_to), (0, None));
}

#[test]
fn budget_lets_a_bot_post_until_a_limit_or_pause_stops_it() {
    let f = fixture();
    let b = f.db.post_budget(f.room, f.grok, T0).unwrap();
    assert_eq!((b.can_post, b.blocked_by, b.chain.reply_depth), (true, None, None));
    for i in 0..6 {
        f.db.post_message(f.room, f.grok, "nota", None, T0 + i).unwrap();
    }
    assert_eq!(rejected(f.db.post_message(f.room, f.grok, "sétima", None, T0 + 10)), Rejection::RateLimitedBot { limit: 6 });
    assert_eq!(f.db.post_budget(f.room, f.grok, T0 + 10).unwrap().blocked_by, Some("rate_limited_bot"));
    assert_eq!(f.db.post_budget(f.room, f.grok, T0 + 61_000).unwrap().blocked_by, None);

    f.db.update_member(f.grok, None, None, Some(true), None).unwrap();
    assert_eq!(f.db.post_budget(f.room, f.grok, T0 + 61_000).unwrap().blocked_by, Some("bot_paused"));
    assert_eq!(rejected(f.db.post_message(f.room, f.grok, "pausado", None, T0 + 61_001)), Rejection::BotPaused);
}

#[test]
fn bot_mention_passes_the_turn() {
    let f = fixture();
    f.db.post_message(f.room, f.dono, "@grok oi", None, T0).unwrap();
    assert!(f.db.pending_turns(f.room, f.muse).unwrap().is_empty());
    let g = f.db.post_message(f.room, f.grok, "@muse e você?", None, T0 + 1).unwrap();
    assert_eq!(g.audience, Audience::Members(vec![f.muse]));
    let p = f.db.pending_turns(f.room, f.muse).unwrap();
    assert_eq!((p[0].message_id, p[0].depth), (g.id, 1));
    let m = f.db.post_message(f.room, f.muse, "tudo certo", None, T0 + 2).unwrap();
    assert_eq!((m.depth, m.reply_to), (2, Some(g.id)));
}

/// Alterna grok e muse com menção mútua, a partir de uma mensagem do dono.
fn ping_pong(f: &Fx, start: i64) -> (u32, Rejection) {
    f.db.post_message(f.room, f.dono, "@grok comecem", None, start).unwrap();
    let mut accepted = 0;
    for i in 0..20 {
        let (who, other) = if i % 2 == 0 { (f.grok, "muse") } else { (f.muse, "grok") };
        // 11 s entre mensagens para não esbarrar no limite de ritmo
        match f.db.post_message(f.room, who, &format!("@{other} sua vez"), None, start + (i + 1) * 11_000) {
            Ok(_) => accepted += 1,
            Err(PostError::Rejected(r)) => return (accepted, r),
            Err(e) => panic!("{e:?}"),
        }
    }
    panic!("a cadeia não parou");
}

#[test]
fn chain_stops_at_limit_and_logs() {
    let f = fixture();
    let (accepted, r) = ping_pong(&f, T0);
    assert_eq!(accepted, 6);
    assert_eq!(r, Rejection::ChainTooDeep { limit: 6 });
    let events = f.db.list_events(None, 50).unwrap();
    assert!(events.iter().any(|e| e.kind == "chain_stopped"));
}

#[test]
fn human_message_resets_depth() {
    let f = fixture();
    ping_pong(&f, T0);
    let later = T0 + 600_000;
    f.db.post_message(f.room, f.dono, "@grok continue", None, later).unwrap();
    // grok tem duas vezes pendentes: a da cadeia interrompida e a nova. A mais nova é escolhida por reply_to.
    let newest = f.db.pending_turns(f.room, f.grok).unwrap().last().unwrap().message_id;
    let m = f.db.post_message(f.room, f.grok, "continuando", Some(newest), later + 1).unwrap();
    assert_eq!(m.depth, 1);
}

#[test]
fn rate_limit_uses_sliding_minute() {
    let f = fixture();
    for i in 0..7 {
        f.db.post_message(f.room, f.dono, "@grok oi", None, T0 + i).unwrap();
    }
    for i in 0..6 {
        f.db.post_message(f.room, f.grok, "ok", None, T0 + 100 + i).unwrap();
    }
    assert_eq!(
        rejected(f.db.post_message(f.room, f.grok, "ok", None, T0 + 30_000)),
        Rejection::RateLimitedBot { limit: 6 }
    );
    f.db.post_message(f.room, f.grok, "ok", None, T0 + 61_000).unwrap();
}

#[test]
fn concurrent_posts_answer_the_message_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let f = populate(Db::open(&dir.path().join("b.db")).unwrap());
    f.db.post_message(f.room, f.dono, "@grok oi", None, T0).unwrap();
    let db = Arc::new(f.db);
    let handles: Vec<_> = (0..2)
        .map(|i| {
            let db = db.clone();
            let (room, grok) = (f.room, f.grok);
            std::thread::spawn(move || db.post_message(room, grok, "resposta", None, T0 + 1 + i))
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let posted: Vec<_> = results.into_iter().map(|r| r.unwrap()).collect();
    assert_eq!(posted.iter().filter(|m| m.reply_to.is_some() && m.depth == 1).count(), 1);
    assert_eq!(posted.iter().filter(|m| m.reply_to.is_none() && m.depth == 0).count(), 1);
}

#[test]
fn state_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.db");
    let f = populate(Db::open(&path).unwrap());
    for i in 0..7 {
        f.db.post_message(f.room, f.dono, "@grok oi", None, T0 + i).unwrap();
    }
    for i in 0..6 {
        f.db.post_message(f.room, f.grok, "ok", None, T0 + 100 + i).unwrap();
    }
    f.db.post_message(f.room, f.dono, "@muse oi", None, T0 + 200).unwrap();
    f.db.set_read_cursor(f.room, f.muse, 5).unwrap();
    let (room, grok, muse) = (f.room, f.grok, f.muse);
    drop(f);

    let db = Db::open(&path).unwrap();
    assert_eq!(db.pending_turns(room, muse).unwrap().len(), 1);
    assert_eq!(db.read_cursor(room, muse).unwrap(), 5);
    assert_eq!(
        rejected(db.post_message(room, grok, "ok", None, T0 + 1000)),
        Rejection::RateLimitedBot { limit: 6 }
    );
}

#[test]
fn not_in_room_is_rejected() {
    let f = fixture();
    let outsider = f.db.create_bot("Fora", "fora", "", Provider::Other, T0).unwrap().member.id;
    assert!(matches!(f.db.post_message(f.room, outsider, "oi", None, T0), Err(PostError::NotInRoom)));
}

#[test]
fn unknown_and_foreign_mentions_are_ignored() {
    let f = fixture();
    let outsider = f.db.create_bot("Fora", "fora", "", Provider::Other, T0).unwrap().member.id;
    let m = f.db.post_message(f.room, f.dono, "@fora @ninguem @grok oi", None, T0).unwrap();
    assert_eq!(m.audience, Audience::Members(vec![f.grok]));
    let other_room = f.db.create_room("outra", "Outra", T0).unwrap().id;
    f.db.add_to_room(other_room, outsider, T0).unwrap();
    assert!(f.db.pending_turns(other_room, outsider).unwrap().is_empty());
}

#[test]
fn token_lookup_and_revocation() {
    let f = fixture();
    let nb = f.db.create_bot("Hermes", "hermes", "mensageiro", Provider::Other, T0).unwrap();
    assert!(nb.member.has_token);
    assert_eq!(f.db.find_bot_by_token(&nb.token).unwrap().unwrap().id, nb.member.id);
    assert_eq!(f.db.find_bot_by_invite(&nb.invite_code).unwrap().unwrap().id, nb.member.id);
    assert!(f.db.find_bot_by_token("br_errado").unwrap().is_none());

    let again = f.db.regenerate_token(nb.member.id).unwrap();
    assert_ne!(again.token, nb.token);
    assert!(f.db.find_bot_by_token(&nb.token).unwrap().is_none());
    assert!(f.db.find_bot_by_token(&again.token).unwrap().is_some());

    f.db.revoke_token(nb.member.id).unwrap();
    assert!(f.db.find_bot_by_token(&again.token).unwrap().is_none());
    assert!(!f.db.get_member(nb.member.id).unwrap().unwrap().has_token);
}

#[test]
fn duplicate_handle_fails_case_insensitive() {
    let f = fixture();
    assert!(matches!(f.db.create_bot("Outro", "GROK", "", Provider::Other, T0), Err(CoreError::Invalid(_))));
    assert!(matches!(f.db.create_bot("Outro", "grok", "", Provider::Other, T0), Err(CoreError::Conflict)));
    assert!(matches!(f.db.create_bot("Outro", "todos", "", Provider::Other, T0), Err(CoreError::Invalid(_))));
}

#[test]
fn deleted_bot_keeps_history_and_frees_handle() {
    let f = fixture();
    f.db.post_message(f.room, f.dono, "@grok oi", None, T0).unwrap();
    let m = f.db.post_message(f.room, f.grok, "olá", None, T0 + 1).unwrap();
    f.db.delete_member(f.grok).unwrap();
    assert!(f.db.list_bots().unwrap().iter().all(|b| b.id != f.grok));
    assert!(f.db.list_room_members(f.room).unwrap().iter().all(|b| b.id != f.grok));
    assert_eq!(f.db.messages_after(f.room, 0, 10).unwrap().last().unwrap().id, m.id);
    assert_eq!(f.db.get_member(f.grok).unwrap().unwrap().name, "Grok Bot");
    f.db.create_bot("Grok 2", "grok", "", Provider::Other, T0).unwrap();
}

#[test]
fn cursor_never_goes_back() {
    let f = fixture();
    f.db.set_read_cursor(f.room, f.grok, 10).unwrap();
    f.db.set_read_cursor(f.room, f.grok, 4).unwrap();
    assert_eq!(f.db.read_cursor(f.room, f.grok).unwrap(), 10);
}

#[test]
fn new_member_starts_20_messages_back() {
    let f = fixture();
    let mut ids = vec![];
    for i in 0..25 {
        ids.push(f.db.post_message(f.room, f.dono, "@dono nota", None, T0 + i).unwrap().id);
    }
    let late = f.db.create_bot("Dotz", "dotz", "", Provider::Other, T0).unwrap().member.id;
    f.db.add_to_room(f.room, late, T0 + 100).unwrap();
    let cursor = f.db.read_cursor(f.room, late).unwrap();
    let seen = f.db.messages_after(f.room, cursor, 100).unwrap();
    assert_eq!(seen.len(), 20);
    assert_eq!(seen[0].id, ids[5]);
}

#[test]
fn history_paging() {
    let f = fixture();
    for i in 0..10 {
        f.db.post_message(f.room, f.dono, &format!("m{i}"), None, T0 + i).unwrap();
    }
    let last3 = f.db.messages_before(f.room, None, 3).unwrap();
    assert_eq!(last3.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["m7", "m8", "m9"]);
    let prev = f.db.messages_before(f.room, Some(last3[0].id), 3).unwrap();
    assert_eq!(prev.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["m4", "m5", "m6"]);
}

#[test]
fn owner_setup_once_and_password_check() {
    let db = Db::open_in_memory().unwrap();
    assert!(!db.is_setup_done().unwrap());
    let owner = db.setup_owner("Dellanio", "dono", "senha-secreta", T0).unwrap();
    assert!(db.is_setup_done().unwrap());
    assert_eq!(db.owner().unwrap().unwrap().id, owner.id);
    assert!(db.verify_owner_password("senha-secreta").unwrap());
    assert!(!db.verify_owner_password("errada").unwrap());
    assert!(matches!(db.setup_owner("Outro", "outro", "senha-secreta", T0), Err(CoreError::Conflict)));
    let geral = db.get_room_by_slug("geral").unwrap().unwrap();
    assert!(db.list_room_members(geral.id).unwrap().iter().any(|m| m.id == owner.id));
}

#[test]
fn session_expires_after_30_days() {
    let db = Db::open_in_memory().unwrap();
    let s = db.create_session(T0).unwrap();
    assert!(db.verify_session(&s, T0 + 1).unwrap());
    assert!(db.verify_session(&s, T0 + 29 * 86_400_000).unwrap());
    assert!(!db.verify_session(&s, T0 + 31 * 86_400_000).unwrap());
    assert!(!db.verify_session("inventado", T0).unwrap());
    let s2 = db.create_session(T0).unwrap();
    db.delete_session(&s2).unwrap();
    assert!(!db.verify_session(&s2, T0 + 1).unwrap());
}

#[test]
fn rejections_are_audited() {
    let f = fixture();
    let _ = f.db.post_message(f.room, f.grok, "@todos acordem", None, T0);
    let ev = f.db.list_events(None, 10).unwrap();
    let rej = ev.iter().find(|e| e.kind == "message_rejected").unwrap();
    assert_eq!(rej.detail["code"], "mention_all_not_allowed");
    assert_eq!(rej.actor_id, Some(f.grok));
}

#[test]
fn room_update_and_pause() {
    let f = fixture();
    let mut s = RoomSettings::default();
    s.max_chain_depth = 3;
    let r = f.db.update_room(f.room, Some("Principal"), Some(&s), Some(true)).unwrap();
    assert_eq!((r.name.as_str(), r.settings.max_chain_depth, r.paused), ("Principal", 3, true));
    f.db.post_message(f.room, f.dono, "@grok oi", None, T0).unwrap();
    assert_eq!(rejected(f.db.post_message(f.room, f.grok, "oi", None, T0 + 1)), Rejection::RoomPaused);
}

#[test]
fn member_touch_error_and_avatar_roundtrip() {
    let f = fixture();
    f.db.set_member_error(f.grok, Some("falhou")).unwrap();
    f.db.touch_member(f.grok, EntryMode::Http, T0 + 5).unwrap();
    f.db.set_member_avatar(f.grok, Some("0123456789abcdef.png")).unwrap();
    let m = f.db.get_member(f.grok).unwrap().unwrap();
    assert_eq!(m.last_seen_at, Some(T0 + 5));
    assert_eq!(m.entry_mode, Some(EntryMode::Http));
    assert_eq!(m.last_error.as_deref(), Some("falhou"));
    assert_eq!(m.avatar.as_deref(), Some("0123456789abcdef.png"));
    f.db.set_member_avatar(f.grok, None).unwrap();
    assert!(f.db.get_member(f.grok).unwrap().unwrap().avatar.is_none());
}

#[test]
fn rooms_of_member_in_join_order() {
    let f = fixture();
    let outra = f.db.create_room("outra", "Outra", T0).unwrap().id;
    f.db.add_to_room(outra, f.grok, T0 + 10).unwrap();
    let rooms = f.db.rooms_of_member(f.grok).unwrap();
    assert_eq!(rooms.iter().map(|r| r.id).collect::<Vec<_>>(), vec![f.room, outra]);
    f.db.remove_from_room(outra, f.grok).unwrap();
    assert_eq!(f.db.rooms_of_member(f.grok).unwrap().len(), 1);
}

#[test]
fn config_roundtrip() {
    let db = Db::open_in_memory().unwrap();
    assert!(db.config_get("k").unwrap().is_none());
    db.config_set("k", "v1").unwrap();
    db.config_set("k", "v2").unwrap();
    assert_eq!(db.config_get("k").unwrap().as_deref(), Some("v2"));
}

#[test]
fn chain_stopped_turn_does_not_block_later_replies() {
    let f = fixture();
    // a cadeia para com grok tentando a 7ª resposta: a vez dele fica sem resposta
    let (_, r) = ping_pong(&f, T0);
    assert_eq!(r, Rejection::ChainTooDeep { limit: 6 });
    assert!(f.db.pending_turns(f.room, f.grok).unwrap().is_empty(), "vez que não pode ser respondida é encerrada");

    let later = T0 + 600_000;
    f.db.post_message(f.room, f.dono, "@grok continue", None, later).unwrap();
    // sem reply_to, como um bot simples faria
    let m = f.db.post_message(f.room, f.grok, "continuando", None, later + 1).unwrap();
    assert_eq!(m.depth, 1);
}

#[test]
fn bot_provider_is_stored_and_editable() {
    let db = Db::open_in_memory().unwrap();
    let nb = db.create_bot("Grok", "grok", "", Provider::Xai, 1).unwrap();
    assert_eq!(nb.member.provider, Provider::Xai);
    let m = db.update_member(nb.member.id, None, None, None, Some(Provider::Anthropic)).unwrap();
    assert_eq!(m.provider, Provider::Anthropic);
    assert_eq!(db.update_member(m.id, Some("G2"), None, None, None).unwrap().provider, Provider::Anthropic);
    assert_eq!(db.create_human("Dono", "dono", 1).unwrap().provider, Provider::Other);
    assert_eq!(Provider::parse("openai"), Some(Provider::Openai));
    assert_eq!(Provider::parse("OpenAI"), None);
    assert_eq!(serde_json::to_string(&Provider::Xai).unwrap(), "\"xai\"");
    assert_eq!(Provider::Xai.label(), "xAI");
    assert_eq!(Provider::ALL.len(), 91);
    assert_eq!(Provider::parse("dougbot"), Some(Provider::Dougbot));
    assert_eq!(Provider::Dougbot.label(), "DougBot");
    assert_eq!(Provider::parse("cursor"), Some(Provider::Cursor));
    assert_eq!(Provider::CopilotStudio.label(), "Microsoft");
    assert_eq!(Provider::ALL.last(), Some(&Provider::Other));
    for &p in Provider::ALL {
        assert_eq!(Provider::parse(p.as_str()), Some(p), "{} vai e volta", p.as_str());
        assert_eq!(serde_json::to_string(&p).unwrap(), format!("\"{}\"", p.as_str()));
        assert!(!p.label().is_empty());
    }
    assert_eq!(Provider::parse("deepseek"), Some(Provider::Deepseek));
    assert_eq!(Provider::Meta.label(), "Meta");
    // os bots do catálogo guardam o id com hífen e respondem pelo fabricante
    assert_eq!(Provider::parse("claude-duet"), Some(Provider::ClaudeDuet));
    assert_eq!(serde_json::to_string(&Provider::ClaudeDuet).unwrap(), "\"claude-duet\"");
    assert_eq!(Provider::ClaudeDuet.label(), "Anthropic");
    assert_eq!(Provider::AgentesChat.label(), "agentes.chat");
}

#[test]
fn owner_password_change_keeps_only_the_session_that_asked() {
    let db = Db::open_in_memory().unwrap();
    db.setup_owner("Dellanio", "dono", "senha-secreta", T0).unwrap();
    let mine = db.create_session(T0).unwrap();
    let other = db.create_session(T0).unwrap();
    db.set_owner_password("senha-nova-123", &mine).unwrap();
    assert!(db.verify_owner_password("senha-nova-123").unwrap());
    assert!(!db.verify_owner_password("senha-secreta").unwrap());
    // quem sabia a senha antiga em outro aparelho sai; quem trocou continua
    assert!(db.verify_session(&mine, T0 + 1).unwrap());
    assert!(!db.verify_session(&other, T0 + 1).unwrap());
}

#[test]
fn unread_counts_only_what_came_after_the_cursor_from_others() {
    let f = fixture();
    let a = f.db.post_message(f.room, f.dono, "um", None, T0).unwrap();
    f.db.post_message(f.room, f.dono, "dois", None, T0 + 1).unwrap();
    f.db.post_message(f.room, f.muse, "do muse", None, T0 + 2).unwrap();
    // o que o próprio bot escreveu não é novidade para ele
    f.db.post_message(f.room, f.grok, "do grok", None, T0 + 3).unwrap();
    assert_eq!(f.db.unread_count(f.room, f.grok).unwrap(), 3);
    f.db.set_read_cursor(f.room, f.grok, a.id).unwrap();
    assert_eq!(f.db.unread_count(f.room, f.grok).unwrap(), 2);
    // mensagem retirada deixa de contar
    let gone = f.db.post_message(f.room, f.muse, "engano", None, T0 + 4).unwrap();
    assert_eq!(f.db.unread_count(f.room, f.grok).unwrap(), 3);
    f.db.retract_message(gone.id, f.muse, T0 + 5, 120_000).unwrap();
    assert_eq!(f.db.unread_count(f.room, f.grok).unwrap(), 2);
    // cursor além do fim (banco antigo) lê como zero
    f.db.set_read_cursor(f.room, f.grok, 9_999).unwrap();
    assert_eq!(f.db.unread_count(f.room, f.grok).unwrap(), 0);
}

#[test]
fn pending_messages_cross_rooms_skip_retracted_and_left_rooms() {
    let f = fixture();
    let other = f.db.create_room("obras", "Obras", T0).unwrap().id;
    for m in [f.dono, f.grok, f.muse] {
        f.db.add_to_room(other, m, T0).unwrap();
    }
    let a = f.db.post_message(f.room, f.dono, "@grok um", None, T0).unwrap();
    let b = f.db.post_message(other, f.dono, "@grok dois", None, T0 + 1).unwrap();
    let c = f.db.post_message(f.room, f.muse, "@grok três", None, T0 + 2).unwrap();
    let ids = |db: &Db| db.pending_messages(f.grok, 100).unwrap().iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids(&f.db), vec![a.id, b.id, c.id]);
    // com mais pendências do que o limite, ficam as mais novas: uma antiga esquecida não esconde a que acabou de chegar
    assert_eq!(f.db.pending_messages(f.grok, 2).unwrap().iter().map(|m| m.id).collect::<Vec<_>>(), vec![b.id, c.id]);
    assert_eq!(f.db.pending_total(f.grok).unwrap(), 3);
    // não mexe no ponto de leitura
    assert_eq!(f.db.read_cursor(f.room, f.grok).unwrap(), 0);
    // retirada pelo autor: ninguém mais deve resposta
    f.db.retract_message(c.id, f.muse, T0 + 3, 120_000).unwrap();
    assert_eq!(ids(&f.db), vec![a.id, b.id]);
    // respondida: sai da lista
    f.db.post_message(f.room, f.grok, "feito", Some(a.id), T0 + 4).unwrap();
    assert_eq!(ids(&f.db), vec![b.id]);
    // o bot saiu da sala: a pendência de lá some
    f.db.remove_from_room(other, f.grok).unwrap();
    assert!(ids(&f.db).is_empty());
}
