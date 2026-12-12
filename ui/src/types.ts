import type { CATALOG } from "./catalog";

export type MemberKind = "human" | "bot";
export type MemberStatus = "human" | "online" | "away" | "paused" | "error" | "never_connected";

/** Tipo de bot (do catálogo); só muda a aparência. */
export type Provider = (typeof CATALOG)[number]["id"];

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
  /** Só vem na lista de bots: endereço que o hub chama e o resultado da última entrega. */
  webhook?: { url: string | null; last_ok_at: number | null; last_error: string | null };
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
  /** O autor retirou a mensagem; o texto vem vazio. */
  retracted?: boolean;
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
  /** A regra das outras redes existe? Nulo fora do Windows ou sem outras redes. */
  extra_firewall_rule: boolean | null;
  /** Quantas faixas o dono liberou além do Tailscale. */
  extra_networks: number;
}

export interface AllowedRange {
  cidr: string;
  label: string;
}

/** Redes permitidas e endereço do convite (`/api/v1/network`). */
export interface NetworkInfo {
  ranges: AllowedRange[];
  /** Faixas dadas na linha de comando: valem nesta execução e não se editam aqui. */
  cli_ranges: string[];
  invite_url: string | null;
  /** O servidor foi iniciado com --public-url: o endereço não muda pelo painel. */
  invite_url_fixed: boolean;
  public_url: string;
  port: number;
  /** Só a própria máquina do hub muda a lista. */
  can_edit: boolean;
  local_networks: { name: string; ip: string; cidr: string }[];
  firewall: "managed" | "manual" | "none";
  firewall_command: string | null;
  firewall_error: string | null;
}

export interface Diag {
  tailscale: TailscaleDiag;
  server: ServerDiag;
}

/** O aplicativo instalado (`/api/v1/about`). */
export interface About {
  version: string;
  /** O endereço que abre o painel num navegador, de qualquer aparelho da rede. */
  web_url: string;
  /** A página foi aberta na própria máquina do servidor: trocar a senha dispensa a atual. */
  local: boolean;
}

export interface InviteResult {
  bot: Member;
  token: string;
  invite: string;
  /** O mesmo convite sem o token: o bot lê o token de BOTROOM_TOKEN ou do cofre dele. */
  invite_no_token: string;
  invite_url: string;
}
