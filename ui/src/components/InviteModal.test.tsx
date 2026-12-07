import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import { Providers, bot, fakeFetch, json } from "../test-utils";
import { InviteModal } from "./InviteModal";

const TOKEN = "br_SEGREDO0123456789abcdefghijklmnopqrstuv";

function server(status = 201) {
  return fakeFetch((c) => {
    if (c.method !== "POST" || c.url !== "/api/v1/bots") return undefined;
    if (status !== 201) return json({ error: "handle_taken" }, status);
    const b = c.body as { name: string; handle: string };
    return json(
      { bot: bot(9, b.name, b.handle), token: TOKEN, invite: `CONVITE PARA A SALA BOTROOM\nSeu token: ${TOKEN}\n`, invite_no_token: "CONVITE PARA A SALA BOTROOM, token em BOTROOM_TOKEN", invite_url: "/invite/abc" },
      201,
    );
  });
}

function show(onClose = vi.fn()) {
  render(
    <Providers>
      <InviteModal roomId={1} onClose={onClose} />
    </Providers>,
  );
  return onClose;
}

afterEach(() => vi.unstubAllGlobals());

describe("InviteModal", () => {
  it("cria o bot com o fabricante escolhido na sala aberta e mostra as duas formas do convite", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    expect(screen.getByText(t.invite.pending)).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Grok" }));
    expect(screen.getByRole("textbox", { name: t.bots.name })).toHaveValue("Grok");
    await user.click(screen.getByRole("button", { name: t.bots.create }));

    const invite = (await screen.findByDisplayValue(/CONVITE PARA A SALA/)) as HTMLTextAreaElement;
    expect(invite.value).toContain(TOKEN);
    expect(s.wrote()).toEqual([{ method: "POST", url: "/api/v1/bots", body: { name: "Grok", handle: "grok", description: "", provider: "xai", room_ids: [1] } }]);
    expect(screen.getByText(t.invite.warning)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: new RegExp(t.invite.modeSplit) })).toBeInTheDocument();
    expect(screen.queryByText(t.invite.pending)).toBeNull();
  });

  it("descobre o tipo pelo nome digitado e cria o bot com ele", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    await user.type(screen.getByRole("textbox", { name: t.bots.name }), "Grok Bot");
    expect(screen.getByRole("radio", { name: "Grok" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    await screen.findByDisplayValue(/CONVITE PARA A SALA/);
    expect(s.wrote()[0].body).toMatchObject({ name: "Grok Bot", handle: "grok-bot", provider: "xai" });
  });

  it("o palpite não troca o tipo que a pessoa escolheu", async () => {
    server();
    const user = userEvent.setup();
    show();
    await user.click(screen.getByRole("radio", { name: "Hermes" }));
    const name = screen.getByRole("textbox", { name: t.bots.name });
    await user.clear(name);
    await user.type(name, "Grok Bot");
    expect(screen.getByRole("radio", { name: "Hermes" })).toBeChecked();
  });

  it("sem conseguir descobrir o tipo, pergunta antes de criar; Genérico é uma resposta válida", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    await user.type(screen.getByRole("textbox", { name: t.bots.name }), "Atlas");
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    expect(await screen.findByText(t.bots.typeAsk)).toBeInTheDocument();
    expect(s.wrote()).toEqual([]);
    await user.click(screen.getByRole("tab", { name: t.bots.pickerOther }));
    await user.click(screen.getByRole("radio", { name: "Genérico" }));
    expect(screen.queryByText(t.bots.typeAsk)).toBeNull();
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    await screen.findByDisplayValue(/CONVITE PARA A SALA/);
    expect(s.wrote()[0].body).toMatchObject({ name: "Atlas", provider: "other" });
  });

  it("o nome sugerido não atropela o que a pessoa digitou", async () => {
    server();
    const user = userEvent.setup();
    show();
    await user.type(screen.getByRole("textbox", { name: t.bots.name }), "Meu Bot");
    await user.click(screen.getByRole("radio", { name: "Anthropic" }));
    expect(screen.getByRole("textbox", { name: t.bots.name })).toHaveValue("Meu Bot");
  });

  it("trocar de fabricante com o nome intocado troca a sugestão", async () => {
    server();
    const user = userEvent.setup();
    show();
    const name = screen.getByRole("textbox", { name: t.bots.name });
    await user.click(screen.getByRole("radio", { name: "Grok" }));
    expect(name).toHaveValue("Grok");
    await user.click(screen.getByRole("radio", { name: "Google" }));
    expect(name).toHaveValue("Gemini");
    await user.click(screen.getByRole("tab", { name: t.bots.pickerOther }));
    await user.click(screen.getByRole("radio", { name: "Genérico" }));
    expect(name).toHaveValue("");
  });

  it("separa os principais dos outros e a busca procura nos dois, pelo bot ou pelo fabricante", async () => {
    server();
    const user = userEvent.setup();
    show();
    const names = () => screen.getAllByRole("radio").map((r) => r.parentElement?.textContent);
    expect(screen.getByRole("tab", { name: t.bots.pickerMain })).toHaveAttribute("aria-selected", "true");
    expect(names().slice(0, 5)).toEqual(["Muse", "Grok", "Dotz", "Claude Duet", "Google"]);
    expect(names()).toHaveLength(24);
    await user.click(screen.getByRole("tab", { name: t.bots.pickerOther }));
    expect(names()).toHaveLength(66);
    expect(names()).toContain("Claude Cowork");
    const search = screen.getByRole("searchbox", { name: t.bots.pickerSearch });
    await user.type(search, "anthropic");
    expect(names()).toEqual(["Claude Duet", "Anthropic", "Claude Cowork"]);
    await user.clear(search);
    await user.type(search, "zzz");
    expect(screen.queryAllByRole("radio")).toHaveLength(0);
    expect(screen.getByText(t.bots.pickerEmpty)).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: t.bots.pickerMain }));
    expect(search).toHaveValue("");
    expect(names()).toHaveLength(24);
  });

  it("depois de criado só fecha pelo botão de conclusão, e o formulário trava", async () => {
    server();
    const user = userEvent.setup();
    const onClose = show();
    expect(screen.getByRole("button", { name: t.common.close })).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Muse" }));
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    await screen.findByDisplayValue(/CONVITE PARA A SALA/);
    expect(screen.queryByRole("button", { name: t.common.close })).toBeNull();
    expect(screen.getByRole("textbox", { name: t.bots.name })).toBeDisabled();
    expect(screen.queryByRole("button", { name: t.bots.create })).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: t.invite.done }));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("apelido em uso mostra o erro e não fecha", async () => {
    server(409);
    const user = userEvent.setup();
    const onClose = show();
    await user.click(screen.getByRole("radio", { name: "Dotz" }));
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    expect(await screen.findByText(t.bots.handleTaken)).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByText(t.invite.pending)).toBeInTheDocument();
  });

  it("sem nome não cria", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    await user.click(screen.getByRole("button", { name: t.bots.create }));
    await waitFor(() => expect(s.wrote()).toEqual([]));
  });
});
