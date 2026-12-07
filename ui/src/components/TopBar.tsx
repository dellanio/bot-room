import { useEffect, useState, type ReactNode } from "react";
import { useApp } from "../context";
import { copyText, useServerUrl, useStored } from "../hooks";
import { t } from "../strings";
import { Icon } from "./ui";

/** Barra do topo: nome, endereço e estado do servidor, e os botões que cada tela acrescenta. */
export function TopBar({ start, end }: { start?: ReactNode; end?: ReactNode }) {
  const { live } = useApp();
  const [glow, setGlow] = useStored("botroom.glow", true);

  const url = useServerUrl();
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const id = window.setTimeout(() => setCopied(false), 2500);
    return () => window.clearTimeout(id);
  }, [copied]);

  useEffect(() => {
    document.documentElement.dataset.glow = glow ? "on" : "off";
  }, [glow]);

  return (
    <header className="topbar">
      <div className="topbar-side">{start}</div>
      <div className="topbar-center">
        <span className="brand">
          <img src="/favicon-192.png" alt="" width={24} height={24} />
          <span>{t.app}</span>
        </span>
        <span className={`glass-pill server-pill ${live.connected ? "is-live" : "is-off"}`} role="status">
          <span className="server-dot" aria-hidden="true" />
          <span className="server-host">{url.replace(/^https?:\/\//, "").replace(/\/$/, "")}</span>
          <span className="server-sep" aria-hidden="true">
            ·
          </span>
          <span>{live.connected ? t.conn.active : t.conn.reconnecting}</span>
        </span>
        <button
          type="button"
          className="btn btn-icon copy-address"
          data-copied={copied || undefined}
          aria-label={copied ? t.common.copied : t.shell.copyAddress}
          title={copied ? t.common.copied : `${t.shell.copyAddress}: ${url}`}
          onClick={() => void copyText(url).then(setCopied)}
        >
          <Icon name={copied ? "check" : "copy"} size={15} />
        </button>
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
