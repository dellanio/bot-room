import { useState, type ReactNode } from "react";
import { t } from "../strings";
import type { Member, Provider, Room } from "../types";
import { Avatar, Icon, StatusDot } from "./ui";

const TREE_KEY = "botroom.tree";

function storedTree(): number[] | null {
  try {
    const raw = JSON.parse(localStorage.getItem(TREE_KEY) ?? "null");
    return Array.isArray(raw) ? raw.filter((x): x is number => typeof x === "number") : null;
  } catch {
    return null;
  }
}

interface Props {
  rooms: Room[];
  roomId: number | null;
  onPick: (id: number) => void;
  onCreate: (name: string) => Promise<void>;
  /** Todos os bots cadastrados; cada um diz em quais salas está. */
  bots: Member[];
  /** Fabricante destacado pelo trilho: os bots dos outros ficam esmaecidos. */
  highlight?: Provider | null;
  /** Clique num bot da árvore: abrir a sala dele e pôr a menção no campo de texto. */
  onMention: (roomId: number, handle: string) => void;
  /** Conteúdo acima da lista (os fabricantes, na gaveta do celular). */
  header?: ReactNode;
  /** Conteúdo abaixo de "Nova sala" (convidar e gerência, na gaveta do celular). */
  footer?: ReactNode;
}

/** Salas em árvore: cada sala abre e mostra os bots que estão nela. */
export function RoomList({ rooms, roomId, onPick, onCreate, bots, highlight = null, onMention, header, footer }: Props) {
  // salas com a árvore aberta; sem escolha guardada, só a sala atual
  const [open, setOpen] = useState<number[]>(() => storedTree() ?? (roomId ? [roomId] : []));
  const saveOpen = (next: number[]) => {
    localStorage.setItem(TREE_KEY, JSON.stringify(next));
    setOpen(next);
  };
  const toggle = (id: number) => saveOpen(open.includes(id) ? open.filter((x) => x !== id) : [...open, id]);
  const allOpen = rooms.length > 0 && rooms.every((r) => open.includes(r.id));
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
        <button type="button" className="btn btn-icon rooms-toggle" aria-label={t.shell.toggleAllTrees} title={t.shell.toggleAllTrees} onClick={() => saveOpen(allOpen ? [] : rooms.map((r) => r.id))}>
          <Icon name="unfold" size={15} />
        </button>
      </div>
      <ul className="rooms-list">
        {rooms.map((r) => {
          const inRoom = bots.filter((b) => b.rooms?.includes(r.id));
          const expanded = open.includes(r.id);
          return (
            <li key={r.id} className="room-node">
              <div className={`room-row${r.id === roomId ? " is-current" : ""}`}>
                <button type="button" className="room-chevron" aria-expanded={expanded} aria-label={t.shell.toggleTree(r.name)} title={t.shell.toggleTree(r.name)} onClick={() => toggle(r.id)}>
                  <Icon name="chevron" size={13} />
                </button>
                <button type="button" className="room-link" aria-current={r.id === roomId ? "page" : undefined} onClick={() => onPick(r.id)}>
                  <span className="room-hash" aria-hidden="true">
                    #
                  </span>
                  <span className="room-name">{r.name}</span>
                  {r.paused ? (
                    <span className="room-paused" title={t.room.pausedBadge}>
                      <Icon name="pause" size={13} />
                      <span className="sr-only">{t.room.pausedBadge}</span>
                    </span>
                  ) : null}
                  <span className="room-count" title={t.bots.count(inRoom.length)}>
                    {inRoom.length}
                  </span>
                </button>
              </div>
              {expanded ? (
                <ul className="room-tree" aria-label={t.shell.botsIn(r.name)}>
                  {inRoom.map((b) => (
                    <li key={b.id} className="tree-item">
                      <button
                        type="button"
                        className={`tree-bot${b.paused || (highlight !== null && b.provider !== highlight) ? " is-dim" : ""}`}
                        title={t.shell.mentionTip(b.handle)}
                        onClick={() => onMention(r.id, b.handle)}
                      >
                        <Avatar name={b.name} handle={b.handle} url={b.avatar_url} provider={b.provider} size={18} />
                        <span className="tree-bot-name">{b.name}</span>
                        <span className="tree-at" aria-hidden="true">
                          @
                        </span>
                        <StatusDot status={b.status} label={false} />
                      </button>
                    </li>
                  ))}
                  {inRoom.length === 0 ? <li className="tree-empty">{t.shell.treeEmpty}</li> : null}
                </ul>
              ) : null}
            </li>
          );
        })}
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
