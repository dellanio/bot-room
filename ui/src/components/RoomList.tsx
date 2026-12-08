import { useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { shownProvider } from "../providers";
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
  /** Trocar o nome de uma sala (botão direito ou F2 sobre ela). */
  onRename: (roomId: number, name: string) => Promise<void>;
  /** Conteúdo acima da lista (os fabricantes, na gaveta do celular). */
  header?: ReactNode;
  /** Conteúdo abaixo de "Nova sala" (convidar e gerência, na gaveta do celular). */
  footer?: ReactNode;
}

/** Salas em árvore: cada sala abre e mostra os bots que estão nela. */
export function RoomList({ rooms, roomId, onPick, onCreate, bots, highlight = null, onMention, onRename, header, footer }: Props) {
  // salas com a árvore aberta; sem escolha guardada, só a sala atual
  const [open, setOpen] = useState<number[]>(() => storedTree() ?? (roomId ? [roomId] : []));
  const saveOpen = (next: number[]) => {
    localStorage.setItem(TREE_KEY, JSON.stringify(next));
    setOpen(next);
  };
  const toggle = (id: number) => saveOpen(open.includes(id) ? open.filter((x) => x !== id) : [...open, id]);
  // renomear: o menu do botão direito e, depois, o campo no lugar do nome
  const [menu, setMenu] = useState<{ id: number; x: number; y: number } | null>(null);
  const [editing, setEditing] = useState<number | null>(null);
  const [draft, setDraft] = useState("");
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menu) return;
    const away = (e: Event) => {
      if (!menuRef.current?.contains(e.target as Node)) setMenu(null);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenu(null);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("scroll", away, true);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("scroll", away, true);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);

  const startRename = (r: Room) => {
    setMenu(null);
    setDraft(r.name);
    setEditing(r.id);
  };
  const commitRename = (r: Room) => {
    if (editing !== r.id) return;
    setEditing(null);
    const next = draft.trim();
    if (!next || next === r.name || [...next].length > 60) return;
    // quem chamou já mostra o erro; aqui o nome antigo simplesmente continua
    void onRename(r.id, next).catch(() => undefined);
  };

  // com um tipo escolhido no trilho, só entram as salas em que há bot dele
  const shown = highlight === null ? rooms : rooms.filter((r) => bots.some((b) => b.rooms?.includes(r.id) && shownProvider(b) === highlight));
  const allOpen = shown.length > 0 && shown.every((r) => open.includes(r.id));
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
        <span className="glass-pill count-pill">{t.shell.roomCount(shown.length)}</span>
        <button type="button" className="btn btn-icon rooms-toggle" aria-label={t.shell.toggleAllTrees} title={t.shell.toggleAllTrees} onClick={() => saveOpen(allOpen ? [] : shown.map((r) => r.id))}>
          <Icon name="unfold" size={15} />
        </button>
      </div>
      {highlight !== null && shown.length === 0 ? <p className="muted rooms-empty">{t.shell.filterEmpty}</p> : null}
      <ul className="rooms-list">
        {shown.map((r) => {
          const inRoom = bots.filter((b) => b.rooms?.includes(r.id));
          const expanded = open.includes(r.id);
          return (
            <li key={r.id} className="room-node">
              <div
                className={`room-row${r.id === roomId ? " is-current" : ""}`}
                onContextMenu={(e) => {
                  e.preventDefault();
                  setMenu({ id: r.id, x: e.clientX, y: e.clientY });
                }}
              >
                <button type="button" className="room-chevron" aria-expanded={expanded} aria-label={t.shell.toggleTree(r.name)} title={t.shell.toggleTree(r.name)} onClick={() => toggle(r.id)}>
                  <Icon name="chevron" size={13} />
                </button>
                {editing === r.id ? (
                  <input
                    className="room-rename"
                    value={draft}
                    maxLength={60}
                    autoFocus
                    aria-label={t.room.renameField(r.name)}
                    onFocus={(e) => e.currentTarget.select()}
                    onChange={(e) => setDraft(e.target.value)}
                    onBlur={() => commitRename(r)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        commitRename(r);
                      } else if (e.key === "Escape") {
                        e.preventDefault();
                        setEditing(null);
                      }
                    }}
                  />
                ) : (
                  <button type="button" className="room-link" aria-current={r.id === roomId ? "page" : undefined} onClick={() => onPick(r.id)}
                      onKeyDown={(e) => {
                        if (e.key === "F2") {
                          e.preventDefault();
                          startRename(r);
                        }
                      }}
                    >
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
                )}
              </div>
              {expanded ? (
                <ul className="room-tree" aria-label={t.shell.botsIn(r.name)}>
                  {inRoom.map((b) => (
                    <li key={b.id} className="tree-item">
                      <button
                        type="button"
                        className={`tree-bot${b.paused || (highlight !== null && shownProvider(b) !== highlight) ? " is-dim" : ""}`}
                        title={t.shell.mentionTip(b.handle)}
                        onClick={() => onMention(r.id, b.handle)}
                      >
                        <Avatar name={b.name} handle={b.handle} url={b.avatar_url} provider={b.provider} guess size={18} />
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
      {/* no corpo da página: o painel de vidro deslocaria um elemento de posição fixa */}
      {menu
        ? createPortal(
        <div ref={menuRef} role="menu" className="ctx-menu" style={{ left: menu.x, top: menu.y }}>
          <button
            type="button"
            role="menuitem"
            className="tab-menu-item"
            autoFocus
            onClick={() => {
              const r = rooms.find((x) => x.id === menu.id);
              if (r) startRename(r);
            }}
          >
            {t.room.rename}
          </button>
        </div>,
            document.body,
          )
        : null}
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
