import { useCallback, useEffect, useMemo, useState } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { api, ApiError } from "./api";
import { Spinner } from "./components/ui";
import { AppContext } from "./context";
import { useLive } from "./live";
import { Login } from "./pages/Login";
import { Manage } from "./pages/Manage";
import { Room } from "./pages/Room";
import { Setup } from "./pages/Setup";
import { setLang, t, useLang } from "./strings";
import type { Member } from "./types";

type Phase =
  | { kind: "loading" }
  | { kind: "offline" }
  | { kind: "setup"; publicUrl: string; startAt: 0 | 1 | 2 }
  | { kind: "login" }
  | { kind: "app"; me: Member };

function Shell({ me, onAuthLost, onMeChanged }: { me: Member; onAuthLost: () => void; onMeChanged: (me: Member) => void }) {
  const [live, dispatch] = useLive();
  const ctx = useMemo(() => ({ live, dispatch, me, onAuthLost, onMeChanged }), [live, dispatch, me, onAuthLost, onMeChanged]);

  return (
    <AppContext.Provider value={ctx}>
      <Routes>
        <Route path="/" element={<Room />} />
        <Route path="/geral" element={<Manage tab="general" />} />
        <Route path="/bots" element={<Manage tab="bots" />} />
        <Route path="/config" element={<Manage tab="audit" />} />
        <Route path="/servidor" element={<Manage tab="server" />} />
        <Route path="/aparencia" element={<Manage tab="appearance" />} />
        <Route path="*" element={<Navigate to="/" replace />} />
      </Routes>
    </AppContext.Provider>
  );
}

export function App() {
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  // trocar o idioma redesenha o painel inteiro, sem perder o que está na tela
  useLang();

  const boot = useCallback(async () => {
    try {
      const status = await api.setupStatus();
      setLang(status.lang);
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
  const onMeChanged = useCallback((me: Member) => setPhase({ kind: "app", me }), []);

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
          <Shell me={phase.me} onAuthLost={onAuthLost} onMeChanged={onMeChanged} />
        </BrowserRouter>
      );
  }
}
