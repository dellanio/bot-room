import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Route, Routes } from "react-router-dom";
import { bridge } from "../desktop";
import { t } from "../strings";
import { Providers, fakeFetch, json } from "../test-utils";
import { Manage } from "./Manage";

const WEB = "http://meu-pc.tail1a2b3c.ts.net:8780";

/** `local`: a página foi aberta na própria máquina do servidor. `refuse`: resposta da troca de senha. */
function server(status = 200, local = true, refuse?: { status: number; error: string; message?: string }) {
  return fakeFetch((c) => {
    if (c.method === "GET" && c.url === "/api/v1/about") return status === 200 ? json({ version: "0.3.2", web_url: WEB, local }) : json({ error: "internal" }, status);
    if (c.method === "PUT" && c.url === "/api/v1/password") return refuse ? json({ error: refuse.error, message: refuse.message }, refuse.status) : new Response(null, { status: 204 });
    return undefined;
  });
}

const passwordForm = () => within(screen.getByRole("region", { name: t.general.password }));

function show() {
  render(
    <Providers path="/geral">
      <Routes>
        <Route path="/geral" element={<Manage tab="general" />} />
      </Routes>
    </Providers>,
  );
}

/** O painel de desktop responde com um evento na janela. */
function desktopSays(autostart: boolean) {
  act(() => {
    window.dispatchEvent(new CustomEvent("botroom-desktop", { detail: { autostart } }));
  });
}

let asked: string[] = [];

beforeEach(() => {
  asked = [];
  vi.spyOn(bridge, "go").mockImplementation((url) => void asked.push(url));
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  delete window.__BOTROOM_DESKTOP;
});

describe("aba Geral", () => {
  it("é a primeira aba e mostra a versão instalada", async () => {
    server();
    show();
    const tabs = within(screen.getByRole("navigation", { name: t.manage.sections })).getAllByRole("link");
    expect(tabs[0]).toHaveTextContent(t.manage.general);
    expect(tabs[0]).toHaveAttribute("aria-current", "page");
    expect(await screen.findByText("0.3.2")).toBeInTheDocument();
  });

  it("a última linha credita o autor, com o @ levando ao perfil dele", async () => {
    server();
    show();
    const link = screen.getByRole("link", { name: "@dellanioz" });
    expect(link).toHaveAttribute("href", "https://x.com/dellanioz");
    expect(link).toHaveAttribute("target", "_blank");
    const credit = link.closest("p");
    expect(credit).toHaveTextContent(t.general.credit.replace("{author}", "@dellanioz"));
    const page = credit?.parentElement;
    expect(page?.lastElementChild).toBe(credit);
  });

  it("no navegador, iniciar com o sistema e abrir a pasta ficam fora de alcance", async () => {
    server();
    show();
    const sw = screen.getByRole("switch", { name: t.general.autostart });
    expect(sw).toBeDisabled();
    expect(screen.getAllByText(t.general.desktopOnly)).toHaveLength(2);
    expect(screen.getByRole("button", { name: t.general.openFolder })).toBeDisabled();
    expect(await screen.findByText("0.3.2")).toBeInTheDocument();
    expect(asked).toEqual([]);
  });

  it("no painel de desktop, pergunta o estado e liga ou desliga o início com o sistema", async () => {
    window.__BOTROOM_DESKTOP = true;
    server();
    const user = userEvent.setup();
    show();
    const sw = screen.getByRole("switch", { name: t.general.autostart });
    expect(asked).toEqual(["https://app.botroom.invalid/state"]);
    // enquanto o painel não responde, o interruptor não promete nada
    expect(sw).toBeDisabled();
    expect(screen.queryByText(t.general.desktopOnly)).toBeNull();

    desktopSays(false);
    expect(sw).toBeEnabled();
    expect(sw).toHaveAttribute("aria-checked", "false");

    await user.click(sw);
    expect(asked.at(-1)).toBe("https://app.botroom.invalid/autostart/on");
    // só muda quando o painel confirma
    expect(sw).toHaveAttribute("aria-checked", "false");
    desktopSays(true);
    expect(sw).toHaveAttribute("aria-checked", "true");

    await user.click(sw);
    expect(asked.at(-1)).toBe("https://app.botroom.invalid/autostart/off");
  });

  it("no painel de desktop, o botão abre a pasta de dados", async () => {
    window.__BOTROOM_DESKTOP = true;
    server();
    const user = userEvent.setup();
    show();
    const open = screen.getByRole("button", { name: t.general.openFolder });
    // o botão abre a pasta direto: o caminho não aparece escrito na tela
    expect(open.closest("section")?.querySelector("code")).toBeNull();
    await user.click(open);
    expect(asked.at(-1)).toBe("https://app.botroom.invalid/open-data");
  });

  it("mostra o endereço do chat na web e um botão que o abre no navegador", async () => {
    server();
    show();
    const section = within(await screen.findByRole("region", { name: t.general.web }));
    expect(await section.findByText(WEB)).toBeInTheDocument();
    const open = section.getByRole("link", { name: t.general.webOpen });
    expect(open).toHaveAttribute("href", WEB);
    expect(open).toHaveAttribute("target", "_blank");
    expect(section.getByRole("button", { name: t.common.copy })).toBeInTheDocument();
  });

  it("na máquina do servidor, troca a senha sem pedir a atual", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    await screen.findByText("0.3.2");
    const form = passwordForm();
    expect(form.queryByLabelText(t.general.passwordCurrent)).toBeNull();
    await user.type(form.getByLabelText(t.general.passwordNew), "senha-nova-123");
    await user.type(form.getByLabelText(t.general.passwordConfirm), "senha-nova-123");
    await user.click(form.getByRole("button", { name: t.general.passwordChange }));
    expect(await form.findByText(t.general.passwordChanged)).toBeInTheDocument();
    expect(s.wrote()).toEqual([{ method: "PUT", url: "/api/v1/password", body: { password: "senha-nova-123" } }]);
    // os campos esvaziam: a senha não fica na tela
    expect(form.getByLabelText(t.general.passwordNew)).toHaveValue("");
  });

  it("de outra máquina, pede a senha atual e mostra quando ela está errada", async () => {
    const s = server(200, false, { status: 403, error: "wrong_password", message: "A senha atual está incorreta." });
    const user = userEvent.setup();
    show();
    await screen.findByText("0.3.2");
    const form = passwordForm();
    await user.type(form.getByLabelText(t.general.passwordCurrent), "errada123");
    await user.type(form.getByLabelText(t.general.passwordNew), "senha-nova-123");
    await user.type(form.getByLabelText(t.general.passwordConfirm), "senha-nova-123");
    await user.click(form.getByRole("button", { name: t.general.passwordChange }));
    expect(await form.findByRole("alert")).toHaveTextContent("A senha atual está incorreta.");
    expect(s.wrote()[0]?.body).toEqual({ current: "errada123", password: "senha-nova-123" });
    expect(form.queryByText(t.general.passwordChanged)).toBeNull();
  });

  it("não manda senha curta nem confirmação diferente", async () => {
    const s = server();
    const user = userEvent.setup();
    show();
    await screen.findByText("0.3.2");
    const form = passwordForm();
    await user.type(form.getByLabelText(t.general.passwordNew), "curta");
    await user.type(form.getByLabelText(t.general.passwordConfirm), "curta");
    await user.click(form.getByRole("button", { name: t.general.passwordChange }));
    expect(form.getByRole("alert")).toHaveTextContent(t.general.passwordShort);
    await user.clear(form.getByLabelText(t.general.passwordNew));
    await user.type(form.getByLabelText(t.general.passwordNew), "senha-nova-123");
    await user.click(form.getByRole("button", { name: t.general.passwordChange }));
    expect(form.getByRole("alert")).toHaveTextContent(t.general.passwordMismatch);
    expect(s.wrote()).toEqual([]);
  });

  it("sem resposta do servidor, avisa e ainda mostra o resto", async () => {
    server(500);
    show();
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent(t.general.aboutFailed));
    expect(screen.getByRole("switch", { name: t.general.autostart })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "@dellanioz" })).toBeInTheDocument();
  });

  it("o idioma é escolhido aqui, e a troca vai para o servidor", async () => {
    const hub = server();
    show();
    const select = await screen.findByRole("combobox", { name: t.lang.label });
    await userEvent.selectOptions(select, "es");
    await waitFor(() => expect(hub.calls.some((c) => c.method === "PUT" && c.url === "/api/v1/lang")).toBe(true));
  });

  it("a aba Servidor não repete o campo de idioma", async () => {
    server();
    render(
      <Providers path="/servidor">
        <Routes>
          <Route path="/servidor" element={<Manage tab="server" />} />
        </Routes>
      </Providers>,
    );
    await screen.findByRole("heading", { name: t.manage.session });
    expect(screen.queryByRole("combobox", { name: t.lang.label })).not.toBeInTheDocument();
  });
});
