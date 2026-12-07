import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { App } from "../App";
import { ago } from "../format";
import { Setup } from "../pages/Setup";
import { DEFAULT_LANG, LANGS, currentLang, setLang, t } from "../strings";
import { en } from "./en";
import { es } from "./es";
import { ptBR } from "./pt-BR";
import { zhCN } from "./zh-CN";

const NAME = "meu-pc.tail1a2b3c.ts.net";

const diag = {
  tailscale: { installed: true, running: true, logged_in: true, dns_name: NAME, ip: "100.64.0.5", machines_total: 4, machines_online: 3, problem: null },
  server: { port: 8780, public_url: `http://${NAME}:8780`, service: "running", reachable_via_tailnet: true, firewall_rule: true },
};

/** Servidor de mentira que guarda o idioma; `refuse` faz a troca falhar. */
function fakeServer(lang: string) {
  const state = { lang, refuse: false, puts: [] as string[] };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init?: RequestInit) => {
      const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
      if (url === "/api/v1/diag") return json(diag);
      if (url === "/healthz") return json({ ok: true, version: "0.2.0" });
      if (url === "/api/v1/setup") return json({ needs_setup: true, public_url: diag.server.public_url, lang: state.lang, langs: LANGS.map((l) => l.code) });
      if (url === "/api/v1/lang" && init?.method === "PUT") {
        const asked = (JSON.parse(String(init.body)) as { lang: string }).lang;
        state.puts.push(asked);
        if (state.refuse) return json({ error: "setup_local_only" }, 403);
        state.lang = asked;
        return json({ lang: asked });
      }
      return json({ error: "not_found" }, 404);
    }),
  );
  return state;
}

function showSetup() {
  return render(<Setup publicUrl={diag.server.public_url} startAt={0} onDone={() => undefined} />);
}

afterEach(() => vi.unstubAllGlobals());

describe("idiomas", () => {
  it("default_language_is_english", () => {
    expect(DEFAULT_LANG).toBe("en");
    expect(setLang("klingon")).toBe("en");
    expect(t).toBe(en);
  });

  it("offers_the_four_languages_in_order", () => {
    expect(LANGS.map((l) => l.code)).toEqual(["en", "pt-BR", "es", "zh-CN"]);
    expect(LANGS.map((l) => l.name)).toEqual(["English", "Português (Brasil)", "Español", "简体中文"]);
  });

  it("every_dictionary_has_every_text_filled_in", () => {
    const leaves = (node: unknown, path: string, out: Map<string, unknown>) => {
      if (node !== null && typeof node === "object") {
        for (const [k, v] of Object.entries(node)) leaves(v, `${path}.${k}`, out);
      } else out.set(path, node);
      return out;
    };
    const mold = leaves(en, "t", new Map());
    for (const [code, dict] of Object.entries({ "pt-BR": ptBR, es, "zh-CN": zhCN })) {
      const got = leaves(dict, "t", new Map());
      expect([...got.keys()].sort(), code).toEqual([...mold.keys()].sort());
      for (const [path, value] of got) {
        expect(typeof value, `${code} ${path}`).toBe(typeof mold.get(path));
        if (typeof value === "string") expect(value.trim(), `${code} ${path}`).not.toBe("");
      }
    }
  });

  it("language_is_the_first_field_of_the_first_screen", async () => {
    fakeServer("pt-BR");
    showSetup();
    const select = screen.getByRole("combobox", { name: t.lang.label });
    expect(document.querySelector("input, select, textarea")).toBe(select);
    expect(select).toHaveValue("pt-BR");
    expect([...select.querySelectorAll("option")].map((o) => o.textContent)).toEqual(LANGS.map((l) => l.name));
    await screen.findByText(NAME);
  });

  it("changing_the_language_saves_it_and_switches_the_texts", async () => {
    const server = fakeServer("pt-BR");
    showSetup();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(ptBR.setup.title);
    await userEvent.selectOptions(screen.getByRole("combobox", { name: ptBR.lang.label }), "en");
    expect(await screen.findByRole("combobox", { name: en.lang.label })).toHaveValue("en");
    expect(server.puts).toEqual(["en"]);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(en.setup.title);
    expect(screen.getByRole("button", { name: en.setup.network.next })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: en.setup.stepsLabel })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");
  });

  it("refused_change_keeps_the_language_and_says_so", async () => {
    const server = fakeServer("pt-BR");
    server.refuse = true;
    showSetup();
    await userEvent.selectOptions(screen.getByRole("combobox", { name: ptBR.lang.label }), "es");
    expect(await screen.findByRole("alert")).toHaveTextContent(ptBR.lang.saveFailed);
    expect(currentLang()).toBe("pt-BR");
    expect(screen.getByRole("combobox", { name: ptBR.lang.label })).toHaveValue("pt-BR");
  });

  it("panel_opens_in_the_language_the_server_reports", async () => {
    fakeServer("zh-CN");
    render(<App />);
    expect(await screen.findByRole("heading", { level: 1 })).toHaveTextContent(zhCN.setup.title);
    await waitFor(() => expect(screen.getByRole("combobox", { name: zhCN.lang.label })).toHaveValue("zh-CN"));
  });

  it("relative_time_follows_the_language", () => {
    const now = 10 * 86400_000;
    setLang("en");
    expect(ago(now - 5 * 60_000, now)).toBe(en.time.minutes(5));
    expect(ago(now, now)).toBe("now");
    setLang("pt-BR");
    expect(ago(now - 2 * 86400_000, now)).toBe("há 2 dias");
    expect(ago(now, now)).toBe("agora");
  });
});
