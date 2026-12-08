import { act, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import userEvent from "@testing-library/user-event";
import { Room } from "../pages/Room";
import { t } from "../strings";
import { Providers, bot, fakeFetch, fakeViewport, json, owner, room } from "../test-utils";
import { Drawer } from "./Drawer";
import { Rail } from "./Rail";
import { TopBar } from "./TopBar";

const grok = bot(5, "Grok Bot", "grok", { provider: "xai" });
const claude = bot(6, "Claude", "claude", { provider: "anthropic", status: "away" });
const outro = bot(7, "Atlas", "atlas"); // nome fora do catálogo: fica em Genérico
const codigo = { ...room, id: 2, slug: "codigo", name: "Código" };

function server() {
  return fakeFetch((c) => {
    if (c.method !== "GET") return undefined;
    if (c.url === "/api/v1/rooms") return json([room, codigo]);
    if (c.url === "/api/v1/bots") return json([grok, claude, outro]);
    if (/\/rooms\/\d+\/members$/.test(c.url)) return json([owner, grok, claude]);
    if (/\/rooms\/\d+\/messages/.test(c.url)) return json([]);
    return undefined;
  });
}

afterEach(() => {
  vi.unstubAllGlobals();
  localStorage.clear();
  sessionStorage.clear();
});

describe("casca", () => {
  it("bot sem tipo gravado entra no trilho pelo tipo descoberto no nome, não em Genérico", () => {
    const semTipo = { ...grok, id: 77, name: "Grok Bot", handle: "gb", provider: "other" as const };
    render(
      <Providers>
        <Rail bots={[semTipo]} selected={null} onSelect={() => undefined} onInvite={() => undefined} />
      </Providers>,
    );
    const labels = within(screen.getByRole("navigation", { name: t.shell.makers })).getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(labels).toContain(t.shell.makerTip("Grok", semTipo.status === "online" ? 1 : 0));
    expect(labels.some((l) => l?.startsWith("Genérico"))).toBe(false);
  });

  it("trilho mostra só fabricantes com bot, na ordem, e marca o escolhido", async () => {
    const onSelect = vi.fn();
    const user = userEvent.setup();
    render(
      <Providers>
        <Rail bots={[outro, claude, grok]} selected="xai" onSelect={onSelect} onInvite={() => undefined} />
      </Providers>,
    );
    const nav = screen.getByRole("navigation", { name: t.shell.makers });
    const pressable = within(nav).getAllByRole("button").filter((b) => b.hasAttribute("aria-pressed"));
    expect(pressable.map((b) => b.getAttribute("aria-label"))).toEqual([
      t.shell.allBots,
      t.shell.makerTip("Grok", 1),
      t.shell.makerTip("Anthropic", 0),
      t.shell.makerTip("Genérico", 1),
    ]);
    expect(pressable.map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "true", "false", "false"]);
    await user.click(pressable[2]);
    expect(onSelect).toHaveBeenCalledWith("anthropic");
    await user.click(pressable[1]);
    expect(onSelect).toHaveBeenLastCalledWith(null);
  });

  it("gaveta modal abre e fecha com o botão", async () => {
    const onClose = vi.fn();
    const user = userEvent.setup();
    render(
      <Drawer side="left" modal open onClose={onClose} label="Salas">
        <p>conteúdo</p>
      </Drawer>,
    );
    const dialog = screen.getByRole("dialog", { name: "Salas" });
    await user.click(within(dialog).getByRole("button", { name: t.common.close }));
    expect(onClose).toHaveBeenCalled();
  });

  it("fechar a gaveta devolve o foco ao botão que a abriu", async () => {
    const user = userEvent.setup();
    function Page() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" onClick={() => setOpen(true)}>
            abrir
          </button>
          <Drawer side="left" modal open={open} onClose={() => setOpen(false)} label="Salas">
            <p>conteúdo</p>
          </Drawer>
        </>
      );
    }
    render(<Page />);
    const opener = screen.getByRole("button", { name: "abrir" });
    await user.click(opener);
    await user.click(within(screen.getByRole("dialog", { name: "Salas" })).getByRole("button", { name: t.common.close }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it("gaveta modal fechada não deixa nada na tela", () => {
    const { container } = render(
      <Drawer side="right" modal open={false} onClose={() => undefined} label="Painel">
        <p>conteúdo</p>
      </Drawer>,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("gaveta não modal é uma coluna sempre visível", () => {
    render(
      <Drawer side="right" modal={false} open={false} onClose={() => undefined} label="Painel">
        <p>conteúdo</p>
      </Drawer>,
    );
    expect(screen.getByText("conteúdo")).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("complementary", { name: "Painel" })).toBeInTheDocument();
  });

  it("largura estreita: sem trilho fixo; o botão de salas abre a gaveta e escolher sala fecha", async () => {
    fakeViewport(400);
    server();
    const user = userEvent.setup();
    render(
      <Providers>
        <Room />
      </Providers>,
    );
    await screen.findByRole("heading", { name: /Geral/ });
    expect(screen.queryByRole("navigation", { name: t.shell.makers })).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();

    await user.click(screen.getByRole("button", { name: t.shell.showRooms }));
    const dialog = screen.getByRole("dialog", { name: t.room.rooms });
    expect(within(dialog).getByRole("navigation", { name: t.shell.makers })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /^Código/ }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByRole("heading", { name: /^Código/ })).toBeInTheDocument();
  });

  it("alargar a janela com gaveta aberta fecha a gaveta", async () => {
    const viewport = fakeViewport(400);
    server();
    const user = userEvent.setup();
    render(
      <Providers>
        <Room />
      </Providers>,
    );
    await screen.findByRole("heading", { name: /Geral/ });
    await user.click(screen.getByRole("button", { name: t.shell.toggleInspector }));
    expect(screen.getByRole("dialog", { name: t.shell.inspector })).toBeInTheDocument();
    act(() => viewport.set(1440));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(screen.getByRole("navigation", { name: t.shell.makers })).toBeInTheDocument();
    expect(screen.getByRole("complementary", { name: t.shell.inspector })).toBeInTheDocument();
  });

  it("tela larga: o botão do inspetor esconde e mostra a coluna, e a escolha fica guardada", async () => {
    fakeViewport(1440);
    server();
    const user = userEvent.setup();
    render(
      <Providers>
        <Room />
      </Providers>,
    );
    await screen.findByRole("heading", { name: /Geral/ });
    expect(screen.getByRole("complementary", { name: t.shell.inspector })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: t.shell.toggleInspector }));
    expect(screen.queryByRole("complementary", { name: t.shell.inspector })).toBeNull();
    expect(localStorage.getItem("botroom.inspector")).toBe("off");
  });

  it("barra mostra o endereço e o estado da conexão, e o brilho liga e desliga", async () => {
    const user = userEvent.setup();
    render(
      <Providers>
        <TopBar />
      </Providers>,
    );
    const status = screen.getByRole("status");
    expect(status).toHaveTextContent(location.host);
    expect(status).toHaveTextContent(t.conn.reconnecting);
    const glow = screen.getByRole("button", { name: t.shell.glow });
    expect(glow).toHaveAttribute("aria-pressed", "true");
    await user.click(glow);
    expect(glow).toHaveAttribute("aria-pressed", "false");
    expect(document.documentElement.dataset.glow).toBe("off");
    expect(localStorage.getItem("botroom.glow")).toBe("off");
  });
  it("barra mostra o endereço da rede Tailscale e copia o endereço inteiro", async () => {
    const user = userEvent.setup();
    fakeFetch((c) => (c.url === "/api/v1/diag" ? json({ tailscale: {}, server: { public_url: "http://maquina.rede.ts.net:8780" } }) : undefined));
    render(
      <Providers>
        <TopBar />
      </Providers>,
    );
    expect(await screen.findByText("maquina.rede.ts.net:8780")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: t.shell.copyAddress }));
    expect(await navigator.clipboard.readText()).toBe("http://maquina.rede.ts.net:8780");
    expect(await screen.findByRole("button", { name: t.common.copied })).toBeInTheDocument();
  });

  it("sem diagnóstico a barra fica com o endereço da página, e o nome vem com o ícone do app", async () => {
    const s = fakeFetch(() => undefined);
    const { container } = render(
      <Providers>
        <TopBar />
      </Providers>,
    );
    await waitFor(() => expect(s.calls.some((c) => c.url === "/api/v1/diag")).toBe(true));
    expect(screen.getByRole("status")).toHaveTextContent(location.host);
    expect(container.querySelector(".brand img")).toHaveAttribute("src", "/favicon-192.png");
    expect(container.querySelector(".brand")).toHaveTextContent(t.app);
  });
});
