import type { ReactNode } from "react";
import { MemoryRouter } from "react-router-dom";
import { AppContext } from "./context";
import { initialLive, type LiveState } from "./live";
import type { Member, Room } from "./types";

export const owner: Member = {
  id: 1,
  kind: "human",
  name: "Dono",
  handle: "dono",
  description: "",
  paused: false,
  has_token: false,
  entry_mode: null,
  last_seen_at: null,
  last_error: null,
  avatar_url: null,
  provider: "other",
  created_at: 1,
  status: "human",
};

export function bot(id: number, name: string, handle: string, extra: Partial<Member> = {}): Member {
  return { ...owner, id, kind: "bot", name, handle, has_token: true, status: "online", rooms: [1], ...extra };
}

export const room: Room = {
  id: 1,
  slug: "geral",
  name: "Geral",
  paused: false,
  created_at: 1,
  settings: {
    max_chain_depth: 6,
    bot_msgs_per_min: 6,
    room_msgs_per_min: 30,
    max_message_chars: 8000,
    bots_can_mention_all: false,
    human_unaddressed_is_all: true,
  },
};

export interface Call {
  method: string;
  url: string;
  body?: unknown;
}

type Handler = (call: Call) => Response | undefined;

export const json = (data: unknown, status = 200) => new Response(JSON.stringify(data), { status });

/** Servidor de mentira: `handler` responde o que conhece; o resto dá 404. */
export function fakeFetch(handler: Handler) {
  const calls: Call[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const call: Call = { method: init?.method ?? "GET", url };
      if (typeof init?.body === "string") call.body = JSON.parse(init.body);
      calls.push(call);
      return handler(call) ?? json({ error: "not_found" }, 404);
    }),
  );
  return { calls, wrote: () => calls.filter((c) => c.method !== "GET") };
}

/** Largura de tela de mentira: `matchMedia` responde por ela e avisa quando muda. */
export function fakeViewport(initial: number) {
  let width = initial;
  const listeners = new Set<() => void>();
  vi.stubGlobal("matchMedia", (query: string) => {
    const min = Number(/min-width:\s*(\d+)px/.exec(query)?.[1] ?? 0);
    return {
      get matches() {
        return width >= min;
      },
      media: query,
      addEventListener: (_: string, fn: () => void) => listeners.add(fn),
      removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
    };
  });
  return {
    set(w: number) {
      width = w;
      listeners.forEach((fn) => fn());
    },
  };
}

export function Providers({ children, live = initialLive, path = "/", onAuthLost = () => undefined }: { children: ReactNode; live?: LiveState; path?: string; onAuthLost?: () => void }) {
  return (
    <MemoryRouter initialEntries={[path]}>
      <AppContext.Provider value={{ live, dispatch: () => undefined, me: owner, onAuthLost }}>{children}</AppContext.Provider>
    </MemoryRouter>
  );
}
