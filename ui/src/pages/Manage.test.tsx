import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Route, Routes } from "react-router-dom";
import { t } from "../strings";
import { Providers, bot, fakeFetch, json, room } from "../test-utils";
import type { Diag, NetworkInfo } from "../types";
import { Manage } from "./Manage";

const diag: Diag = {
  tailscale: { installed: true, running: true, logged_in: true, dns_name: "pc.rede.ts.net", ip: "100.64.0.1", machines_total: 3, machines_online: 2, problem: null },
  server: { port: 8780, public_url: "http://pc.rede.ts.net:8780", service: "running", reachable_via_tailnet: true, firewall_rule: false, extra_firewall_rule: null, extra_networks: 0 },
};

const network: NetworkInfo = {
  ranges: [],
  cli_ranges: [],
  invite_url: null,
  invite_url_fixed: false,
  public_url: "http://pc.rede.ts.net:8780",
  port: 8780,
  can_edit: true,
  local_networks: [{ name: "Wi-Fi", ip: "192.168.1.10", cidr: "192.168.1.0/24" }],
  firewall: "managed",
  firewall_command: null,
  firewall_error: null,
};

function server(diagStatus = 200, net: NetworkInfo = network) {
  let current = net;
  return fakeFetch((c) => {
    if (c.method === "GET" && c.url === "/api/v1/network") return json(current);
    if (c.method === "PUT" && c.url === "/api/v1/network") {
      const body = c.body as { ranges: NetworkInfo["ranges"]; invite_url?: string };
      if (body.ranges.some((r) => r.cidr === "8.8.8.0/24")) return json({ error: "range_not_private", message: "8.8.8.0/24 inclui endereços públicos." }, 422);
      current = { ...current, ranges: body.ranges, invite_url: body.invite_url === undefined ? current.invite_url : body.invite_url || null };
      return json(current);
    }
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

  it("/servidor libera uma rede desta máquina, avisa da falta de cifra e deixa tirar", async () => {
    const s = server();
    const user = userEvent.setup();
    show("/servidor");
    const section = within(await screen.findByRole("region", { name: t.net.title }));
    expect(section.queryByText(t.net.warning)).toBeNull();
    await user.click(await section.findByRole("button", { name: t.net.suggest("Wi-Fi", "192.168.1.0/24") }));
    expect(await section.findByText(t.net.warning)).toBeInTheDocument();
    expect(s.wrote()).toEqual([{ method: "PUT", url: "/api/v1/network", body: { ranges: [{ cidr: "192.168.1.0/24", label: "Wi-Fi" }] } }]);
    expect(section.getByText(t.net.fwManaged)).toBeInTheDocument();

    // o endereço do convite pode passar a ser o desta máquina na rede liberada
    await user.click(section.getByRole("button", { name: t.net.inviteUse("http://192.168.1.10:8780") }));
    await waitFor(() => expect(s.wrote()[1]?.body).toEqual({ ranges: [{ cidr: "192.168.1.0/24", label: "Wi-Fi" }], invite_url: "http://192.168.1.10:8780" }));

    await user.click(section.getByRole("button", { name: t.net.remove("192.168.1.0/24") }));
    await waitFor(() => expect(section.queryByText(t.net.warning)).toBeNull());
  });

  it("/servidor mostra a recusa de uma faixa pública com o motivo que o servidor deu", async () => {
    server();
    const user = userEvent.setup();
    show("/servidor");
    const section = within(await screen.findByRole("region", { name: t.net.title }));
    await user.type(await section.findByLabelText(t.net.rangeLabel), "8.8.8.0/24");
    await user.click(section.getByRole("button", { name: t.net.add }));
    expect(await section.findByRole("alert")).toHaveTextContent("8.8.8.0/24 inclui endereços públicos.");
  });

  it("/servidor aberto de outra máquina só mostra as redes", async () => {
    server(200, { ...network, can_edit: false, ranges: [{ cidr: "10.8.0.0/24", label: "WireGuard" }] });
    show("/servidor");
    const section = within(await screen.findByRole("region", { name: t.net.title }));
    expect(await section.findByText("10.8.0.0/24")).toBeInTheDocument();
    expect(section.getByText(t.net.readOnly)).toBeInTheDocument();
    expect(section.queryByRole("button", { name: t.net.add })).toBeNull();
    expect(section.queryByRole("button", { name: t.net.remove("10.8.0.0/24") })).toBeNull();
  });

  it("/servidor com o hub iniciado à mão entrega o comando do firewall", async () => {
    const command = 'netsh advfirewall firewall add rule "name=BotRoom (outras redes)" remoteip=10.8.0.0/24';
    server(200, { ...network, firewall: "manual", firewall_command: command, ranges: [{ cidr: "10.8.0.0/24", label: "" }] });
    show("/servidor");
    const section = within(await screen.findByRole("region", { name: t.net.title }));
    expect(await section.findByText(command)).toBeInTheDocument();
    expect(section.getByText(t.net.fwManual)).toBeInTheDocument();
  });

  it("sem Tailscale e com outra rede, o Tailscale aparece como não usado em vez de erro", async () => {
    fakeFetch((c) => {
      if (c.url === "/api/v1/network") return json({ ...network, ranges: [{ cidr: "10.8.0.0/24", label: "" }], invite_url: "http://10.8.0.2:8780" });
      if (c.url === "/api/v1/diag")
        return json({
          tailscale: { installed: false, running: false, logged_in: false, dns_name: null, ip: null, machines_total: 0, machines_online: 0, problem: "not_installed" },
          server: { port: 8780, public_url: "http://10.8.0.2:8780", service: "running", reachable_via_tailnet: true, firewall_rule: true, extra_firewall_rule: false, extra_networks: 1 },
        });
      return undefined;
    });
    show("/servidor");
    expect(await screen.findByText(t.net.notUsed)).toBeInTheDocument();
    expect(screen.queryByText(t.setup.network.fix.not_installed)).toBeNull();
    expect(screen.getByText(t.net.firewallExtraFail)).toBeInTheDocument();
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
