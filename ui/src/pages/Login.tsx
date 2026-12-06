import { useState } from "react";
import { api, ApiError } from "../api";
import { t } from "../strings";

export function Login({ onDone }: { onDone: () => void }) {
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password || busy) return;
    setBusy(true);
    setError(null);
    try {
      await api.login(password);
      onDone();
    } catch (err) {
      const status = err instanceof ApiError ? err.status : -1;
      setError(status === 401 ? t.login.wrong : status === 429 ? t.login.throttled : status === 0 ? t.errors.offline : t.errors.generic);
      setPassword("");
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="gate">
      <form className="gate-card stack" onSubmit={submit}>
        <h1>{t.login.title}</h1>
        <label className="field">
          <span>{t.login.password}</span>
          <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="current-password" autoFocus required />
        </label>
        {error ? (
          <p className="callout callout-error" role="alert">
            {error}
          </p>
        ) : null}
        <div className="actions">
          <button type="submit" className="btn btn-primary" disabled={!password || busy}>
            {busy ? t.common.loading : t.login.submit}
          </button>
        </div>
      </form>
    </main>
  );
}
