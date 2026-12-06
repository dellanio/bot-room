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
});
