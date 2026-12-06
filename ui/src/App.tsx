import { useCallback, useEffect, useMemo, useState } from "react";
import { BrowserRouter, Link, Navigate, Route, Routes } from "react-router-dom";
import { api, ApiError } from "./api";
import { TopBar } from "./components/TopBar";
import { Icon, Spinner } from "./components/ui";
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

  // até a tela de gerência existir, as páginas antigas ganham só a barra com "voltar"
  const page = (el: React.ReactNode) => (
    <div className="app">
      <TopBar
        start={
          <Link className="btn btn-quiet" to="/">
            <Icon name="back" size={16} /> <span className="hide-narrow">{t.shell.back}</span>
          </Link>
        }
      />
      {el}
    </div>
  );

  return (
    <AppContext.Provider value={ctx}>
      <Routes>
        <Route path="/" element={<Room />} />
        <Route path="/bots" element={page(<Bots />)} />
        <Route path="/config" element={page(<Settings />)} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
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
