import { useEffect, type ReactNode } from "react";
import { useApp } from "../context";
import { useStored } from "../hooks";
import { t } from "../strings";
import { Icon } from "./ui";

/** Barra do topo: nome, endereço e estado do servidor, e os botões que cada tela acrescenta. */
export function TopBar({ start, end }: { start?: ReactNode; end?: ReactNode }) {
  const { live } = useApp();
  const [glow, setGlow] = useStored("botroom.glow", true);

  useEffect(() => {
    document.documentElement.dataset.glow = glow ? "on" : "off";
  }, [glow]);

  return (
    <header className="topbar">
      <div className="topbar-side">{start}</div>
      <div className="topbar-center">
        <span className="brand">{t.app}</span>
        <span className={`glass-pill server-pill ${live.connected ? "is-live" : "is-off"}`} role="status">
          <span className="server-dot" aria-hidden="true" />
          <span className="server-host">{location.host}</span>
          <span className="server-sep" aria-hidden="true">
            ·
          </span>
          <span>{live.connected ? t.conn.active : t.conn.reconnecting}</span>
        </span>
      </div>
      <div className="topbar-side topbar-end">
        <button type="button" className="btn btn-icon" aria-pressed={glow} aria-label={t.shell.glow} title={t.shell.glow} onClick={() => setGlow(!glow)}>
          <Icon name="sparkles" size={17} />
        </button>
        {end}
      </div>
    </header>
  );
}
