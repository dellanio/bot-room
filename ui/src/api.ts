import type { About, AllowedRange, AuditEvent, Diag, InviteResult, Member, Message, NetworkInfo, Provider, Room, RoomSettings } from "./types";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message?: string,
  ) {
    super(message ?? code);
  }
}

async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response;
  try {
    res = await fetch(path, {
      method,
      credentials: "same-origin",
      headers: body instanceof Blob || body === undefined ? undefined : { "Content-Type": "application/json" },
      body: body === undefined ? undefined : body instanceof Blob ? body : JSON.stringify(body),
    });
  } catch {
    throw new ApiError(0, "offline");
  }
  if (res.status === 204) return undefined as T;
  const text = await res.text();
  let data: unknown = undefined;
  try {
    data = text ? JSON.parse(text) : undefined;
  } catch {
    // corpo que não é JSON
  }
  if (!res.ok) {
    const err = (data ?? {}) as { error?: string; message?: string };
    throw new ApiError(res.status, err.error ?? "error", err.message);
  }
  return data as T;
}

export const api = {
  health: () => call<{ ok: boolean; version: string }>("GET", "/healthz"),
  setupStatus: () => call<{ needs_setup: boolean; public_url: string; lang?: string; langs?: string[] }>("GET", "/api/v1/setup"),
  setLang: (lang: string) => call<{ lang: string }>("PUT", "/api/v1/lang", { lang }),
  about: () => call<About>("GET", "/api/v1/about"),
  diag: () => call<Diag>("GET", "/api/v1/diag"),
  network: () => call<NetworkInfo>("GET", "/api/v1/network"),
  /** `inviteUrl` ausente não mexe no endereço; vazio volta ao automático. */
  saveNetwork: (ranges: AllowedRange[], inviteUrl?: string) =>
    call<NetworkInfo>("PUT", "/api/v1/network", inviteUrl === undefined ? { ranges } : { ranges, invite_url: inviteUrl }),
  setup: (name: string, handle: string, password: string) =>
    call<Member>("POST", "/api/v1/setup", { name, handle, password }),
  login: (password: string) => call<{ ok: boolean }>("POST", "/api/v1/session", { password }),
  /** `current` só é exigida de outra máquina. Encerra as outras sessões. */
  changePassword: (password: string, current?: string) => call<void>("PUT", "/api/v1/password", current ? { current, password } : { password }),
  logout: () => call<void>("DELETE", "/api/v1/session"),
  me: () => call<Member>("GET", "/api/v1/me"),

  rooms: () => call<Room[]>("GET", "/api/v1/rooms"),
  createRoom: (name: string) => call<Room>("POST", "/api/v1/rooms", { name }),
  updateRoom: (id: number, patch: { name?: string; settings?: RoomSettings; paused?: boolean }) =>
    call<Room>("PATCH", `/api/v1/rooms/${id}`, patch),
  messages: (roomId: number, before?: number, limit = 50) =>
    call<Message[]>("GET", `/api/v1/rooms/${roomId}/messages?limit=${limit}${before ? `&before=${before}` : ""}`),
  post: (roomId: number, text: string) => call<Message>("POST", `/api/v1/rooms/${roomId}/messages`, { text }),
  members: (roomId: number) => call<Member[]>("GET", `/api/v1/rooms/${roomId}/members`),
  addToRoom: (roomId: number, memberId: number) => call<void>("PUT", `/api/v1/rooms/${roomId}/members/${memberId}`),
  removeFromRoom: (roomId: number, memberId: number) =>
    call<void>("DELETE", `/api/v1/rooms/${roomId}/members/${memberId}`),

  bots: () => call<Member[]>("GET", "/api/v1/bots"),
  createBot: (name: string, handle: string, description: string, provider: Provider, room_ids?: number[]) =>
    call<InviteResult>("POST", "/api/v1/bots", { name, handle, description, provider, room_ids }),
  updateBot: (id: number, patch: { name?: string; description?: string; paused?: boolean; provider?: Provider }) =>
    call<Member>("PATCH", `/api/v1/bots/${id}`, patch),
  deleteBot: (id: number) => call<void>("DELETE", `/api/v1/bots/${id}`),
  newInvite: (id: number) => call<InviteResult>("POST", `/api/v1/bots/${id}/token`),
  revokeToken: (id: number) => call<void>("DELETE", `/api/v1/bots/${id}/token`),
  removeWebhook: (id: number) => call<Member>("DELETE", `/api/v1/bots/${id}/webhook`),
  setAvatar: (memberId: number, file: Blob) => call<Member>("PUT", `/api/v1/members/${memberId}/avatar`, file),
  clearAvatar: (memberId: number) => call<Member>("DELETE", `/api/v1/members/${memberId}/avatar`),

  events: (before?: number, kind?: string, limit = 50) =>
    call<AuditEvent[]>(
      "GET",
      `/api/v1/events?limit=${limit}${before ? `&before=${before}` : ""}${kind ? `&kind=${encodeURIComponent(kind)}` : ""}`,
    ),
};
