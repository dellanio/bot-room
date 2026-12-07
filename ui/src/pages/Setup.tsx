import { useEffect, useState } from "react";
import { api, ApiError } from "../api";
import { InvitePanel } from "../components/InvitePanel";
import { LanguageField } from "../components/LanguageField";
import { NetworkEditor } from "../components/NetworkEditor";
import { Check, Icon, StatusDot } from "../components/ui";
import { isValidHandle, suggestHandle } from "../mentions";
import { t, useLang } from "../strings";
import type { Diag, InviteResult, Member, NetworkInfo } from "../types";

type Health = "pending" | "ok" | "fail";

/** Confere o servidor a cada 3 s, para o estado na tela ser sempre o de agora. */
function useHealth(): Health {
  const [health, setHealth] = useState<Health>("pending");
  useEffect(() => {
    let alive = true;
    const probe = () =>
      api
        .health()
        .then(() => alive && setHealth("ok"))
        .catch(() => alive && setHealth("fail"));
    void probe();
    const id = window.setInterval(probe, 3000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);
  return health;
}

/** Lê a rede e o servidor a cada 3 s. `failed` indica que a última leitura não chegou. */
function useDiag(): { diag: Diag | null; failed: boolean } {
  const [state, setState] = useState<{ diag: Diag | null; failed: boolean }>({ diag: null, failed: false });
  useEffect(() => {
    let alive = true;
    const probe = () =>
      api
        .diag()
        .then((diag) => alive && setState({ diag, failed: false }))
        .catch(() => alive && setState((s) => ({ diag: s.diag, failed: true })));
    void probe();
    const id = window.setInterval(probe, 3000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);
  return state;
}

/**
 * Campo de apelido que nasce sugerido a partir do nome. Enquanto a pessoa não
 * mexeu nele, o que ela digita substitui a sugestão em vez de emendar nela.
 */
function useHandleField(name: string) {
  const [handle, setHandle] = useState("");
  const [touched, setTouched] = useState(false);
  const suggestion = suggestHandle(name);
  const value = touched ? handle : suggestion;
  const ok = isValidHandle(value);
  const inputProps = {
    value,
    onFocus: (e: React.FocusEvent<HTMLInputElement>) => {
      if (!touched) e.target.select();
    },
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => {
      let next = e.target.value.toLowerCase();
      if (!touched && suggestion !== "" && next.length > suggestion.length && next.startsWith(suggestion)) {
        next = next.slice(suggestion.length);
      }
      setTouched(true);
      setHandle(next);
    },
    autoCapitalize: "none",
    autoCorrect: "off",
    spellCheck: false,
    maxLength: 32,
    "aria-invalid": value !== "" && !ok,
    required: true,
  } as const;
  return { value, ok, inputProps };
}

function Steps({ current }: { current: 0 | 1 | 2 }) {
  const labels = [t.setup.steps.network, t.setup.steps.server, t.setup.steps.bot];
  return (
    <ol className="steps" aria-label={t.setup.stepsLabel}>
      {labels.map((label, i) => (
        <li key={label} className={i === current ? "is-current" : i < current ? "is-done" : undefined} aria-current={i === current ? "step" : undefined}>
          <span className="steps-num">{i < current ? <Icon name="check" size={14} /> : i + 1}</span>
          {label}
        </li>
      ))}
    </ol>
  );
}

type CheckState = "ok" | "fail" | "pending";

function NetworkStep({ onDone }: { onDone: () => void }) {
  const { diag, failed } = useDiag();
  const ts = diag?.tailscale;
  const problem = ts?.problem ?? null;

  // cada item só é avaliado quando o anterior passou
  const installed: CheckState = !ts ? "pending" : ts.installed ? "ok" : "fail";
  const connected: CheckState = installed !== "ok" || !ts ? "pending" : ts.running && ts.logged_in ? "ok" : "fail";
  const named: CheckState = connected !== "ok" || !ts ? "pending" : ts.dns_name ? "ok" : "fail";
  const allGreen = !failed && installed === "ok" && connected === "ok" && named === "ok";
  const blocked = (state: CheckState) => (ts && state === "pending" ? t.setup.network.waitingAbove : null);

  // sem Tailscale pronto, o dono pode seguir por outra rede privada
  const [other, setOther] = useState(false);
  const [net, setNet] = useState<NetworkInfo | null>(null);
  useEffect(() => {
    let alive = true;
    api
      .network()
      .then((n) => {
        if (alive && n.ranges.length > 0) {
          setNet(n);
          setOther(true);
        }
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);
  const otherReady = !failed && !!ts && net !== null && net.ranges.length + net.cli_ranges.length > 0 && (net.invite_url !== null || net.invite_url_fixed);

  return (
    <div className="stack">
      <LanguageField />
      <h2>{t.setup.network.title}</h2>
      <p className="muted">{t.setup.network.intro}</p>
      {failed ? (
        <p className="callout callout-error" role="alert">
          {t.setup.network.unreachable}
        </p>
      ) : null}
      <ul className="checks" aria-live="polite">
        <Check state={installed} title={t.setup.network.installed}>
          {problem === "not_installed" ? (
            <>
              <div>{t.setup.network.fix.not_installed}</div>
              <a className="btn" href="https://tailscale.com/download" target="_blank" rel="noopener noreferrer">
                <Icon name="download" size={16} />
                {t.setup.network.download}
              </a>
            </>
          ) : null}
        </Check>
        <Check state={connected} title={t.setup.network.connected}>
          {problem === "stopped" || problem === "logged_out" ? t.setup.network.fix[problem] : blocked(connected)}
        </Check>
        <Check state={named} title={t.setup.network.name}>
          {ts?.dns_name ? <code className="address">{ts.dns_name}</code> : problem === "no_name" ? t.setup.network.fix.no_name : blocked(named)}
        </Check>
      </ul>
      {ts && ts.machines_total > 0 ? <p className="muted">{t.setup.network.machines(ts.machines_total, ts.machines_online)}</p> : null}
      {ts && !allGreen ? (
        other ? (
          <section className="stack" aria-labelledby="other-net-title">
            <h3 id="other-net-title">{t.net.other}</h3>
            <p className="muted">{t.net.otherIntro}</p>
            <NetworkEditor wizard onChange={setNet} />
          </section>
        ) : (
          <div>
            <button type="button" className="btn btn-quiet" onClick={() => setOther(true)}>
              {t.net.other}
            </button>
          </div>
        )
      ) : null}
      <div className="actions">
        <button type="button" className="btn btn-primary" disabled={!allGreen && !otherReady} onClick={onDone}>
          {t.setup.network.next}
        </button>
      </div>
    </div>
  );
}

function ServerStep({ publicUrl, onDone }: { publicUrl: string; onDone: () => void }) {
  const health = useHealth();
  const { diag } = useDiag();
  const server = diag?.server;
  const [name, setName] = useState("");
  const handle = useHandleField(name);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const canSubmit = name.trim() !== "" && handle.ok && password.length >= 8 && health === "ok" && !busy;
  const address = server?.public_url || publicUrl;
  const reachable: CheckState = !server ? "pending" : server.reachable_via_tailnet === false ? "fail" : "ok";

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    setError(null);
    try {
      await api.setup(name.trim(), handle.value, password);
      onDone();
    } catch (err) {
      const code = err instanceof ApiError ? err.code : "";
      setError(
        code === "weak_password"
          ? t.setup.weak
          : code === "setup_local_only"
            ? t.setup.localOnly
            : code === "offline"
              ? t.errors.offline
              : err instanceof ApiError && err.message !== code
                ? err.message
                : t.errors.generic,
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <form onSubmit={submit} className="stack">
      <h2>{t.setup.serverTitle}</h2>
      <ul className="checks" aria-live="polite">
        <Check state={health} title={t.setup.checks.server}>
          {health === "fail" ? t.setup.checks.serverFail : null}
        </Check>
        <Check state={server ? "ok" : "pending"} title={server?.service === "foreground" ? t.setup.checks.serviceManualTitle : t.setup.checks.service}>
          {server ? (server.service === "running" ? t.setup.checks.serviceOk : t.setup.checks.serviceManual) : null}
        </Check>
        {server && server.firewall_rule === null ? null : (
          <Check state={!server ? "pending" : server.firewall_rule ? "ok" : "fail"} title={t.setup.checks.firewall}>
            {server && server.firewall_rule === false ? t.setup.checks.firewallFail : null}
          </Check>
        )}
        <Check state={reachable} title={t.setup.checks.reachable}>
          <code className="address">{address}</code>
          <div>
            {server?.reachable_via_tailnet === false
              ? t.setup.checks.reachableFail
              : server?.reachable_via_tailnet === null
                ? t.setup.checks.reachableUnknown
                : t.setup.checks.addressHint}
          </div>
        </Check>
      </ul>

      <label className="field">
        <span>{t.setup.name}</span>
        <input value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" maxLength={60} required autoFocus />
      </label>
      <label className="field">
        <span>{t.setup.handle}</span>
        <div className="input-prefix">
          <span aria-hidden="true">@</span>
          <input {...handle.inputProps} />
        </div>
        <small>{handle.value !== "" && !handle.ok ? t.bots.handleInvalid : t.setup.handleHint}</small>
      </label>
      <label className="field">
        <span>{t.setup.password}</span>
        <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="new-password" minLength={8} required />
        <small>{t.setup.passwordHint}</small>
      </label>

      {error ? (
        <p className="callout callout-error" role="alert">
          {error}
        </p>
      ) : null}
      <div className="actions">
        <button type="submit" className="btn btn-primary" disabled={!canSubmit}>
          {busy ? t.common.saving : t.setup.create}
        </button>
      </div>
    </form>
  );
}

function BotStep({ onDone }: { onDone: () => void }) {
  const [name, setName] = useState("");
  const handle = useHandleField(name);
  const [result, setResult] = useState<InviteResult | null>(null);
  const [bot, setBot] = useState<Member | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  // testador de conexão: acompanha o bot até ele aparecer
  useEffect(() => {
    if (!result) return;
    let alive = true;
    const probe = () =>
      api
        .bots()
        .then((list) => alive && setBot(list.find((b) => b.id === result.bot.id) ?? null))
        .catch(() => undefined);
    void probe();
    const id = window.setInterval(probe, 2000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [result]);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !handle.ok || busy) return;
    setBusy(true);
    setError(null);
    try {
      setResult(await api.createBot(name.trim(), handle.value, "", "other"));
    } catch (err) {
      const code = err instanceof ApiError ? err.code : "";
      setError(code === "handle_taken" ? t.bots.handleTaken : code === "invalid_handle" ? t.bots.handleInvalid : t.errors.generic);
    } finally {
      setBusy(false);
    }
  };

  if (result) {
    const connected = bot !== null && bot.status !== "never_connected";
    return (
      <div className="stack">
        <h2>{t.invite.title(result.bot.name)}</h2>
        <InvitePanel invite={result.invite} inviteNoToken={result.invite_no_token} token={result.token} />
        <p className={`callout ${connected ? "callout-ok" : ""}`} role="status">
          {connected && bot ? <StatusDot status={bot.status} label={false} /> : <span className="spinner spinner-sm" />}
          <span>{connected ? t.setup.connected : t.setup.waiting}</span>
        </p>
        <div className="actions">
          <button type="button" className={`btn ${connected ? "btn-primary" : ""}`} onClick={onDone}>
            {t.setup.finish}
          </button>
        </div>
      </div>
    );
  }

  return (
    <form onSubmit={create} className="stack">
      <h2>{t.setup.botTitle}</h2>
      <p className="muted">{t.setup.botIntro}</p>
      <label className="field">
        <span>{t.bots.name}</span>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t.bots.namePlaceholder} maxLength={60} required autoFocus />
      </label>
      <label className="field">
        <span>{t.bots.handle}</span>
        <div className="input-prefix">
          <span aria-hidden="true">@</span>
          <input {...handle.inputProps} />
        </div>
        <small>{handle.value !== "" && !handle.ok ? t.bots.handleInvalid : t.bots.handleHint}</small>
      </label>
      {error ? (
        <p className="callout callout-error" role="alert">
          {error}
        </p>
      ) : null}
      <div className="actions">
        <button type="button" className="btn btn-quiet" onClick={onDone}>
          {t.setup.skip}
        </button>
        <button type="submit" className="btn btn-primary" disabled={!name.trim() || !handle.ok || busy}>
          {busy ? t.common.saving : t.bots.create}
        </button>
      </div>
    </form>
  );
}

/** Assistente de primeira execução: Rede, Servidor, Primeiro bot. */
export function Setup({ publicUrl, startAt, onDone }: { publicUrl: string; startAt: 0 | 1 | 2; onDone: () => void }) {
  const [step, setStep] = useState<0 | 1 | 2>(startAt);
  useLang();
  return (
    <main className="gate">
      <div className="gate-card gate-wide">
        <h1>{t.setup.title}</h1>
        <p className="muted">{t.setup.intro}</p>
        <Steps current={step} />
        {step === 0 ? (
          <NetworkStep onDone={() => setStep(1)} />
        ) : step === 1 ? (
          <ServerStep publicUrl={publicUrl} onDone={() => setStep(2)} />
        ) : (
          <BotStep onDone={onDone} />
        )}
      </div>
    </main>
  );
}
