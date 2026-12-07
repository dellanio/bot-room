import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import { bot, owner } from "../test-utils";
import { Composer } from "./Composer";

const members = [owner, bot(5, "Grok Bot", "grok", { provider: "xai" }), bot(6, "Muse", "muse")];

describe("Composer", () => {
  it("atalho insere a menção no cursor e mantém o foco", async () => {
    const user = userEvent.setup();
    render(<Composer members={members} maxChars={8000} onSend={async () => undefined} />);
    const box = screen.getByRole("textbox");
    await user.type(box, "oi");
    await user.click(screen.getByRole("button", { name: "@grok" }));
    expect(box).toHaveValue("oi @grok ");
    expect(box).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "@muse" }));
    expect(box).toHaveValue("oi @grok @muse ");
  });

  it("@todos vem primeiro e só bots viram atalho", () => {
    render(<Composer members={members} maxChars={8000} onSend={async () => undefined} />);
    const chips = within(screen.getByRole("group", { name: t.room.mentionChips })).getAllByRole("button");
    expect(chips.map((c) => c.textContent)).toEqual(["@todos", "@grok", "@muse"]);
  });

  it("o atalho numa caixa vazia não põe espaço na frente", async () => {
    const user = userEvent.setup();
    render(<Composer members={members} maxChars={8000} onSend={async () => undefined} />);
    await user.click(screen.getByRole("button", { name: "@todos" }));
    expect(screen.getByRole("textbox")).toHaveValue("@todos ");
  });

  it("guarda o rascunho de cada sala ao trocar de aba", async () => {
    const user = userEvent.setup();
    const props = { members, maxChars: 8000, onSend: async () => undefined };
    const { rerender } = render(<Composer {...props} roomId={1} />);
    const box = screen.getByRole("textbox");
    await user.type(box, "ideia para a geral");
    rerender(<Composer {...props} roomId={2} />);
    expect(box).toHaveValue("");
    await user.type(box, "outra");
    rerender(<Composer {...props} roomId={1} />);
    expect(box).toHaveValue("ideia para a geral");
  });

  it("recebe uma menção pedida de fora, como o clique na árvore de bots", () => {
    const props = { members, maxChars: 8000, onSend: async () => undefined, roomId: 1 };
    const { rerender } = render(<Composer {...props} />);
    rerender(<Composer {...props} mention={{ handle: "grok", n: 1 }} />);
    expect(screen.getByRole("textbox")).toHaveValue("@grok ");
    rerender(<Composer {...props} mention={{ handle: "muse", n: 2 }} />);
    expect(screen.getByRole("textbox")).toHaveValue("@grok @muse ");
  });
});
