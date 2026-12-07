import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppContext } from "../context";
import { initialLive } from "../live";
import { t } from "../strings";
import type { Member } from "../types";
import { Bots } from "./Bots";

const TOKEN = "br_SEGREDO0123456789abcdefghijklmnopqrstuv";

const owner: Member = {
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

const grok: Member = {
  ...owner,
  id: 5,
  kind: "bot",
  name: "Grok Bot",
  handle: "grok",
  has_token: true,
  status: "never_connected",
  rooms: [1],
};

const room = {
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

interface Call {
  method: string;
  url: string;
}

/** Servidor de mentira: `bots` é a lista que GET /bots devolve no momento. */
function fakeServer(initial: Member[]) {
  const calls: Call[] = [];
  let bots = initial;
  const json = (data: unknown, status = 200) => new Response(JSON.stringify(data), { status });
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const method = init?.method ?? "GET";
      calls.push({ method, url });
      if (method === "GET" && url === "/api/v1/bots") return json(bots);
      if (method === "GET" && url === "/api/v1/rooms") return json([room]);
      if (method === "POST" && url === "/api/v1/bots") {
        bots = [grok];
        return json({ bot: grok, token: TOKEN, invite: `CONVITE PARA A SALA BOTROOM\nSeu token: ${TOKEN}\n`, invite_no_token: "CONVITE PARA A SALA BOTROOM, token em BOTROOM_TOKEN", invite_url: "/invite/abc" }, 201);
      }
      if (method === "DELETE" && url === "/api/v1/bots/5/webhook") {
        bots = bots.map((b) => ({ ...b, webhook: { url: null, last_ok_at: null, last_error: null } }));
        return json(bots[0]);
      }
      if (method === "DELETE" && url === "/api/v1/bots/5") {
        bots = [];
        return new Response(null, { status: 204 });
      }
      return json({ error: "not_found" }, 404);
    }),
  );
  return { calls, wrote: () => calls.filter((c) => c.method !== "GET") };
}

function show() {
  return render(
    <AppContext.Provider value={{ live: initialLive, dispatch: () => undefined, me: owner, onAuthLost: () => undefined }}>
      <Bots />
    </AppContext.Provider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe("Bots", () => {
  it("creating_a_bot_shows_invite_once", async () => {
    const server = fakeServer([]);
    const user = userEvent.setup();
    show();
    expect(await screen.findByText(t.bots.empty)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: t.bots.new }));
    await user.type(screen.getByRole("textbox", { name: t.bots.name }), "Grok Bot");
    const handle = screen.getByRole("textbox", { name: new RegExp(t.bots.handle) });
    await user.clear(handle);
    await user.type(handle, "grok");
    await user.click(screen.getByRole("button", { name: t.bots.create }));

    const invite = (await screen.findByDisplayValue(/CONVITE PARA A SALA/)) as HTMLTextAreaElement;
    expect(invite.value).toContain(TOKEN);
    expect(invite).toHaveAttribute("readonly");
    expect(screen.getByText(t.invite.warning)).toBeInTheDocument();
    expect(server.wrote()).toEqual([{ method: "POST", url: "/api/v1/bots" }]);

    await user.click(screen.getByRole("button", { name: t.invite.done }));
    await waitFor(() => expect(screen.queryByDisplayValue(/CONVITE PARA A SALA/)).toBeNull());
    expect(await screen.findByText("Grok Bot")).toBeInTheDocument();
    expect(document.body.innerHTML).not.toContain(TOKEN);
    expect(Array.from(document.querySelectorAll("input, textarea")).some((el) => (el as HTMLInputElement).value.includes(TOKEN))).toBe(false);
  });

  it("invalid_handle_blocks_submit", async () => {
    const server = fakeServer([]);
    const user = userEvent.setup();
    show();
    await user.click(await screen.findByRole("button", { name: t.bots.new }));
    await user.type(screen.getByRole("textbox", { name: t.bots.name }), "Qualquer");
    const handle = screen.getByRole("textbox", { name: new RegExp(t.bots.handle) });

    for (const bad of ["Com Espaço", "todos"]) {
      await user.clear(handle);
      await user.type(handle, bad);
      await user.click(screen.getByRole("button", { name: t.bots.create }));
      expect(screen.getByText(t.bots.handleInvalid)).toBeInTheDocument();
    }
    expect(server.wrote()).toEqual([]);
  });

  it("delete_asks_confirmation", async () => {
    const server = fakeServer([grok]);
    const user = userEvent.setup();
    show();
    await screen.findByText("Grok Bot");

    await user.click(screen.getByRole("button", { name: `${t.bots.delete} Grok Bot` }));
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText(t.bots.deleteConfirm("Grok Bot"))).toBeInTheDocument();
    expect(server.wrote()).toEqual([]);

    await user.click(within(dialog).getByRole("button", { name: t.bots.delete }));
    await waitFor(() => expect(server.wrote()).toEqual([{ method: "DELETE", url: "/api/v1/bots/5" }]));
    expect(await screen.findByText(t.bots.empty)).toBeInTheDocument();
  });

  it("editar troca o fabricante", async () => {
    const calls: { method: string; url: string; body?: unknown }[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        const method = init?.method ?? "GET";
        calls.push({ method, url, body: typeof init?.body === "string" ? JSON.parse(init.body) : undefined });
        if (method === "GET" && url === "/api/v1/bots") return new Response(JSON.stringify([grok]));
        if (method === "GET" && url === "/api/v1/rooms") return new Response(JSON.stringify([room]));
        if (method === "PATCH" && url === "/api/v1/bots/5") return new Response(JSON.stringify({ ...grok, provider: "google" }));
        return new Response(JSON.stringify({ error: "not_found" }), { status: 404 });
      }),
    );
    const user = userEvent.setup();
    show();
    await user.click(await screen.findByRole("button", { name: `${t.bots.edit} Grok Bot` }));
    await user.click(screen.getByRole("radio", { name: "Google" }));
    await user.click(screen.getByRole("button", { name: t.common.save }));
    await waitFor(() => expect(calls.find((c) => c.method === "PATCH")?.body).toMatchObject({ provider: "google", name: "Grok Bot" }));
  });
});

describe("Bots: webhook", () => {
  it("mostra o webhook do bot, o erro da última entrega e deixa o dono desligar", async () => {
    const hooked: Member = { ...grok, webhook: { url: "http://100.64.0.9:9000/hook", last_ok_at: null, last_error: "o bot respondeu HTTP 500" } };
    const server = fakeServer([hooked]);
    const user = userEvent.setup();
    show();
    expect(await screen.findByText(/http:\/\/100\.64\.0\.9:9000\/hook/)).toBeInTheDocument();
    expect(screen.getByText(/o bot respondeu HTTP 500/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: `${t.bots.webhookRemove} Grok Bot` }));
    await user.click(screen.getByRole("button", { name: t.bots.webhookRemove }));
    await waitFor(() => expect(screen.queryByText(/100\.64\.0\.9/)).toBeNull());
    expect(server.wrote()).toEqual([{ method: "DELETE", url: "/api/v1/bots/5/webhook" }]);
  });

  it("não mostra nada de webhook para quem não tem", async () => {
    fakeServer([{ ...grok, webhook: { url: null, last_ok_at: null, last_error: null } }]);
    show();
    expect(await screen.findByText("Grok Bot")).toBeInTheDocument();
    expect(screen.queryByText(new RegExp(t.bots.webhook))).toBeNull();
  });
});
