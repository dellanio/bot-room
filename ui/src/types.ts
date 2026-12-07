export type MemberKind = "human" | "bot";
export type MemberStatus = "human" | "online" | "away" | "paused" | "error" | "never_connected";

/** Fabricante do bot; só muda a aparência. */
export type Provider =
  | "xai" | "anthropic" | "openai" | "google" | "meta" | "microsoft" | "mistral" | "deepseek"
  | "perplexity" | "alibaba" | "moonshot" | "cohere" | "amazon" | "dotz" | "muse" | "other";

export interface Member {
  id: number;
  kind: MemberKind;
  name: string;
  handle: string;
  description: string;
  paused: boolean;
  has_token: boolean;
  entry_mode: string | null;
  last_seen_at: number | null;
  last_error: string | null;
  avatar_url: string | null;
  provider: Provider;
  created_at: number;
  status: MemberStatus;
  /** Só vem na lista de bots. */
  rooms?: number[];
}

export interface Author {
  id: number;
  handle: string;
  name: string;
  kind: MemberKind;
  avatar_url: string | null;
  /** Ausente em respostas de um hub antigo; vale como "other". */
  provider?: Provider;
}

export type Audience = "all" | "nobody" | { members: number[] };

export interface Message {
  id: number;
  room_id: number;
  author: Author;
  text: string;
  audience: Audience;
  reply_to: number | null;
  depth: number;
  created_at: number;
}

export interface RoomSettings {
  max_chain_depth: number;
  bot_msgs_per_min: number;
  room_msgs_per_min: number;
  max_message_chars: number;
  bots_can_mention_all: boolean;
  human_unaddressed_is_all: boolean;
}

export interface Room {
  id: number;
  slug: string;
  name: string;
  settings: RoomSettings;
  paused: boolean;
  created_at: number;
}

export interface Notice {
  room_id: number;
  code: string;
  text: string;
  at: number;
  /** Id da última mensagem da sala quando o aviso chegou; define onde ele aparece. */
  after: number;
}

export interface AuditEvent {
  id: number;
  at: number;
  kind: string;
  actor: { id: number; name: string; handle: string; kind: MemberKind } | null;
  room_id: number | null;
  detail: Record<string, unknown>;
}

export interface TailscaleDiag {
  installed: boolean;
  running: boolean;
  logged_in: boolean;
  dns_name: string | null;
  ip: string | null;
  /** Máquinas da rede, contando esta. */
  machines_total: number;
  machines_online: number;
  problem: "not_installed" | "stopped" | "logged_out" | "no_name" | null;
}

export interface ServerDiag {
  port: number;
  public_url: string;
  service: "running" | "foreground";
  reachable_via_tailnet: boolean | null;
  firewall_rule: boolean | null;
}

export interface Diag {
  tailscale: TailscaleDiag;
  server: ServerDiag;
}

export interface InviteResult {
  bot: Member;
  token: string;
  invite: string;
  /** O mesmo convite sem o token: o bot lê o token de BOTROOM_TOKEN ou do cofre dele. */
  invite_no_token: string;
  invite_url: string;
}
