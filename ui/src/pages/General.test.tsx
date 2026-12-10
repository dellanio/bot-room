import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Route, Routes } from "react-router-dom";
import { bridge } from "../desktop";
import { t } from "../strings";
import { Providers, fakeFetch, json } from "../test-utils";
import { Manage } from "./Manage";

function server(status = 200) {
  return fakeFetch((c) => {
    if (c.method === "GET" && c.url === "/api/v1/about") return status === 200 ? json({ version: "0.3.2" }) : json({ error: "internal" }, status);
    return undefined;
  });
}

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

  it("sem resposta do servidor, avisa e ainda mostra o resto", async () => {
    server(500);
    show();
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent(t.general.aboutFailed));
    expect(screen.getByRole("switch", { name: t.general.autostart })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "@dellanioz" })).toBeInTheDocument();
  });
});
