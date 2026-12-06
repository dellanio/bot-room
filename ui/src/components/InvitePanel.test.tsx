import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import { InvitePanel } from "./InvitePanel";

const TOKEN = "br_SEGREDO0123456789";
const props = {
  invite: `CONVITE\nSeu token: ${TOKEN}\n`,
  inviteNoToken: "CONVITE\nSeu token está em $BOTROOM_TOKEN\n",
  token: TOKEN,
};

describe("InvitePanel", () => {
  it("começa na forma simples: um texto só, com o token dentro", () => {
    render(<InvitePanel {...props} />);
    expect(screen.getByRole("radio", { name: new RegExp(t.invite.modeSimple) })).toBeChecked();
    expect((screen.getByLabelText(t.invite.textLabel) as HTMLTextAreaElement).value).toContain(TOKEN);
    expect(screen.queryByLabelText(t.invite.tokenLabel)).toBeNull();
  });

  it("na forma segura o token fica num campo próprio e sai do texto", async () => {
    const user = userEvent.setup();
    render(<InvitePanel {...props} />);
    await user.click(screen.getByRole("radio", { name: new RegExp(t.invite.modeSplit) }));

    const token = screen.getByLabelText(t.invite.tokenLabel) as HTMLInputElement;
    expect(token.value).toBe(TOKEN);
    expect(token).toHaveAttribute("readonly");
    const text = screen.getByLabelText(t.invite.textLabel) as HTMLTextAreaElement;
    expect(text.value).not.toContain(TOKEN);
    expect(text.value).toContain("BOTROOM_TOKEN");
    expect(screen.getByRole("button", { name: t.invite.copyToken })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: t.invite.copy })).toBeInTheDocument();
  });
});
