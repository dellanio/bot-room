import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { LanguageField } from "../components/LanguageField";
import { NetworkEditor } from "../components/NetworkEditor";
import { Check, Icon, Spinner } from "../components/ui";
import { useApp } from "../context";
import { t } from "../strings";
import type { Diag } from "../types";

type Load = { kind: "loading" } | { kind: "ok"; diag: Diag } | { kind: "failed" };

/** O servidor desta máquina: endereço da sala, estado da rede e do serviço, e sair da sessão. */
export function Server() {
  const { onAuthLost } = useApp();
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [copied, setCopied] = useState(false);

  const probe = useCallback(() => {
    setLoad({ kind: "loading" });
    api
      .diag()
      .then((diag) => setLoad({ kind: "ok", diag }))
      .catch(() => setLoad({ kind: "failed" }));
  }, []);

  useEffect(() => probe(), [probe]);

  // mudou a lista de redes: o diagnóstico relê sem trocar a tela pelo indicador de espera
  const seenNetwork = useRef(false);
  const probeQuietly = useCallback(() => {
    if (!seenNetwork.current) {
      seenNetwork.current = true;
      return;
    }
    api
      .diag()
      .then((diag) => setLoad({ kind: "ok", diag }))
      .catch(() => undefined);
  }, []);

  const logout = () => {
    api.logout().finally(onAuthLost);
  };

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2500);
    } catch {
      // sem área de transferência (http fora de localhost): o endereço já é selecionável
    }
  };

  const diag = load.kind === "ok" ? load.diag : null;
  const ts = diag?.tailscale;
  const sv = diag?.server;
  // os bots entram por outra rede e o Tailscale não está pronto: não é defeito
  const tailscaleUnused = !!ts && !!sv && sv.extra_networks > 0 && ts.problem !== null;

  return (
    <div className="page-inner">
      <header className="page-head">
        <div>
          <h1>{t.manage.server}</h1>
          <p className="muted">{t.manage.serverIntro}</p>
        </div>
        <button type="button" className="btn" onClick={probe} disabled={load.kind === "loading"}>
          {t.common.retry}
        </button>
      </header>

      {load.kind === "loading" ? <Spinner /> : null}
      {load.kind === "failed" ? (
        <p className="callout callout-error" role="alert">
          <Icon name="alert" size={16} /> {t.manage.diagFailed}
        </p>
      ) : null}

      {sv && ts ? (
        <>
          <section className="glass-card server-address">
            <span className="muted">{t.setup.checks.address}</span>
            <code className="address">{sv.public_url}</code>
            <span className="muted">{t.setup.checks.addressHint}</span>
            <button type="button" className="btn" onClick={() => void copy(sv.public_url)}>
              <Icon name={copied ? "check" : "copy"} size={16} /> {copied ? t.common.copied : t.common.copy}
            </button>
          </section>
          <ul className="checks">
            {tailscaleUnused ? (
              <Check state="off" title="Tailscale">
                {t.net.notUsed}
              </Check>
            ) : (
              <>
                <Check state={ts.installed ? "ok" : "fail"} title={t.setup.network.installed}>
                  {ts.installed ? null : t.setup.network.fix.not_installed}
                </Check>
                <Check state={ts.running && ts.logged_in ? "ok" : "fail"} title={t.setup.network.connected}>
                  {ts.problem === "stopped" || ts.problem === "logged_out" ? t.setup.network.fix[ts.problem] : null}
                </Check>
                <Check state={ts.dns_name ? "ok" : "fail"} title={t.setup.network.name}>
                  {ts.dns_name ? <code className="address">{ts.dns_name}</code> : ts.problem === "no_name" ? t.setup.network.fix.no_name : null}
                </Check>
              </>
            )}
            <Check state={sv.service === "running" ? "ok" : "fail"} title={sv.service === "running" ? t.setup.checks.service : t.setup.checks.serviceManualTitle}>
              {sv.service === "running" ? t.setup.checks.serviceOk : t.setup.checks.serviceManual}
            </Check>
            {sv.firewall_rule === null ? null : (
              <Check state={sv.firewall_rule ? "ok" : "fail"} title={t.setup.checks.firewall}>
                {sv.firewall_rule ? null : t.setup.checks.firewallFail}
              </Check>
            )}
            {sv.extra_firewall_rule === null || sv.extra_firewall_rule === undefined ? null : (
              <Check state={sv.extra_firewall_rule ? "ok" : "fail"} title={t.net.firewallExtra}>
                {sv.extra_firewall_rule ? null : t.net.firewallExtraFail}
              </Check>
            )}
            <Check state={sv.reachable_via_tailnet ? "ok" : "fail"} title={t.setup.checks.reachable}>
              {sv.reachable_via_tailnet === null ? t.setup.checks.reachableUnknown : sv.reachable_via_tailnet ? null : t.setup.checks.reachableFail}
            </Check>
          </ul>
          {ts.machines_total > 0 ? <p className="muted">{t.setup.network.machines(ts.machines_total, ts.machines_online)}</p> : null}
        </>
      ) : null}

      <section className="section" aria-labelledby="net-title">
        <div>
          <h2 id="net-title">{t.net.title}</h2>
          <p className="muted">{t.net.intro}</p>
        </div>
        <NetworkEditor onChange={probeQuietly} />
      </section>

      <section className="section">
        <LanguageField />
      </section>

      <section className="section session">
        <div>
          <h2>{t.manage.session}</h2>
          <p className="muted">{t.manage.sessionIntro}</p>
        </div>
        <button type="button" className="btn" onClick={logout}>
          <Icon name="logout" size={16} /> {t.nav.logout}
        </button>
      </section>
    </div>
  );
}
