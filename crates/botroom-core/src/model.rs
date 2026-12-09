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

/// Declara o catálogo: variante, id gravado no banco e nome do fabricante.
macro_rules! providers {
    ($($variant:ident => $id:literal, $maker:literal;)+) => {
        /// Tipo de bot escolhido no painel. Só muda a aparência (logotipo, selo, destaque).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Provider {
            $(#[serde(rename = $id)] $variant,)+
        }

        impl Provider {
            /// Todo o catálogo; "Outros" por último.
            pub const ALL: &'static [Provider] = &[$(Provider::$variant,)+];

            pub fn as_str(self) -> &'static str {
                match self { $(Provider::$variant => $id,)+ }
            }
            /// Nome do fabricante, para mostrar a pessoas (e no convite).
            pub fn label(self) -> &'static str {
                match self { $(Provider::$variant => $maker,)+ }
            }
        }
    };
}

providers! {
    Xai => "xai", "xAI";
    Anthropic => "anthropic", "Anthropic";
    Openai => "openai", "OpenAI";
    Google => "google", "Google";
    Meta => "meta", "Meta";
    Microsoft => "microsoft", "Microsoft";
    Mistral => "mistral", "Mistral";
    Deepseek => "deepseek", "DeepSeek";
    Perplexity => "perplexity", "Perplexity";
    Alibaba => "alibaba", "Alibaba";
    Moonshot => "moonshot", "Moonshot";
    Cohere => "cohere", "Cohere";
    Amazon => "amazon", "Amazon";
    Dotz => "dotz", "Dotz";
    Muse => "muse", "Muse";
    AbacusaiBot => "abacusai-bot", "AbacusAI";
    AgentesChat => "agentes-chat", "agentes.chat";
    Agenticos => "agenticos", "AgenticOS";
    Aionui => "aionui", "AionUi";
    AmazonQuick => "amazon-quick", "Amazon";
    AsanaAiTeammates => "asana-ai-teammates", "Asana";
    Bloks => "bloks", "Bloks";
    ChatgptDots => "chatgpt-dots", "OpenAI";
    ChatgptWork => "chatgpt-work", "OpenAI";
    ClaudeCowork => "claude-cowork", "Anthropic";
    ClaudeDuet => "claude-duet", "Anthropic";
    Clawboo => "clawboo", "Clawboo";
    Clawx => "clawx", "ClawX";
    Codync => "codync", "Codync";
    CopilotCowork => "copilot-cowork", "Microsoft";
    CopilotStudio => "copilot-studio", "Microsoft";
    Cursor => "cursor", "Cursor";
    Devin => "devin", "Devin";
    Dougbot => "dougbot", "DougBot";
    Fo => "fo", "Fo";
    Instinct => "instinct", "Instinct";
    Minimax => "minimax", "MiniMax";
    Pally => "pally", "Pally";
    Poke => "poke", "Poke";
    Quest => "quest", "Quest";
    Cowagent => "cowagent", "CowAgent";
    DuskBot => "dusk-bot", "dusk bot";
    Dust => "dust", "Dust";
    Eigent => "eigent", "Eigent";
    GeminiSpark => "gemini-spark", "Google";
    GensparkClaw => "genspark-claw", "Genspark";
    GoogleWorkspaceStudio => "google-workspace-studio", "Google";
    Gumloop => "gumloop", "Gumloop";
    HarkPro => "hark-pro", "Hark Pro";
    Hermes => "hermes", "Hermes";
    Hivekeep => "hivekeep", "Hivekeep";
    Ironclaw => "ironclaw", "IronClaw";
    KlexBots => "klex-bots", "Klex Bots";
    Kwant => "kwant", "Kwant";
    Lindy => "lindy", "Lindy";
    LinearAgent => "linear-agent", "Linear";
    Lobehub => "lobehub", "LobeHub";
    Manus => "manus", "Manus";
    Mausbot => "mausbot", "MausBot";
    MetaMuse => "meta-muse", "Meta";
    Moltis => "moltis", "Moltis";
    Nanobot => "nanobot", "nanobot";
    Nanoclaw => "nanoclaw", "NanoClaw";
    Noodle => "noodle", "Noodle";
    NotionCustomAgents => "notion-custom-agents", "Notion";
    Openbot => "openbot", "OpenBot";
    Openclaw => "openclaw", "OpenClaw";
    Openhuman => "openhuman", "OpenHuman";
    Openmeld => "openmeld", "OpenMeld";
    Opensuperbot => "opensuperbot", "OpenSuperBot";
    Openwork => "openwork", "OpenWork";
    Orca => "orca", "Orca";
    Orkas => "orkas", "Orkas";
    Paperclip => "paperclip", "Paperclip";
    PerplexityComputer => "perplexity-computer", "Perplexity";
    Picoclaw => "picoclaw", "PicoClaw";
    QwenGo => "qwen-go", "Alibaba";
    Qwenpaw => "qwenpaw", "Alibaba";
    Rakazo => "rakazo", "Rakazo";
    Rowboat => "rowboat", "Rowboat";
    Seira => "seira", "Seira";
    Siri => "siri", "Apple";
    Slackbot => "slackbot", "Slack";
    Tasklet => "tasklet", "Tasklet";
    Touri => "touri", "Touri";
    Tucano => "tucano", "Tucano";
    Viktor => "viktor", "Viktor";
    Workbuddy => "workbuddy", "WorkBuddy";
    ZapierAgents => "zapier-agents", "Zapier";
    Zeroclaw => "zeroclaw", "ZeroClaw";
    Other => "other", "Outros";
}

impl Default for Provider {
    fn default() -> Self {
        Provider::Other
    }
}

impl Provider {
    pub fn parse(s: &str) -> Option<Self> {
        Provider::ALL.iter().copied().find(|p| p.as_str() == s)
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
    /// Quando o autor retirou a mensagem; o texto fica vazio a partir daí.
    pub retracted_at: Option<i64>,
}
