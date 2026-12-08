import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import { Providers, bot, fakeFetch, json, owner, room, type Call } from "../test-utils";
import type { Room } from "../types";
import { Inspector } from "./Inspector";

const grok = bot(5, "Grok Bot", "grok", { provider: "xai" });

function server(patch: (c: Call) => Response = (c) => json({ ...room, ...(c.body as object) })) {
  return fakeFetch((c) => (c.method === "PATCH" && c.url === "/api/v1/rooms/1" ? patch(c) : undefined));
}

function show(over: Partial<Parameters<typeof Inspector>[0]> = {}) {
  const props = {
    room: room as Room | null,
    members: [owner, grok],
    highlight: null,
    onTogglePause: vi.fn(),
    onRoomSaved: vi.fn(),
    onInvite: vi.fn(),
    onError: vi.fn(),
    ...over,
  };
  render(
    <Providers>
      <Inspector {...props} />
    </Providers>,
  );
  return props;
}

// os testes dos controles partem dos cartões abertos; os de recolher limpam a escolha
beforeEach(() => {
  localStorage.setItem("botroom-insp-antiloop", "on");
  localStorage.setItem("botroom-insp-room", "on");
});
afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
});

describe("Inspector", () => {
  it("anti-laço e sala começam recolhidos, e o botão à direita abre cada um", async () => {
    localStorage.clear();
    const user = userEvent.setup();
    show();
    expect(screen.queryByRole("slider")).toBeNull();
    expect(screen.queryByRole("textbox", { name: t.settings.roomName })).toBeNull();
    const openLoop = screen.getByRole("button", { name: `${t.inspector.expand} ${t.inspector.antiLoop}` });
    expect(openLoop).toHaveAttribute("aria-expanded", "false");
    await user.click(openLoop);
    expect(screen.getByRole("slider", { name: t.inspector.chain })).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: t.settings.roomName })).toBeNull();
    await user.click(screen.getByRole("button", { name: `${t.inspector.expand} ${t.settings.room}` }));
    expect(screen.getByRole("textbox", { name: t.settings.roomName })).toBeInTheDocument();
  });

  it("recolher fica lembrado neste navegador", async () => {
    const user = userEvent.setup();
    const first = render(
      <Providers>
        <Inspector room={room} members={[owner, grok]} highlight={null} onTogglePause={vi.fn()} onRoomSaved={vi.fn()} onInvite={vi.fn()} onError={vi.fn()} />
      </Providers>,
    );
    const close = screen.getByRole("button", { name: `${t.inspector.collapse} ${t.inspector.antiLoop}` });
    expect(close).toHaveAttribute("aria-expanded", "true");
    await user.click(close);
    expect(screen.queryByRole("slider")).toBeNull();
    first.unmount();
    show();
    expect(screen.queryByRole("slider")).toBeNull();
    expect(screen.getByRole("textbox", { name: t.settings.roomName })).toBeInTheDocument();
  });

  it("recolher logo depois de mexer no deslizante ainda grava o limite", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    fireEvent.change(screen.getByRole("slider", { name: t.inspector.chain }), { target: { value: "4" } });
    await user.click(screen.getByRole("button", { name: `${t.inspector.collapse} ${t.inspector.antiLoop}` }));
    await waitFor(() => expect(s.wrote()).toHaveLength(1));
    expect((s.wrote()[0].body as { settings: Room["settings"] }).settings.max_chain_depth).toBe(4);
  });

  it("deslizante grava o limite depois de parar e confirma", async () => {
    const s = server();
    const props = show();
    const slider = screen.getByRole("slider", { name: t.inspector.chain });
    expect(slider).toHaveValue("6");
    fireEvent.change(slider, { target: { value: "9" } });
    expect(slider).toHaveValue("9");
    expect(s.wrote()).toEqual([]);
    await waitFor(() => expect(s.wrote()).toHaveLength(1));
    expect(s.wrote()[0].body).toEqual({ settings: { ...room.settings, max_chain_depth: 9 } });
    expect(await screen.findByText(t.inspector.saved)).toBeInTheDocument();
    expect(props.onRoomSaved).toHaveBeenCalled();
  });

  it("vários movimentos seguidos viram uma gravação só", async () => {
    const s = server();
    show();
    const slider = screen.getByRole("slider", { name: t.inspector.chain });
    for (const v of ["7", "8", "9"]) fireEvent.change(slider, { target: { value: v } });
    await screen.findByText(t.inspector.saved);
    expect(s.wrote()).toHaveLength(1);
    expect((s.wrote()[0].body as { settings: Room["settings"] }).settings.max_chain_depth).toBe(9);
  });

  it("recusa do servidor desfaz o valor e avisa", async () => {
    server(() => json({ error: "invalid" }, 422));
    const props = show();
    const slider = screen.getByRole("slider", { name: t.inspector.botRate });
    fireEvent.change(slider, { target: { value: "50" } });
    expect(await screen.findByRole("alert")).toHaveTextContent(t.inspector.saveFailed);
    expect(slider).toHaveValue("6");
    expect(props.onRoomSaved).not.toHaveBeenCalled();
  });

  it("interruptor grava na hora", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    const sw = screen.getByRole("switch", { name: t.settings.bots_can_mention_all });
    expect(sw).toHaveAttribute("aria-checked", "false");
    await user.click(sw);
    expect(sw).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(s.wrote()).toHaveLength(1));
    expect((s.wrote()[0].body as { settings: Room["settings"] }).settings.bots_can_mention_all).toBe(true);
  });

  it("nome da sala grava com Enter e recusa vazio", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    const name = screen.getByRole("textbox", { name: t.settings.roomName });
    await user.clear(name);
    await user.tab();
    expect(s.wrote()).toEqual([]);
    expect(name).toHaveAttribute("aria-invalid", "true");
    await user.type(name, "Código{Enter}");
    await waitFor(() => expect(s.wrote()).toEqual([{ method: "PATCH", url: "/api/v1/rooms/1", body: { name: "Código" } }]));
  });

  it("mudar o tamanho de mensagem e logo um deslizante não desfaz o tamanho", async () => {
    const s = server();
    const user = userEvent.setup();
    function Live() {
      const [r, setR] = useState<Room>(room);
      return <Inspector room={r} members={[owner, grok]} highlight={null} onTogglePause={vi.fn()} onRoomSaved={setR} onInvite={vi.fn()} onError={vi.fn()} />;
    }
    render(
      <Providers>
        <Live />
      </Providers>,
    );
    const size = screen.getByRole("spinbutton", { name: t.settings.max_message_chars });
    await user.clear(size);
    await user.type(size, "12000");
    // sai do campo (grava o tamanho) e mexe no deslizante antes de a resposta chegar
    fireEvent.blur(size);
    fireEvent.change(screen.getByRole("slider", { name: t.inspector.chain }), { target: { value: "9" } });
    await waitFor(() => expect(s.wrote()).toHaveLength(2));
    expect(s.wrote()[1].body).toEqual({ settings: { ...room.settings, max_message_chars: 12000, max_chain_depth: 9 } });
    expect(size).toHaveValue(12000);
  });

  it("fechar o painel logo depois de mexer no deslizante ainda grava o limite", async () => {
    const s = server();
    const props = {
      room: room as Room | null, members: [owner, grok], highlight: null,
      onTogglePause: vi.fn(), onRoomSaved: vi.fn(), onInvite: vi.fn(), onError: vi.fn(),
    };
    const view = render(
      <Providers>
        <Inspector {...props} />
      </Providers>,
    );
    fireEvent.change(screen.getByRole("slider", { name: t.inspector.chain }), { target: { value: "3" } });
    view.unmount();
    await waitFor(() => expect(s.wrote()).toHaveLength(1));
    expect(s.wrote()[0].body).toEqual({ settings: { ...room.settings, max_chain_depth: 3 } });
  });

  it("tamanho de mensagem fora da faixa não é gravado", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    const size = screen.getByRole("spinbutton", { name: t.settings.max_message_chars });
    await user.clear(size);
    await user.type(size, "50");
    await user.tab();
    expect(s.wrote()).toEqual([]);
    expect(size).toHaveAttribute("aria-invalid", "true");
    await user.clear(size);
    await user.type(size, "12000");
    await user.tab();
    await waitFor(() => expect(s.wrote()).toHaveLength(1));
    expect(s.wrote()[0].body).toEqual({ settings: { ...room.settings, max_message_chars: 12000 } });
  });

  it("pausar um bot continua disponível na lista", async () => {
    const user = userEvent.setup();
    const props = show();
    await user.click(screen.getByRole("button", { name: `${t.room.pauseBot} Grok Bot` }));
    expect(props.onTogglePause).toHaveBeenCalledWith(grok);
  });

  it("sala sem bots oferece convidar", async () => {
    const user = userEvent.setup();
    const props = show({ members: [owner] });
    expect(screen.getByText(t.room.noBots)).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: t.room.addBot })[0]);
    expect(props.onInvite).toHaveBeenCalled();
  });

  it("30 bots com nomes longos: todos aparecem, cada um com seu botão de pausa", () => {
    const many = Array.from({ length: 30 }, (_, i) => bot(10 + i, `Bot de nome comprido demais para caber na coluna ${String(i).padStart(2, "0")}`, `bot${i}`));
    show({ members: [owner, ...many] });
    const list = screen.getByRole("list", { name: t.inspector.bots });
    expect(within(list).getAllByRole("button", { name: new RegExp(`^${t.room.pauseBot} `) })).toHaveLength(30);
  });

  it("destaque esmaece os bots de outros fabricantes", () => {
    show({ members: [owner, grok, bot(6, "Muse", "muse", { provider: "muse" })], highlight: "xai" });
    const items = within(screen.getByRole("list", { name: t.inspector.bots })).getAllByRole("listitem");
    expect(items.map((li) => li.classList.contains("is-dim"))).toEqual([false, true]);
  });

  it("mudança vinda de outro aparelho atualiza os controles", () => {
    const { rerender } = render(
      <Providers>
        <Inspector room={room} members={[owner]} highlight={null} onTogglePause={() => undefined} onRoomSaved={() => undefined} onInvite={() => undefined} onError={() => undefined} />
      </Providers>,
    );
    rerender(
      <Providers>
        <Inspector room={{ ...room, settings: { ...room.settings, max_chain_depth: 12 } }} members={[owner]} highlight={null} onTogglePause={() => undefined} onRoomSaved={() => undefined} onInvite={() => undefined} onError={() => undefined} />
      </Providers>,
    );
    expect(screen.getByRole("slider", { name: t.inspector.chain })).toHaveValue("12");
  });
});
