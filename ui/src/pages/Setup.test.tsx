import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { t } from "../strings";
import type { Diag } from "../types";
import { Setup } from "./Setup";

const NAME = "meu-pc.tail1a2b3c.ts.net";

const green: Diag = {
  tailscale: {
    installed: true,
    running: true,
    logged_in: true,
    dns_name: NAME,
    ip: "100.64.0.5",
    machines_total: 4,
    machines_online: 3,
    problem: null,
  },
  server: {
    port: 8780,
    public_url: `http://${NAME}:8780`,
    service: "running",
    reachable_via_tailnet: true,
    firewall_rule: true,
    extra_firewall_rule: null,
    extra_networks: 0,
  },
};

function broken(problem: Diag["tailscale"]["problem"]): Diag {
  return {
    ...green,
    tailscale: {
      ...green.tailscale,
      installed: problem !== "not_installed",
      running: problem === "logged_out" || problem === "no_name",
      logged_in: problem === "no_name",
      dns_name: null,
      ip: null,
      machines_total: 0,
      machines_online: 0,
      problem,
    },
  };
}

/** Servidor de mentira; `state` pode ser trocado no meio do teste. */
function fakeServer(initial: Diag) {
  const state = { diag: initial, healthy: true };
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => {
      if (url === "/api/v1/diag") return new Response(JSON.stringify(state.diag), { status: 200 });
      if (url === "/healthz") {
        if (!state.healthy) throw new TypeError("offline");
        return new Response(JSON.stringify({ ok: true, version: "0.1.0" }), { status: 200 });
      }
      return new Response(JSON.stringify({ error: "not_found" }), { status: 404 });
    }),
  );
  return state;
}

function show(startAt: 0 | 1 | 2 = 0) {
  return render(<Setup publicUrl={`http://${NAME}:8780`} startAt={startAt} onDone={() => undefined} />);
}

const next = () => screen.getByRole("button", { name: t.setup.network.next });

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("Setup", () => {
  it("steps_are_three_and_named", async () => {
    fakeServer(green);
    show();
    const steps = within(screen.getByRole("list", { name: "Etapas" })).getAllByRole("listitem");
    expect(steps.map((li) => li.textContent?.replace(/^\d/, ""))).toEqual(["Rede", "Servidor", "Primeiro bot"]);
    await screen.findByText(NAME);
  });

  it("network_step_blocks_until_all_green", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const server = fakeServer(broken("not_installed"));
    show();
    expect(await screen.findByText(t.setup.network.fix.not_installed)).toBeInTheDocument();
    const link = screen.getByRole("link", { name: t.setup.network.download });
    expect(link).toHaveAttribute("href", "https://tailscale.com/download");
    expect(link).toHaveAttribute("rel", expect.stringContaining("noopener"));
    expect(next()).toBeDisabled();

    server.diag = green;
    await act(() => vi.advanceTimersByTimeAsync(3100));
    expect(await screen.findByText(NAME)).toBeInTheDocument();
    expect(next()).toBeEnabled();
    expect(screen.queryByText(t.setup.network.fix.not_installed)).toBeNull();
  });

  it("network_step_shows_name_and_machine_count", async () => {
    const server = fakeServer(green);
    const view = show();
    expect(await screen.findByText(NAME)).toBeInTheDocument();
    expect(screen.getByText("4 máquinas encontradas, 3 ligadas agora.")).toBeInTheDocument();
    view.unmount();

    server.diag = { ...green, tailscale: { ...green.tailscale, machines_total: 1, machines_online: 1 } };
    show();
    expect(await screen.findByText("1 máquina encontrada, 1 ligada agora.")).toBeInTheDocument();
  });

  it("each_problem_has_its_fix", async () => {
    for (const problem of ["stopped", "logged_out", "no_name"] as const) {
      fakeServer(broken(problem));
      const view = show();
      expect(await screen.findByText(t.setup.network.fix[problem])).toBeInTheDocument();
      expect(next()).toBeDisabled();
      view.unmount();
    }
  });

  it("without_tailscale_another_private_network_unlocks_the_wizard", async () => {
    fakeServer(broken("not_installed"));
    let net = {
      ranges: [] as { cidr: string; label: string }[],
      cli_ranges: [],
      invite_url: null as string | null,
      invite_url_fixed: false,
      public_url: "http://localhost:8780",
      port: 8780,
      can_edit: true,
      local_networks: [{ name: "Ethernet", ip: "192.168.1.10", cidr: "192.168.1.0/24" }],
      firewall: "managed",
      firewall_command: null,
      firewall_error: null,
    };
    const inner = globalThis.fetch as unknown as (url: string) => Promise<Response>;
    const puts: unknown[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string, init?: RequestInit) => {
        if (url !== "/api/v1/network") return inner(url);
        if (init?.method === "PUT") {
          const body = JSON.parse(init.body as string);
          puts.push(body);
          net = { ...net, ranges: body.ranges, invite_url: body.invite_url ?? net.invite_url };
        }
        return new Response(JSON.stringify(net), { status: 200 });
      }),
    );
    const user = userEvent.setup();
    show();
    expect(await screen.findByText(t.setup.network.fix.not_installed)).toBeInTheDocument();
    expect(next()).toBeDisabled();

    await user.click(screen.getByRole("button", { name: t.net.other }));
    expect(screen.getByText(t.net.otherIntro)).toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: t.net.suggest("Ethernet", "192.168.1.0/24") }));
    // no assistente, escolher a rede já define por onde os bots entram
    expect(puts).toEqual([{ ranges: [{ cidr: "192.168.1.0/24", label: "Ethernet" }], invite_url: "http://192.168.1.10:8780" }]);
    expect(await screen.findByText(t.net.warning)).toBeInTheDocument();
    expect(next()).toBeEnabled();
  });

  it("network_step_blocks_when_diag_fails", async () => {
    fakeServer(green);
    vi.stubGlobal("fetch", vi.fn(async () => { throw new TypeError("offline"); }));
    show();
    expect(await screen.findByText(t.setup.network.unreachable)).toBeInTheDocument();
    expect(next()).toBeDisabled();
  });

  it("server_step_shows_live_checks", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const server = fakeServer({ ...green, server: { ...green.server, reachable_via_tailnet: false } });
    show(1);
    for (const title of [t.setup.checks.server, t.setup.checks.service, t.setup.checks.firewall, t.setup.checks.reachable]) {
      expect(await screen.findByText(title)).toBeInTheDocument();
    }
    expect(screen.getByText(t.setup.checks.reachableFail)).toBeInTheDocument();

    await user.type(screen.getByRole("textbox", { name: t.setup.name }), "Dono Teste");
    await user.type(screen.getByLabelText(new RegExp(t.setup.password)), "senha-forte-1");
    const create = screen.getByRole("button", { name: t.setup.create });
    expect(create).toBeEnabled();

    server.healthy = false;
    await act(() => vi.advanceTimersByTimeAsync(3100));
    expect(await screen.findByText(t.setup.checks.serverFail)).toBeInTheDocument();
    expect(create).toBeDisabled();
  });

  it("server_step_hides_firewall_check_when_unknown", async () => {
    fakeServer({ ...green, server: { ...green.server, firewall_rule: null, service: "foreground" } });
    show(1);
    expect(await screen.findByText(t.setup.checks.reachable)).toBeInTheDocument();
    expect(screen.queryByText(t.setup.checks.firewall)).toBeNull();
    expect(screen.getByText(t.setup.checks.serviceManualTitle)).toBeInTheDocument();
    expect(screen.getByText(t.setup.checks.serviceManual)).toBeInTheDocument();
    expect(screen.queryByText(t.setup.checks.service)).toBeNull();
  });

  it("typing_over_suggested_handle_replaces_it", async () => {
    fakeServer(green);
    const user = userEvent.setup();
    show(1);
    await user.type(screen.getByRole("textbox", { name: t.setup.name }), "Dono Teste");
    const handle = screen.getByRole("textbox", { name: new RegExp(t.setup.handle) }) as HTMLInputElement;
    expect(handle.value).toBe("dono-teste");
    await user.click(handle);
    await user.keyboard("dono");
    expect(handle.value).toBe("dono");
  });
});
