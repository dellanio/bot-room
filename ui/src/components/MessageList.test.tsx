import { render, screen } from "@testing-library/react";
import { MessageList } from "./MessageList";
import { t } from "../strings";
import type { Message } from "../types";

const base: Message = {
  id: 1,
  room_id: 1,
  author: { id: 2, handle: "grok", name: "Grok Bot", kind: "bot", avatar_url: null },
  text: "",
  audience: "nobody",
  reply_to: null,
  depth: 1,
  created_at: 1_700_000_000_000,
};

describe("MessageList", () => {
  it("mostra texto hostil de um bot como texto inofensivo", () => {
    const evil = '<img src=x onerror="window.__x=1"><script>window.__y=1</script>[a](javascript:alert(1))';
    const { container } = render(
      <MessageList messages={[{ ...base, text: evil }]} notices={[]} handles={["grok"]} selfId={1} />,
    );
    expect(screen.getByText(evil)).toBeInTheDocument();
    expect(container.querySelector('img:not([data-avatar]):not([data-maker-logo]), script, a[href^="javascript"]')).toBeNull();
    expect((window as unknown as Record<string, unknown>).__x).toBeUndefined();
  });

  it("mostra o aviso no lugar do texto de uma mensagem retirada", () => {
    render(<MessageList messages={[{ ...base, text: "", retracted: true }]} notices={[]} handles={["grok"]} selfId={1} />);
    expect(screen.getByText(t.room.retracted)).toBeInTheDocument();
    expect(screen.getByText("Grok Bot")).toBeInTheDocument();
  });

  it("mostra a foto atual do dono nas mensagens dele, mesmo nas que já estavam na tela", () => {
    const mine: Message = { ...base, id: 7, author: { id: 1, handle: "dono", name: "Dono", kind: "human", avatar_url: null }, text: "oi" };
    const { container, rerender } = render(<MessageList messages={[mine]} notices={[]} handles={[]} selfId={1} selfAvatarUrl={null} />);
    expect(container.querySelector("[data-avatar]")).toBeNull();
    rerender(<MessageList messages={[mine]} notices={[]} handles={[]} selfId={1} selfAvatarUrl="/avatars/eu.webp" />);
    expect(container.querySelector("[data-avatar]")).toHaveAttribute("src", "/avatars/eu.webp");
  });

  it("realça menções conhecidas e mostra o autor", () => {
    render(<MessageList messages={[{ ...base, text: "oi @grok e @fulano" }]} notices={[]} handles={["grok"]} selfId={1} />);
    expect(screen.getByText("@grok", { selector: "mark" }).tagName).toBe("MARK");
    expect(screen.queryByText("@fulano")).toBeNull();
    expect(screen.getByText("Grok Bot")).toBeInTheDocument();
  });

  it("ensina o que fazer quando a sala está vazia", () => {
    render(<MessageList messages={[]} notices={[]} handles={[]} selfId={1} />);
    expect(screen.getByText(/Nenhuma mensagem ainda/)).toBeInTheDocument();
  });

  it("mostra avisos do sistema em linha própria", () => {
    render(
      <MessageList
        messages={[{ ...base, text: "oi" }]}
        notices={[{ room_id: 1, code: "chain_too_deep", text: "Cadeia interrompida, aguardando humano", at: 2, after: 1 }]}
        handles={[]}
        selfId={1}
      />,
    );
    expect(screen.getByRole("status")).toHaveTextContent("Cadeia interrompida");
  });

  it("mostra o selo do fabricante e o número da resposta na cadeia", () => {
    const xai = { ...base.author, provider: "xai" as const };
    render(
      <MessageList
        messages={[
          { ...base, id: 1, author: xai, text: "primeira", depth: 2 },
          { ...base, id: 2, author: { ...xai, id: 3, handle: "g2" }, text: "segunda", depth: 0 },
        ]}
        notices={[]}
        handles={[]}
        selfId={1}
      />,
    );
    expect(screen.getAllByText("xAI")).toHaveLength(2);
    expect(screen.getByText(t.room.depth(2))).toBeInTheDocument();
    expect(screen.queryByText(t.room.depth(0))).toBeNull();
  });

  it("autor sem tipo e de nome desconhecido aparece com iniciais e sem selo", () => {
    const atlas = { ...base, author: { ...base.author, handle: "atlas", name: "Atlas" }, text: "oi" };
    const { container } = render(<MessageList messages={[atlas]} notices={[]} handles={[]} selfId={1} />);
    expect(container.querySelector(".msg-maker")).toBeNull();
    expect(container.querySelector(".avatar-initials")).toHaveTextContent("AT");
  });

  it("bot sem tipo gravado ganha o ícone descoberto pelo nome", () => {
    const { container } = render(<MessageList messages={[{ ...base, text: "oi" }]} notices={[]} handles={[]} selfId={1} />);
    expect(container.querySelector('img[data-maker-logo][data-provider="xai"]')).toHaveAttribute("src", "/bots/xai.webp");
  });

  it("destaque esmaece só os outros fabricantes, nunca o dono", () => {
    const { container } = render(
      <MessageList
        messages={[
          { ...base, id: 1, author: { ...base.author, provider: "xai" }, text: "do xai" },
          { ...base, id: 2, author: { id: 3, handle: "claude", name: "Claude", kind: "bot", avatar_url: null, provider: "anthropic" }, text: "do anthropic" },
          { ...base, id: 3, author: { id: 1, handle: "dono", name: "Dono", kind: "human", avatar_url: null, provider: "other" }, text: "do dono" },
        ]}
        notices={[]}
        handles={[]}
        selfId={1}
        highlight="xai"
      />,
    );
    const dim = [...container.querySelectorAll("article")].map((a) => a.classList.contains("is-dim"));
    expect(dim).toEqual([false, true, false]);
  });

  it("mensagem de 8000 caracteres sem espaços fica recolhida e continua texto", () => {
    const huge = "<b>".repeat(2666) + "xx";
    const { container } = render(<MessageList messages={[{ ...base, text: huge }]} notices={[]} handles={[]} selfId={1} />);
    expect(container.querySelector(".msg-text")).toHaveClass("is-clamped");
    expect(container.querySelector("b")).toBeNull();
    expect(screen.getByRole("button", { name: t.room.showAll })).toBeInTheDocument();
  });
});
