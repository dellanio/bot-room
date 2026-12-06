import { useCallback, useEffect, useMemo, useState } from "react";
import { BrowserRouter, NavLink, Navigate, Route, Routes } from "react-router-dom";
import { api, ApiError } from "./api";
import { Spinner } from "./components/ui";
import { AppContext } from "./context";
import { useLive } from "./live";
import { Bots } from "./pages/Bots";
import { Login } from "./pages/Login";
import { Room } from "./pages/Room";
import { Settings } from "./pages/Settings";
import { Setup } from "./pages/Setup";
import { t } from "./strings";
import type { Member } from "./types";

type Phase =
  | { kind: "loading" }
  | { kind: "offline" }
  | { kind: "setup"; publicUrl: string; startAt: 0 | 1 | 2 }
  | { kind: "login" }
  | { kind: "app"; me: Member };

function Shell({ me, onAuthLost }: { me: Member; onAuthLost: () => void }) {
  const [live, dispatch] = useLive();
  const ctx = useMemo(() => ({ live, dispatch, me, onAuthLost }), [live, dispatch, me, onAuthLost]);

  const logout = () => {
    api.logout().finally(onAuthLost);
  };

  return (
    <AppContext.Provider value={ctx}>
      <div className="shell">
        <header className="topbar">
          <span className="brand">{t.app}</span>
          <nav className="tabs" aria-label="Principal">
            <NavLink to="/" end>
              {t.nav.room}
            </NavLink>
            <NavLink to="/bots">{t.nav.bots}</NavLink>
            <NavLink to="/config" aria-label={t.nav.settings}>
              <span className="hide-narrow">{t.nav.settings}</span>
              <span className="show-narrow" aria-hidden="true">{t.nav.settingsShort}</span>
            </NavLink>
          </nav>
          <span className={`conn ${live.connected ? "conn-live" : "conn-off"}`} role="status">
            <span className="conn-dot" aria-hidden="true" />
            <span className="hide-narrow">{live.connected ? t.conn.live : t.conn.reconnecting}</span>
            <span className="sr-only show-narrow">{live.connected ? t.conn.live : t.conn.reconnecting}</span>
          </span>
          <button type="button" className="btn btn-quiet" onClick={logout}>
            {t.nav.logout}
          </button>
        </header>
        <Routes>
          <Route path="/" element={<Room />} />
          <Route path="/bots" element={<Bots />} />
          <Route path="/config" element={<Settings />} />
          <Route path="*" element={<Navigate to="/" replace />} />
        </Routes>
      </div>
    </AppContext.Provider>
  );
}

export function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });

  const boot = useCallback(async () => {
    try {
      const status = await api.setupStatus();
      if (status.needs_setup) {
        setPhase({ kind: "setup", publicUrl: status.public_url, startAt: 0 });
        return;
      }
      try {
        const me = await api.me();
        setPhase({ kind: "app", me });
      } catch (e) {
        if (e instanceof ApiError && e.status === 401) setPhase({ kind: "login" });
        else throw e;
      }
    } catch {
      setPhase({ kind: "offline" });
    }
  }, []);

  useEffect(() => {
    void boot();
  }, [boot]);

  const onAuthLost = useCallback(() => setPhase({ kind: "login" }), []);

  switch (phase.kind) {
    case "loading":
      return (
        <main className="gate">
          <Spinner />
        </main>
      );
    case "offline":
      return (
        <main className="gate">
          <div className="gate-card stack">
            <h1>{t.app}</h1>
            <p className="callout callout-error" role="alert">
              {t.errors.offline}
            </p>
            <div className="actions">
              <button type="button" className="btn btn-primary" onClick={() => void boot()}>
                {t.common.retry}
              </button>
            </div>
          </div>
        </main>
      );
    case "setup":
      return <Setup publicUrl={phase.publicUrl} startAt={phase.startAt} onDone={() => void boot()} />;
    case "login":
      return <Login onDone={() => void boot()} />;
    case "app":
      return (
        <BrowserRouter>
          <Shell me={phase.me} onAuthLost={onAuthLost} />
        </BrowserRouter>
      );
  }
}
