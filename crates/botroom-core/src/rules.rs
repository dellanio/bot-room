//! Motor de regras da sala. Puro: não toca no banco.


use crate::model::{Audience, Id, Member, MemberKind, RoomSettings};

/// Mensagem endereçada a um bot que ele ainda não respondeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingTurn {
    pub message_id: Id,
    pub depth: u32,
}

/// Tudo que o motor precisa saber para decidir sobre uma publicação.
pub struct PostInput<'a> {
    pub settings: &'a RoomSettings,
    pub room_paused: bool,
    pub author: &'a Member,
    pub text: &'a str,
    pub mention_all: bool,
    /// Membros da sala mencionados no texto, já resolvidos.
    pub mentioned: &'a [Id],
    pub reply_to: Option<Id>,
    /// Profundidade da mensagem citada em `reply_to`, quando ela existe nesta sala.
    pub reply_depth: Option<u32>,
    /// Mensagens endereçadas ao autor que ele ainda não respondeu, da mais antiga para a mais nova.
    pub pending: &'a [PendingTurn],
    pub author_msgs_last_min: u32,
    pub room_bot_msgs_last_min: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    pub audience: Audience,
    pub reply_to: Option<Id>,
    pub depth: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Empty,
    TooLong { limit: usize },
    BotPaused,
    RoomPaused,
    ChainTooDeep { limit: u32 },
    RateLimitedBot { limit: u32 },
    RateLimitedRoom { limit: u32 },
    MentionAllNotAllowed,
}

impl Rejection {
    /// Código estável usado na API e no log de auditoria.
    pub fn code(&self) -> &'static str {
        match self {
            Rejection::Empty => "empty",
            Rejection::TooLong { .. } => "too_long",
            Rejection::BotPaused => "bot_paused",
            Rejection::RoomPaused => "room_paused",
            Rejection::ChainTooDeep { .. } => "chain_too_deep",
            Rejection::RateLimitedBot { .. } => "rate_limited_bot",
            Rejection::RateLimitedRoom { .. } => "rate_limited_room",
            Rejection::MentionAllNotAllowed => "mention_all_not_allowed",
        }
    }
}

/// Decide se uma mensagem pode ser publicada e, se puder, a quem ela se
/// endereça e em que profundidade de cadeia fica.
pub fn evaluate(input: &PostInput) -> Result<Accepted, Rejection> {
    let s = input.settings;
    if input.text.trim().is_empty() {
        return Err(Rejection::Empty);
    }
    if input.text.chars().count() > s.max_message_chars {
        return Err(Rejection::TooLong { limit: s.max_message_chars });
    }

    if input.author.kind == MemberKind::Human {
        let audience = if input.mention_all {
            Audience::All
        } else if !input.mentioned.is_empty() {
            Audience::Members(input.mentioned.to_vec())
        } else if s.human_unaddressed_is_all {
            Audience::All
        } else {
            Audience::Nobody
        };
        return Ok(Accepted { audience, reply_to: input.reply_to, depth: 0 });
    }

    if input.author.paused {
        return Err(Rejection::BotPaused);
    }
    if input.room_paused {
        return Err(Rejection::RoomPaused);
    }

    // Bot fala quando quer. O que a mensagem responde só decide em que ponto
    // da cadeia ela fica: a mensagem citada em `reply_to`; sem ela, a mais
    // antiga endereçada ao bot e ainda sem resposta; sem nenhuma, é mensagem
    // nova, no começo de uma cadeia.
    let cited = input.reply_to.and_then(|id| {
        let depth = input.pending.iter().find(|t| t.message_id == id).map(|t| t.depth).or(input.reply_depth)?;
        Some((id, depth))
    });
    let answered = cited.or_else(|| input.pending.first().map(|t| (t.message_id, t.depth)));
    let (reply_to, depth) = match answered {
        Some((id, depth)) => (Some(id), depth + 1),
        None => (None, 0),
    };
    if depth > s.max_chain_depth {
        return Err(Rejection::ChainTooDeep { limit: s.max_chain_depth });
    }
    if input.author_msgs_last_min >= s.bot_msgs_per_min {
        return Err(Rejection::RateLimitedBot { limit: s.bot_msgs_per_min });
    }
    if input.room_bot_msgs_last_min >= s.room_msgs_per_min {
        return Err(Rejection::RateLimitedRoom { limit: s.room_msgs_per_min });
    }
    if input.mention_all && !s.bots_can_mention_all {
        return Err(Rejection::MentionAllNotAllowed);
    }

    let others: Vec<Id> = input.mentioned.iter().copied().filter(|&m| m != input.author.id).collect();
    let audience = if input.mention_all {
        Audience::All
    } else if others.is_empty() {
        Audience::Nobody
    } else {
        Audience::Members(others)
    };
    Ok(Accepted { audience, reply_to, depth })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn member(id: Id, kind: MemberKind) -> Member {
        Member {
            id,
            kind,
            name: format!("m{id}"),
            handle: format!("m{id}"),
            description: String::new(),
            paused: false,
            has_token: kind == MemberKind::Bot,
            bound_node: None,
            entry_mode: None,
            last_seen_at: None,
            last_error: None,
            avatar: None,
            provider: Provider::Other,
            created_at: 0,
        }
    }

    struct Case {
        settings: RoomSettings,
        room_paused: bool,
        author: Member,
        text: String,
        mention_all: bool,
        mentioned: Vec<Id>,
        reply_to: Option<Id>,
        reply_depth: Option<u32>,
        pending: Vec<PendingTurn>,
        author_msgs: u32,
        room_msgs: u32,
    }

    impl Case {
        fn human() -> Case {
            Case::new(member(1, MemberKind::Human))
        }
        /// Bot com uma vez pendente (mensagem 10, profundidade 0).
        fn bot() -> Case {
            let mut c = Case::new(member(2, MemberKind::Bot));
            c.pending = vec![PendingTurn { message_id: 10, depth: 0 }];
            c
        }
        fn new(author: Member) -> Case {
            Case {
                settings: RoomSettings::default(),
                room_paused: false,
                author,
                text: "oi".into(),
                mention_all: false,
                mentioned: vec![],
                reply_to: None,
                reply_depth: None,
                pending: vec![],
                author_msgs: 0,
                room_msgs: 0,
            }
        }
        fn run(&self) -> Result<Accepted, Rejection> {
            evaluate(&PostInput {
                settings: &self.settings,
                room_paused: self.room_paused,
                author: &self.author,
                text: &self.text,
                mention_all: self.mention_all,
                mentioned: &self.mentioned,
                reply_to: self.reply_to,
                reply_depth: self.reply_depth,
                pending: &self.pending,
                author_msgs_last_min: self.author_msgs,
                room_bot_msgs_last_min: self.room_msgs,
            })
        }
    }

    #[test]
    fn human_no_mention_is_all() {
        let a = Case::human().run().unwrap();
        assert_eq!((a.audience, a.depth), (Audience::All, 0));
    }

    #[test]
    fn human_no_mention_is_nobody_when_setting_off() {
        let mut c = Case::human();
        c.settings.human_unaddressed_is_all = false;
        assert_eq!(c.run().unwrap().audience, Audience::Nobody);
    }

    #[test]
    fn human_mentions_become_members() {
        let mut c = Case::human();
        c.mentioned = vec![2, 3];
        assert_eq!(c.run().unwrap().audience, Audience::Members(vec![2, 3]));
    }

    #[test]
    fn bot_nobody_addressed_starts_a_new_message() {
        let mut c = Case::bot();
        c.pending.clear();
        let a = c.run().unwrap();
        assert_eq!((a.depth, a.reply_to, a.audience), (0, None, Audience::Nobody));
    }

    #[test]
    fn bot_new_message_can_address_another_bot() {
        let mut c = Case::bot();
        c.pending.clear();
        c.mentioned = vec![3];
        let a = c.run().unwrap();
        assert_eq!((a.depth, a.audience), (0, Audience::Members(vec![3])));
    }

    #[test]
    fn bot_new_message_still_obeys_pauses_and_rate_limits() {
        let fresh = || {
            let mut c = Case::bot();
            c.pending.clear();
            c
        };
        let mut c = fresh();
        c.author.paused = true;
        assert_eq!(c.run(), Err(Rejection::BotPaused));
        let mut c = fresh();
        c.room_paused = true;
        assert_eq!(c.run(), Err(Rejection::RoomPaused));
        let mut c = fresh();
        c.author_msgs = 6;
        assert_eq!(c.run(), Err(Rejection::RateLimitedBot { limit: 6 }));
        let mut c = fresh();
        c.room_msgs = 30;
        assert_eq!(c.run(), Err(Rejection::RateLimitedRoom { limit: 30 }));
        let mut c = fresh();
        c.mention_all = true;
        assert_eq!(c.run(), Err(Rejection::MentionAllNotAllowed));
        let mut c = fresh();
        c.text = "x".repeat(8001);
        assert_eq!(c.run(), Err(Rejection::TooLong { limit: 8000 }));
    }

    #[test]
    fn bot_reply_inherits_depth_plus_one() {
        let mut c = Case::bot();
        c.pending = vec![PendingTurn { message_id: 10, depth: 2 }];
        let a = c.run().unwrap();
        assert_eq!((a.depth, a.reply_to), (3, Some(10)));
    }

    #[test]
    fn bot_at_limit_is_rejected() {
        let mut c = Case::bot();
        c.pending = vec![PendingTurn { message_id: 10, depth: 6 }];
        assert_eq!(c.run(), Err(Rejection::ChainTooDeep { limit: 6 }));
    }

    #[test]
    fn bot_reply_to_any_message_of_the_room_continues_its_chain() {
        let mut c = Case::bot();
        c.reply_to = Some(99);
        c.reply_depth = Some(3);
        let a = c.run().unwrap();
        assert_eq!((a.depth, a.reply_to), (4, Some(99)));

        c.reply_depth = Some(6);
        assert_eq!(c.run(), Err(Rejection::ChainTooDeep { limit: 6 }));
    }

    #[test]
    fn bot_reply_to_unknown_message_becomes_a_new_message() {
        let mut c = Case::bot();
        c.pending.clear();
        c.reply_to = Some(99);
        let a = c.run().unwrap();
        assert_eq!((a.depth, a.reply_to), (0, None));
    }

    #[test]
    fn bot_defaults_to_oldest_pending() {
        let mut c = Case::bot();
        c.pending = vec![
            PendingTurn { message_id: 10, depth: 0 },
            PendingTurn { message_id: 11, depth: 3 },
        ];
        let a = c.run().unwrap();
        assert_eq!((a.reply_to, a.depth), (Some(10), 1));
        c.reply_to = Some(11);
        let a = c.run().unwrap();
        assert_eq!((a.reply_to, a.depth), (Some(11), 4));
    }

    #[test]
    fn paused_bot_rejected_before_turn_check() {
        let mut c = Case::bot();
        c.author.paused = true;
        c.pending.clear();
        assert_eq!(c.run(), Err(Rejection::BotPaused));
    }

    #[test]
    fn room_paused_rejects_bot_not_human() {
        let mut b = Case::bot();
        b.room_paused = true;
        assert_eq!(b.run(), Err(Rejection::RoomPaused));
        let mut h = Case::human();
        h.room_paused = true;
        assert!(h.run().is_ok());
    }

    #[test]
    fn bot_rate_limit() {
        let mut c = Case::bot();
        c.author_msgs = 5;
        assert!(c.run().is_ok());
        c.author_msgs = 6;
        assert_eq!(c.run(), Err(Rejection::RateLimitedBot { limit: 6 }));
    }

    #[test]
    fn room_rate_limit() {
        let mut c = Case::bot();
        c.room_msgs = 30;
        assert_eq!(c.run(), Err(Rejection::RateLimitedRoom { limit: 30 }));
    }

    #[test]
    fn human_ignores_rate_limits() {
        let mut c = Case::human();
        c.author_msgs = 100;
        c.room_msgs = 100;
        assert!(c.run().is_ok());
    }

    #[test]
    fn bot_mention_all_rejected_by_default_allowed_by_setting() {
        let mut c = Case::bot();
        c.mention_all = true;
        assert_eq!(c.run(), Err(Rejection::MentionAllNotAllowed));
        c.settings.bots_can_mention_all = true;
        assert_eq!(c.run().unwrap().audience, Audience::All);
    }

    #[test]
    fn bot_self_mention_is_dropped() {
        let mut c = Case::bot();
        c.mentioned = vec![2];
        assert_eq!(c.run().unwrap().audience, Audience::Nobody);
        c.mentioned = vec![2, 3];
        assert_eq!(c.run().unwrap().audience, Audience::Members(vec![3]));
    }

    #[test]
    fn bot_unaddressed_reply_is_nobody() {
        assert_eq!(Case::bot().run().unwrap().audience, Audience::Nobody);
    }

    #[test]
    fn empty_and_whitespace_rejected() {
        for t in ["", "   ", "\n\t"] {
            let mut c = Case::human();
            c.text = t.into();
            assert_eq!(c.run(), Err(Rejection::Empty));
        }
    }

    #[test]
    fn length_counts_chars_not_bytes() {
        let mut c = Case::human();
        c.text = "😀".repeat(8000);
        assert!(c.run().is_ok());
        c.text = "😀".repeat(8001);
        assert_eq!(c.run(), Err(Rejection::TooLong { limit: 8000 }));
    }

    #[test]
    fn rejection_codes_are_stable() {
        assert_eq!(Rejection::ChainTooDeep { limit: 6 }.code(), "chain_too_deep");
        assert_eq!(Rejection::RateLimitedBot { limit: 6 }.code(), "rate_limited_bot");
        assert_eq!(Rejection::RateLimitedRoom { limit: 30 }.code(), "rate_limited_room");
        assert_eq!(Rejection::MentionAllNotAllowed.code(), "mention_all_not_allowed");
        assert_eq!(Rejection::TooLong { limit: 1 }.code(), "too_long");
        assert_eq!(Rejection::Empty.code(), "empty");
        assert_eq!(Rejection::BotPaused.code(), "bot_paused");
        assert_eq!(Rejection::RoomPaused.code(), "room_paused");
    }
}
