import { useState, type ReactNode } from "react";
import { t } from "../strings";
import type { Room } from "../types";
import { Icon } from "./ui";

interface Props {
  rooms: Room[];
  roomId: number | null;
  onPick: (id: number) => void;
  onCreate: (name: string) => Promise<void>;
  /** Conteúdo acima da lista (os fabricantes, na gaveta do celular). */
  header?: ReactNode;
  /** Conteúdo abaixo de "Nova sala" (convidar e gerência, na gaveta do celular). */
  footer?: ReactNode;
}

export function RoomList({ rooms, roomId, onPick, onCreate, header, footer }: Props) {
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || busy) return;
    setBusy(true);
    try {
      await onCreate(name.trim());
      setName("");
      setCreating(false);
    } catch {
      // quem chamou já mostrou o erro; o formulário fica aberto para tentar de novo
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="rooms">
      {header}
      <div className="rooms-head">
        <h2>{t.room.rooms}</h2>
        <span className="glass-pill count-pill">{t.shell.roomCount(rooms.length)}</span>
      </div>
      <ul className="rooms-list">
        {rooms.map((r) => (
          <li key={r.id}>
            <button type="button" className={`room-link${r.id === roomId ? " is-current" : ""}`} aria-current={r.id === roomId ? "page" : undefined} onClick={() => onPick(r.id)}>
              <Icon name="hash" size={15} />
              <span className="room-name">{r.name}</span>
              {r.paused ? (
                <span className="room-paused" title={t.room.pausedBadge}>
                  <Icon name="pause" size={13} />
                  <span className="sr-only">{t.room.pausedBadge}</span>
                </span>
              ) : null}
            </button>
          </li>
        ))}
      </ul>
      <div className="rooms-foot">
        {creating ? (
          <form onSubmit={submit} className="room-new">
            <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t.room.newRoomName} aria-label={t.room.newRoomName} maxLength={60} autoFocus />
            <div className="actions">
              <button type="button" className="btn btn-quiet" onClick={() => setCreating(false)}>
                {t.common.cancel}
              </button>
              <button type="submit" className="btn btn-primary" disabled={!name.trim() || busy}>
                {t.room.create}
              </button>
            </div>
          </form>
        ) : (
          <button type="button" className="btn btn-wide" onClick={() => setCreating(true)}>
            <Icon name="plus" size={16} /> {t.room.newRoom}
          </button>
        )}
        {footer}
      </div>
    </div>
  );
}
