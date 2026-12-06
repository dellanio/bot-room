import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Route, Routes } from "react-router-dom";
import { t } from "../strings";
import { Providers, bot, fakeFetch, json, room } from "../test-utils";
import type { Diag } from "../types";
import { Manage } from "./Manage";

const diag: Diag = {
  tailscale: { installed: true, running: true, logged_in: true, dns_name: "pc.rede.ts.net", ip: "100.64.0.1", machines_total: 3, machines_online: 2, problem: null },
  server: { port: 8780, public_url: "http://pc.rede.ts.net:8780", service: "running", reachable_via_tailnet: true, firewall_rule: false },
};

function server(diagStatus = 200) {
  return fakeFetch((c) => {
    if (c.method === "GET" && c.url === "/api/v1/bots") return json([bot(5, "Grok Bot", "grok", { provider: "xai" })]);
    if (c.method === "GET" && c.url === "/api/v1/rooms") return json([room]);
    if (c.method === "GET" && c.url.startsWith("/api/v1/events")) return json([{ id: 1, at: 1_700_000_000_000, kind: "bot_created", actor: { id: 5, name: "Grok Bot", handle: "grok", kind: "bot" }, room_id: null, detail: { handle: "grok" } }]);
    if (c.method === "GET" && c.url === "/api/v1/diag") return diagStatus === 200 ? json(diag) : json({ error: "internal" }, diagStatus);
    if (c.method === "DELETE" && c.url === "/api/v1/session") return new Response(null, { status: 204 });
    return undefined;
  });
}

function show(path: string, onAuthLost = vi.fn()) {
  render(
    <Providers path={path} onAuthLost={onAuthLost}>
      <Routes>
        <Route path="/" element={<p>sala aberta</p>} />
        <Route path="/bots" element={<Manage tab="bots" />} />
        <Route path="/config" element={<Manage tab="audit" />} />
        <Route path="/servidor" element={<Manage tab="server" />} />
      </Routes>
    </Providers>,
  );
  return onAuthLost;
}

const current = () => within(screen.getByRole("navigation", { name: t.manage.sections })).getByRole("link", { current: "page" });

afterEach(() => vi.unstubAllGlobals());

describe("gerência", () => {
  it("/bots abre a aba Bots", async () => {
    server();
    show("/bots");
    expect(current()).toHaveTextContent(t.nav.bots);
    expect(await screen.findByText("Grok Bot")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: t.bots.title })).toBeInTheDocument();
  });

  it("/config abre a Auditoria", async () => {
    const s = server();
    show("/config");
    expect(current()).toHaveTextContent(t.manage.audit);
    expect(await screen.findByText(t.events.bot_created)).toBeInTheDocument();
    expect(s.calls.some((c) => c.url.startsWith("/api/v1/events"))).toBe(true);
  });

  it("/servidor mostra endereço e estado, aponta o que falta, e deixa sair", async () => {
    const s = server();
    const user = userEvent.setup();
    const onAuthLost = show("/servidor");
    expect(current()).toHaveTextContent(t.manage.server);
    expect(await screen.findByText("http://pc.rede.ts.net:8780")).toBeInTheDocument();
    expect(screen.getByText(t.setup.checks.serviceOk)).toBeInTheDocument();
    expect(screen.getByText(t.setup.checks.firewallFail)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: t.nav.logout }));
    await waitFor(() => expect(onAuthLost).toHaveBeenCalled());
    expect(s.wrote()).toEqual([{ method: "DELETE", url: "/api/v1/session" }]);
  });

  it("falha no diagnóstico ainda deixa sair, e tentar de novo relê", async () => {
    const s = server(500);
    const user = userEvent.setup();
    show("/servidor");
    expect(await screen.findByRole("alert")).toHaveTextContent(t.manage.diagFailed);
    expect(screen.getByRole("button", { name: t.nav.logout })).toBeInTheDocument();
    const before = s.calls.filter((c) => c.url === "/api/v1/diag").length;
    await user.click(screen.getByRole("button", { name: t.common.retry }));
    await waitFor(() => expect(s.calls.filter((c) => c.url === "/api/v1/diag").length).toBe(before + 1));
  });

  it("voltar à sala leva para /, e as abas trocam de endereço", async () => {
    server();
    const user = userEvent.setup();
    show("/bots");
    await user.click(screen.getByRole("link", { name: t.manage.audit }));
    expect(current()).toHaveTextContent(t.manage.audit);
    await user.click(screen.getByRole("link", { name: t.shell.back }));
    expect(screen.getByText("sala aberta")).toBeInTheDocument();
  });
});
