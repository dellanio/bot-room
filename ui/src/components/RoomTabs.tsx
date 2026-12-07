import { useEffect, useRef, useState } from "react";
import { t } from "../strings";
import type { Member, Room } from "../types";
import { Icon } from "./ui";

interface Props {
  rooms: Room[];
  /** Ids das salas com aba aberta, na ordem das abas. */
  open: number[];
  roomId: number | null;
  bots: Member[];
  onPick: (id: number) => void;
  onClose: (id: number) => void;
  onCreate: (name: string) => Promise<void>;
}

/** Cor do ponto da aba: fixa por sala, espalhada pelo círculo de cores. */
const hueOf = (id: number) => (200 + id * 137) % 360;

/** Abas das salas abertas, no topo da conversa. O + reabre uma sala fechada ou cria outra. */
export function RoomTabs({ rooms, open, roomId, bots, onPick, onClose, onCreate }: Props) {
  const [menu, setMenu] = useState(false);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const tabs = open.map((id) => rooms.find((r) => r.id === id)).filter((r): r is Room => r !== undefined);
  const closed = rooms.filter((r) => !open.includes(r.id));

  // a aba da sala aberta fica à vista mesmo quando as abas não cabem na faixa
  useEffect(() => {
    wrap.current?.parentElement?.querySelector(".tab.is-current")?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [roomId, open.length]);

  // clicar fora ou apertar Esc fecha o menu
  useEffect(() => {
    if (!menu) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setMenu(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenu(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || busy) return;
    setBusy(true);
    try {
      await onCreate(name.trim());
      setName("");
      setMenu(false);
    } catch {
      // quem chamou já mostrou o erro; o menu fica aberto para tentar de novo
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="tabs">
      <div className="tabs-strip" role="tablist" aria-label={t.shell.openRooms}>
        {tabs.map((r) => (
          <div key={r.id} role="presentation" className={`tab${r.id === roomId ? " is-current" : ""}`} style={{ ["--tab" as string]: `hsl(${hueOf(r.id)} 85% 62%)` }}>
            <button type="button" role="tab" className="tab-main" aria-selected={r.id === roomId} onClick={() => onPick(r.id)}>
              <span className="tab-dot" aria-hidden="true" />
              <span className="tab-name">{r.name}</span>
              <span className="tab-sub">· {t.bots.count(bots.filter((b) => b.rooms?.includes(r.id)).length)}</span>
            </button>
            {tabs.length > 1 ? (
              <button type="button" className="tab-close" aria-label={t.shell.closeTab(r.name)} title={t.shell.closeTab(r.name)} onClick={() => onClose(r.id)}>
                <Icon name="x" size={12} />
              </button>
            ) : null}
          </div>
        ))}
      </div>
      <div className="tab-new" ref={wrap}>
        <button type="button" className="btn btn-icon tab-plus" aria-label={t.shell.openTab} title={t.shell.openTab} aria-haspopup="menu" aria-expanded={menu} onClick={() => setMenu((v) => !v)}>
          <Icon name="plus" size={15} />
        </button>
        {menu ? (
          <div className="tab-menu">
            {closed.length > 0 ? (
              <div role="menu" aria-label={t.shell.reopen}>
                <p className="tab-menu-label">{t.shell.reopen}</p>
                {closed.map((r) => (
                  <button
                    key={r.id}
                    type="button"
                    role="menuitem"
                    className="tab-menu-item"
                    onClick={() => {
                      setMenu(false);
                      onPick(r.id);
                    }}
                  >
                    <span className="room-hash" aria-hidden="true">
                      #
                    </span>
                    {r.name}
                  </button>
                ))}
              </div>
            ) : null}
            <form className="tab-menu-new" onSubmit={create}>
              <p className="tab-menu-label">{t.room.newRoom}</p>
              <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t.room.newRoomName} aria-label={t.room.newRoomName} maxLength={60} autoFocus={closed.length === 0} />
              <button type="submit" className="btn btn-primary" disabled={!name.trim() || busy}>
                {t.room.create}
              </button>
            </form>
          </div>
        ) : null}
      </div>
    </div>
  );
}
