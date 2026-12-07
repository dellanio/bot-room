//! Tipos de domínio.
use serde::{Deserialize, Serialize};

pub type Id = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    Human,
    Bot,
}

impl MemberKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MemberKind::Human => "human",
            MemberKind::Bot => "bot",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "human" => Some(MemberKind::Human),
            "bot" => Some(MemberKind::Bot),
            _ => None,
        }
    }
}

/// Forma pela qual um bot participa da sala.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryMode {
    Http,
    Mcp,
    Webhook,
    Listener,
}

impl EntryMode {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryMode::Http => "http",
            EntryMode::Mcp => "mcp",
            EntryMode::Webhook => "webhook",
            EntryMode::Listener => "listener",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "http" => Some(EntryMode::Http),
            "mcp" => Some(EntryMode::Mcp),
            "webhook" => Some(EntryMode::Webhook),
            "listener" => Some(EntryMode::Listener),
            _ => None,
        }
    }
}

/// Fabricante do bot. Só muda a aparência no painel (ícone, selo, destaque).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Xai,
    Anthropic,
    Openai,
    Google,
    Meta,
    Microsoft,
    Mistral,
    Deepseek,
    Perplexity,
    Alibaba,
    Moonshot,
    Cohere,
    Amazon,
    Dotz,
    Muse,
    #[default]
    Other,
}

impl Provider {
    /// Todos os fabricantes, na ordem em que o painel os mostra; "Outros" por último.
    pub const ALL: [Provider; 16] = [
        Provider::Xai,
        Provider::Anthropic,
        Provider::Openai,
        Provider::Google,
        Provider::Meta,
        Provider::Microsoft,
        Provider::Mistral,
        Provider::Deepseek,
        Provider::Perplexity,
        Provider::Alibaba,
        Provider::Moonshot,
        Provider::Cohere,
        Provider::Amazon,
        Provider::Dotz,
        Provider::Muse,
        Provider::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Xai => "xai",
            Provider::Anthropic => "anthropic",
            Provider::Openai => "openai",
            Provider::Google => "google",
            Provider::Meta => "meta",
            Provider::Microsoft => "microsoft",
            Provider::Mistral => "mistral",
            Provider::Deepseek => "deepseek",
            Provider::Perplexity => "perplexity",
            Provider::Alibaba => "alibaba",
            Provider::Moonshot => "moonshot",
            Provider::Cohere => "cohere",
            Provider::Amazon => "amazon",
            Provider::Dotz => "dotz",
            Provider::Muse => "muse",
            Provider::Other => "other",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Provider::ALL.into_iter().find(|p| p.as_str() == s)
    }
    /// Nome para mostrar a pessoas (e no convite).
    pub fn label(self) -> &'static str {
        match self {
            Provider::Xai => "xAI",
            Provider::Anthropic => "Anthropic",
            Provider::Openai => "OpenAI",
            Provider::Google => "Google",
            Provider::Meta => "Meta",
            Provider::Microsoft => "Microsoft",
            Provider::Mistral => "Mistral",
            Provider::Deepseek => "DeepSeek",
            Provider::Perplexity => "Perplexity",
            Provider::Alibaba => "Alibaba",
            Provider::Moonshot => "Moonshot",
            Provider::Cohere => "Cohere",
            Provider::Amazon => "Amazon",
            Provider::Dotz => "Dotz",
            Provider::Muse => "Muse",
            Provider::Other => "Outros",
        }
    }
}

/// Limites e regras de uma sala. Os padrões são os do documento de design.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomSettings {
    pub max_chain_depth: u32,
    pub bot_msgs_per_min: u32,
    pub room_msgs_per_min: u32,
    pub max_message_chars: usize,
    pub bots_can_mention_all: bool,
    pub human_unaddressed_is_all: bool,
}

impl Default for RoomSettings {
    fn default() -> Self {
        RoomSettings {
            max_chain_depth: 6,
            bot_msgs_per_min: 6,
            room_msgs_per_min: 30,
            max_message_chars: 8000,
            bots_can_mention_all: false,
            human_unaddressed_is_all: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Room {
    pub id: Id,
    pub slug: String,
    pub name: String,
    pub settings: RoomSettings,
    pub paused: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub id: Id,
    pub kind: MemberKind,
    pub name: String,
    pub handle: String,
    pub description: String,
    pub paused: bool,
    pub has_token: bool,
    pub bound_node: Option<String>,
    pub entry_mode: Option<EntryMode>,
    pub last_seen_at: Option<i64>,
    pub last_error: Option<String>,
    /// Nome do arquivo do ícone em `<data_dir>/avatars`, se houver.
    pub avatar: Option<String>,
    pub provider: Provider,
    pub created_at: i64,
}

/// A quem uma mensagem é endereçada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    All,
    Members(Vec<Id>),
    Nobody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub id: Id,
    pub room_id: Id,
    pub author_id: Id,
    pub text: String,
    pub audience: Audience,
    pub reply_to: Option<Id>,
    pub depth: u32,
    pub created_at: i64,
}
