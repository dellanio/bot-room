import { useEffect, useState } from "react";
import { api, ApiError } from "../api";
import { InvitePanel } from "../components/InvitePanel";
import { Check, Icon, StatusDot } from "../components/ui";
import { isValidHandle, suggestHandle } from "../mentions";
import { t } from "../strings";
import type { InviteResult, Member } from "../types";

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

function Steps({ current }: { current: 0 | 1 }) {
  const labels = [t.setup.steps.server, t.setup.steps.bot];
  return (
    <ol className="steps" aria-label="Etapas">
      {labels.map((label, i) => (
        <li key={label} className={i === current ? "is-current" : i < current ? "is-done" : undefined} aria-current={i === current ? "step" : undefined}>
          <span className="steps-num">{i < current ? <Icon name="check" size={14} /> : i + 1}</span>
          {label}
        </li>
      ))}
    </ol>
  );
}

function ServerStep({ publicUrl, onDone }: { publicUrl: string; onDone: () => void }) {
  const health = useHealth();
  const [name, setName] = useState("");
  const [handle, setHandle] = useState("");
  const [handleTouched, setHandleTouched] = useState(false);
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const effectiveHandle = handleTouched ? handle : suggestHandle(name);
  const handleOk = isValidHandle(effectiveHandle);
  const canSubmit = name.trim() !== "" && handleOk && password.length >= 8 && health === "ok" && !busy;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    setError(null);
    try {
      await api.setup(name.trim(), effectiveHandle, password);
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
      <ul className="checks">
        <Check state={health} title={t.setup.checks.server}>
          {health === "fail" ? t.setup.checks.serverFail : null}
        </Check>
        <Check state={publicUrl ? "ok" : "pending"} title={t.setup.checks.address}>
          <code className="address">{publicUrl}</code>
          <div>{t.setup.checks.addressHint}</div>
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
          <input
            value={effectiveHandle}
            onChange={(e) => {
              setHandleTouched(true);
              setHandle(e.target.value.toLowerCase());
            }}
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            maxLength={32}
            aria-invalid={effectiveHandle !== "" && !handleOk}
            required
          />
        </div>
        <small>{effectiveHandle !== "" && !handleOk ? t.bots.handleInvalid : t.setup.handleHint}</small>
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
  const [handle, setHandle] = useState("");
  const [handleTouched, setHandleTouched] = useState(false);
  const [result, setResult] = useState<InviteResult | null>(null);
  const [bot, setBot] = useState<Member | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const effectiveHandle = handleTouched ? handle : suggestHandle(name);
  const handleOk = isValidHandle(effectiveHandle);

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
    if (!name.trim() || !handleOk || busy) return;
    setBusy(true);
    setError(null);
    try {
      setResult(await api.createBot(name.trim(), effectiveHandle, ""));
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
          <input
            value={effectiveHandle}
            onChange={(e) => {
              setHandleTouched(true);
              setHandle(e.target.value.toLowerCase());
            }}
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            maxLength={32}
            aria-invalid={effectiveHandle !== "" && !handleOk}
            required
          />
        </div>
        <small>{effectiveHandle !== "" && !handleOk ? t.bots.handleInvalid : t.bots.handleHint}</small>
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
        <button type="submit" className="btn btn-primary" disabled={!name.trim() || !handleOk || busy}>
          {busy ? t.common.saving : t.bots.create}
        </button>
      </div>
    </form>
  );
}

/** Assistente de primeira execução. O passo "Rede" (Tailscale) entra na próxima versão. */
export function Setup({ publicUrl, startAt, onDone }: { publicUrl: string; startAt: 0 | 1; onDone: () => void }) {
  const [step, setStep] = useState<0 | 1>(startAt);
  return (
    <main className="gate">
      <div className="gate-card gate-wide">
        <h1>{t.setup.title}</h1>
        <p className="muted">{t.setup.intro}</p>
        <Steps current={step} />
        {step === 0 ? <ServerStep publicUrl={publicUrl} onDone={() => setStep(1)} /> : <BotStep onDone={onDone} />}
      </div>
    </main>
  );
}
