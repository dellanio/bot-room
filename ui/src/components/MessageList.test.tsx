import { render, screen } from "@testing-library/react";
import { MessageList } from "./MessageList";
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
    expect(container.querySelector('img:not([data-avatar]), script, a[href^="javascript"]')).toBeNull();
    expect((window as unknown as Record<string, unknown>).__x).toBeUndefined();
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
});
