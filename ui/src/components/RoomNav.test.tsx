import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import type { Member, Room } from "../types";
import { RoomList } from "./RoomList";
import { RoomTabs } from "./RoomTabs";

const settings = { max_chain_depth: 6, bot_msgs_per_min: 6, room_msgs_per_min: 30, max_message_chars: 8000, bots_can_mention_all: false, human_unaddressed_is_all: true };
const room = (id: number, name: string): Room => ({ id, slug: name.toLowerCase(), name, settings, paused: false, created_at: 0 });
const bot = (id: number, name: string, rooms: number[], extra: Partial<Member> = {}): Member => ({
  id, kind: "bot", name, handle: name.toLowerCase(), description: "", paused: false, has_token: true, entry_mode: null,
  last_seen_at: null, last_error: null, avatar_url: null, provider: "other", created_at: 0, status: "online", rooms, ...extra,
});
const rooms = [room(1, "Geral"), room(2, "Arquitetura"), room(3, "Brainstorm")];
const bots = [bot(10, "Grok", [1, 3], { provider: "xai" }), bot(11, "Muse", [1], { provider: "muse", status: "paused" }), bot(12, "Hermes", [2])];

beforeEach(() => localStorage.clear());

describe("árvore de salas", () => {
  const show = (over: Partial<Parameters<typeof RoomList>[0]> = {}) => {
    const props = { rooms, roomId: 1, bots, onPick: vi.fn(), onCreate: vi.fn(), onMention: vi.fn(), onRename: vi.fn(async () => undefined), ...over };
    render(<RoomList {...props} />);
    return props;
  };

  it("mostra quantos bots há em cada sala e abre a árvore da sala atual", () => {
    show();
    expect(screen.getByRole("button", { name: /^Geral/ })).toHaveTextContent("2");
    expect(screen.getByRole("button", { name: /^Arquitetura/ })).toHaveTextContent("1");
    const tree = screen.getByRole("list", { name: t.shell.botsIn("Geral") });
    expect(within(tree).getAllByRole("button").map((b) => b.textContent)).toEqual(["Grok@Online", "Muse@Pausado"]);
    expect(screen.queryByRole("list", { name: t.shell.botsIn("Arquitetura") })).toBeNull();
  });

  it("a seta abre e fecha a árvore sem trocar de sala, e a escolha fica guardada", async () => {
    const user = userEvent.setup();
    const props = show();
    const arrow = screen.getByRole("button", { name: t.shell.toggleTree("Arquitetura") });
    expect(arrow).toHaveAttribute("aria-expanded", "false");
    await user.click(arrow);
    expect(arrow).toHaveAttribute("aria-expanded", "true");
    expect(within(screen.getByRole("list", { name: t.shell.botsIn("Arquitetura") })).getByText("Hermes")).toBeInTheDocument();
    expect(props.onPick).not.toHaveBeenCalled();
    expect(JSON.parse(localStorage.getItem("botroom.tree") ?? "[]")).toEqual([1, 2]);
    await user.click(screen.getByRole("button", { name: t.shell.toggleAllTrees }));
    expect(screen.getAllByRole("list", { name: /^Bots em/ })).toHaveLength(3);
    await user.click(screen.getByRole("button", { name: t.shell.toggleAllTrees }));
    expect(screen.queryAllByRole("list", { name: /^Bots em/ })).toHaveLength(0);
  });

  it("clicar num bot da árvore pede a menção dele na sala em que está", async () => {
    const user = userEvent.setup();
    const props = show();
    await user.click(screen.getByRole("button", { name: t.shell.toggleTree("Brainstorm") }));
    await user.click(within(screen.getByRole("list", { name: t.shell.botsIn("Brainstorm") })).getByRole("button", { name: /Grok/ }));
    expect(props.onMention).toHaveBeenCalledWith(3, "grok");
  });

  it("sala sem bot diz isso", async () => {
    const user = userEvent.setup();
    show({ rooms: [...rooms, room(4, "Vazia")] });
    await user.click(screen.getByRole("button", { name: t.shell.toggleTree("Vazia") }));
    expect(within(screen.getByRole("list", { name: t.shell.botsIn("Vazia") })).getByText(t.shell.treeEmpty)).toBeInTheDocument();
  });

  it("escolher um tipo mostra só as salas em que há bot dele, e esmaece os outros bots", () => {
    show({ rooms: [...rooms, room(4, "Vazia")], highlight: "xai" });
    const names = [...document.querySelectorAll(".room-name")].map((e) => e.textContent);
    expect(names).toEqual(["Geral", "Brainstorm"]);
    expect(screen.getByText(t.shell.roomCount(2))).toBeInTheDocument();
    const tree = screen.getByRole("list", { name: t.shell.botsIn("Geral") });
    expect(within(tree).getByRole("button", { name: /Muse/ })).toHaveClass("is-dim");
    expect(within(tree).getByRole("button", { name: /Grok/ })).not.toHaveClass("is-dim");
  });

  it("tipo cujo bot não está em sala nenhuma diz que não há sala para mostrar", () => {
    show({ bots: [bot(20, "Kimi", [], { provider: "moonshot" })], highlight: "moonshot" });
    expect(document.querySelectorAll(".room-name")).toHaveLength(0);
    expect(screen.getByText(t.shell.filterEmpty)).toBeInTheDocument();
  });
});

describe("renomear sala", () => {
  const show = () => {
    const props = { rooms, roomId: 1, bots, onPick: vi.fn(), onCreate: vi.fn(), onMention: vi.fn(), onRename: vi.fn(async () => undefined) };
    render(<RoomList {...props} />);
    return props;
  };
  const openMenu = () => fireEvent.contextMenu(screen.getByRole("button", { name: /^Arquitetura/ }));

  it("o botão direito na sala abre o menu, e Renomear troca o nome por um campo já preenchido", async () => {
    const user = userEvent.setup();
    const props = show();
    openMenu();
    await user.click(within(screen.getByRole("menu")).getByRole("menuitem", { name: t.room.rename }));
    expect(screen.queryByRole("menu")).toBeNull();
    const field = screen.getByRole("textbox", { name: t.room.renameField("Arquitetura") });
    expect(field).toHaveValue("Arquitetura");
    expect(field).toHaveFocus();
    await user.clear(field);
    await user.type(field, "  Código  {Enter}");
    expect(props.onRename).toHaveBeenCalledWith(2, "Código");
    expect(screen.queryByRole("textbox", { name: t.room.renameField("Arquitetura") })).toBeNull();
    expect(props.onPick).not.toHaveBeenCalled();
  });

  it("Esc desiste, e nome vazio ou igual não chama o servidor", async () => {
    const user = userEvent.setup();
    const props = show();
    openMenu();
    await user.click(screen.getByRole("menuitem", { name: t.room.rename }));
    await user.type(screen.getByRole("textbox"), "x{Escape}");
    expect(screen.queryByRole("textbox")).toBeNull();
    openMenu();
    await user.click(screen.getByRole("menuitem", { name: t.room.rename }));
    await user.keyboard("{Enter}");
    openMenu();
    await user.click(screen.getByRole("menuitem", { name: t.room.rename }));
    await user.clear(screen.getByRole("textbox"));
    await user.keyboard("{Enter}");
    expect(props.onRename).not.toHaveBeenCalled();
  });

  it("F2 na sala também abre a edição, e Esc fecha o menu", async () => {
    const user = userEvent.setup();
    show();
    openMenu();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).toBeNull();
    screen.getByRole("button", { name: /^Geral/ }).focus();
    await user.keyboard("{F2}");
    expect(screen.getByRole("textbox", { name: t.room.renameField("Geral") })).toHaveValue("Geral");
  });
});

describe("abas de salas", () => {
  const show = (over: Partial<Parameters<typeof RoomTabs>[0]> = {}) => {
    const props = { rooms, open: [1, 2], roomId: 1, bots, onPick: vi.fn(), onClose: vi.fn(), onCreate: vi.fn(async () => undefined), ...over };
    render(<RoomTabs {...props} />);
    return props;
  };

  it("mostra uma aba por sala aberta, marca a atual e troca ao clicar", async () => {
    const user = userEvent.setup();
    const props = show();
    const tabs = screen.getAllByRole("tab");
    expect(tabs.map((x) => x.textContent)).toEqual(["Geral· 2 bots", "Arquitetura· 1 bot"]);
    expect(tabs.map((x) => x.getAttribute("aria-selected"))).toEqual(["true", "false"]);
    await user.click(tabs[1]);
    expect(props.onPick).toHaveBeenCalledWith(2);
  });

  it("fecha uma aba pelo x, mas a última aba não tem como fechar", async () => {
    const user = userEvent.setup();
    const props = show();
    await user.click(screen.getByRole("button", { name: t.shell.closeTab("Arquitetura") }));
    expect(props.onClose).toHaveBeenCalledWith(2);
  });

  it("com uma aba só, não há botão de fechar", () => {
    show({ open: [1] });
    expect(screen.queryByRole("button", { name: t.shell.closeTab("Geral") })).toBeNull();
  });

  it("o + reabre uma sala fechada ou cria uma nova", async () => {
    const user = userEvent.setup();
    const props = show();
    await user.click(screen.getByRole("button", { name: t.shell.openTab }));
    const menu = screen.getByRole("menu");
    expect(within(menu).getAllByRole("menuitem").map((x) => x.textContent)).toEqual(["#Brainstorm"]);
    await user.click(within(menu).getByRole("menuitem", { name: /Brainstorm/ }));
    expect(props.onPick).toHaveBeenCalledWith(3);
    expect(screen.queryByRole("menu")).toBeNull();
    await user.click(screen.getByRole("button", { name: t.shell.openTab }));
    await user.type(screen.getByRole("textbox", { name: t.room.newRoomName }), "Lab{Enter}");
    expect(props.onCreate).toHaveBeenCalledWith("Lab");
  });
});
