import { useEffect, useState } from "react";
import { api, ApiError } from "../api";
import { LanguageField } from "../components/LanguageField";
import { Icon } from "../components/ui";
import { desktop, inDesktop, useAutostart } from "../desktop";
import { t } from "../strings";
import type { About } from "../types";

const AUTHOR = { handle: "@dellanioz", url: "https://x.com/dellanioz" };

/** Troca a senha do painel. Na máquina do servidor a senha atual é dispensada: é por ali que se redefine uma senha esquecida. */
function PasswordForm({ askCurrent }: { askCurrent: boolean }) {
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setDone(false);
    if ([...next].length < 8) return setError(t.general.passwordShort);
    if (next !== confirm) return setError(t.general.passwordMismatch);
    setBusy(true);
    setError(null);
    try {
      await api.changePassword(next, askCurrent ? current : undefined);
      setDone(true);
      setCurrent("");
      setNext("");
      setConfirm("");
    } catch (err) {
      const e = err instanceof ApiError ? err : null;
      setError(e?.status === 429 ? t.login.throttled : e?.status === 0 ? t.errors.offline : e && e.message !== e.code ? e.message : t.general.passwordFailed);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="form-panel password-form" onSubmit={submit}>
      {askCurrent ? (
        <label className="field">
          <span>{t.general.passwordCurrent}</span>
          <input type="password" value={current} onChange={(e) => setCurrent(e.target.value)} autoComplete="current-password" required />
        </label>
      ) : null}
      <label className="field">
        <span>{t.general.passwordNew}</span>
        <input type="password" value={next} onChange={(e) => setNext(e.target.value)} autoComplete="new-password" required />
      </label>
      <label className="field">
        <span>{t.general.passwordConfirm}</span>
        <input type="password" value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="new-password" required />
      </label>
      {error ? (
        <p className="callout callout-error" role="alert">
          {error}
        </p>
      ) : null}
      {done ? (
        <p className="callout callout-ok" role="status">
          <Icon name="check" size={16} /> {t.general.passwordChanged}
        </p>
      ) : null}
      <div className="actions">
        <button type="submit" className="btn" disabled={busy}>
          {busy ? t.common.saving : t.general.passwordChange}
        </button>
      </div>
    </form>
  );
}

/** O aplicativo nesta máquina: abrir com o sistema, chat na web, senha do painel, versão e pasta de dados. */
export function General() {
  const [about, setAbout] = useState<About | null>(null);
  const [failed, setFailed] = useState(false);
  const here = inDesktop();
  const autostart = useAutostart();
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    api
      .about()
      .then(setAbout)
      .catch(() => setFailed(true));
  }, []);

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2500);
    } catch {
      // sem área de transferência (http fora de localhost): o endereço já é selecionável
    }
  };

  const [before, after = ""] = t.general.credit.split("{author}");

  return (
    <div className="page-inner">
      <header className="page-head">
        <div>
          <h1>{t.manage.general}</h1>
          <p className="muted">{t.general.intro}</p>
        </div>
      </header>

      {failed ? (
        <p className="callout callout-error" role="alert">
          <Icon name="alert" size={16} /> {t.general.aboutFailed}
        </p>
      ) : null}

      <section className="section setting">
        <div>
          <h2 id="autostart-title">{t.general.autostart}</h2>
          <p className="muted">{t.general.autostartHint}</p>
          {here ? null : <p className="muted">{t.general.desktopOnly}</p>}
        </div>
        <button
          type="button"
          role="switch"
          className="switch"
          aria-checked={autostart === true}
          aria-labelledby="autostart-title"
          disabled={autostart === null}
          onClick={() => desktop.setAutostart(!autostart)}
        />
      </section>

      <section className="section">
        <LanguageField />
      </section>

      <section className="section setting" aria-labelledby="web-title">
        <div>
          <h2 id="web-title">{t.general.web}</h2>
          <p className="muted">{t.general.webHint}</p>
          {about ? <code className="address">{about.web_url}</code> : null}
        </div>
        {about ? (
          <div className="setting-actions">
            <button type="button" className="btn" onClick={() => void copy(about.web_url)}>
              <Icon name={copied ? "check" : "copy"} size={16} /> {copied ? t.common.copied : t.common.copy}
            </button>
            <a className="btn btn-primary" href={about.web_url} target="_blank" rel="noreferrer">
              {t.general.webOpen}
            </a>
          </div>
        ) : null}
      </section>

      <section className="section" aria-labelledby="password-title">
        <div>
          <h2 id="password-title">{t.general.password}</h2>
          <p className="muted">{t.general.passwordHint}</p>
        </div>
        {/* sem saber de onde a página foi aberta, pede a senha atual: o servidor a ignora quando não precisa */}
        <PasswordForm askCurrent={!about?.local} />
      </section>

      <section className="section setting">
        <div>
          <h2>{t.general.version}</h2>
          <p className="muted">{t.general.versionHint}</p>
        </div>
        <span className="setting-value">{about?.version ?? "—"}</span>
      </section>

      <section className="section setting">
        <div>
          <h2>{t.general.dataDir}</h2>
          <p className="muted">{t.general.dataDirHint}</p>
          {here ? null : <p className="muted">{t.general.desktopOnly}</p>}
        </div>
        <button type="button" className="btn" disabled={!here} onClick={desktop.openDataDir}>
          {t.general.openFolder}
        </button>
      </section>

      <p className="muted credit">
        {before}
        <a href={AUTHOR.url} target="_blank" rel="noreferrer">
          {AUTHOR.handle}
        </a>
        {after}
      </p>
    </div>
  );
}
