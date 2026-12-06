import { useCallback, useEffect, useMemo, useState } from "react";
import { api, ApiError } from "../api";
import { Composer } from "../components/Composer";
import { MemberList } from "../components/MemberList";
import { MessageList } from "../components/MessageList";
import { Icon } from "../components/ui";
import { useApp } from "../context";
import { t } from "../strings";
import type { Member, Room as RoomT } from "../types";

const PAGE = 50;

export function Room() {
  const { live, dispatch, me, onAuthLost } = useApp();
  const [rooms, setRooms] = useState<RoomT[]>([]);
  const [roomId, setRoomId] = useState<number | null>(() => Number(localStorage.getItem("botroom.room")) || null);
  const [members, setMembers] = useState<Member[]>([]);
  const [hasOlder, setHasOlder] = useState<Record<number, boolean>>({});
  const [drawer, setDrawer] = useState(false);
  const [creating, setCreating] = useState(false);
  const [newName, setNewName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const fail = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) onAuthLost();
      else setError(e instanceof ApiError && e.status === 0 ? t.errors.offline : t.errors.generic);
    },
    [onAuthLost],
  );

  useEffect(() => {
    api
      .rooms()
      .then((list) => {
        setRooms(list);
        setRoomId((cur) => (cur && list.some((r) => r.id === cur) ? cur : (list[0]?.id ?? null)));
      })
      .catch(fail);
  }, [live.roomsVersion, fail]);

  const room = rooms.find((r) => r.id === roomId) ?? null;

  useEffect(() => {
    if (roomId) localStorage.setItem("botroom.room", String(roomId));
  }, [roomId]);

  // histórico: ao entrar na sala e sempre que a conexão ao vivo volta
  useEffect(() => {
    if (!roomId) return;
    api
      .messages(roomId, undefined, PAGE)
      .then((messages) => {
        dispatch({ type: "history", room_id: roomId, messages });
        setHasOlder((h) => (roomId in h ? h : { ...h, [roomId]: messages.length === PAGE }));
        setError(null);
      })
      .catch(fail);
  }, [roomId, live.connected, dispatch, fail]);

  // membros: a cada mudança avisada pelo servidor e a cada 20 s, porque
  // "online" também depende do tempo desde o último contato
  useEffect(() => {
    if (!roomId) return;
    let alive = true;
    const load = () =>
      api
        .members(roomId)
        .then((list) => alive && setMembers(list))
        .catch(() => undefined);
    void load();
    const id = window.setInterval(load, 20_000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [roomId, live.membersVersion]);

  const messages = useMemo(() => (roomId ? (live.messages[roomId] ?? []) : []), [live.messages, roomId]);
  const notices = useMemo(() => live.notices.filter((n) => n.room_id === roomId), [live.notices, roomId]);
  const handles = useMemo(() => members.map((m) => m.handle), [members]);
  const names = useMemo(() => Object.fromEntries(members.map((m) => [m.id, m.name])), [members]);

  const loadOlder = () => {
    if (!roomId || messages.length === 0) return;
    api
      .messages(roomId, messages[0].id, PAGE)
      .then((older) => {
        dispatch({ type: "older", room_id: roomId, messages: older });
        setHasOlder((h) => ({ ...h, [roomId]: older.length === PAGE }));
      })
      .catch(fail);
  };

  const send = async (text: string) => {
    if (!roomId) return;
    try {
      const message = await api.post(roomId, text);
      dispatch({ type: "message", room_id: roomId, message });
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) onAuthLost();
      throw new Error(e instanceof ApiError && e.message !== e.code ? e.message : e instanceof ApiError && e.status === 0 ? t.errors.offline : t.errors.generic);
    }
  };

  const togglePause = (m: Member) => {
    setMembers((list) => list.map((x) => (x.id === m.id ? { ...x, paused: !m.paused, status: !m.paused ? "paused" : x.status } : x)));
    api.updateBot(m.id, { paused: !m.paused }).catch(fail);
  };

  const toggleRoomPause = () => {
    if (!room) return;
    api
      .updateRoom(room.id, { paused: !room.paused })
      .then((r) => setRooms((list) => list.map((x) => (x.id === r.id ? r : x))))
      .catch(fail);
  };

  const createRoom = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newName.trim()) return;
    try {
      const r = await api.createRoom(newName.trim());
      setRooms((list) => [...list, r]);
      setRoomId(r.id);
      setNewName("");
      setCreating(false);
    } catch (err) {
      fail(err);
    }
  };

  return (
    <div className="room">
      <nav className="room-rooms" aria-label={t.room.rooms}>
        <h2>{t.room.rooms}</h2>
        <ul>
          {rooms.map((r) => (
            <li key={r.id}>
              <button type="button" className={`room-link${r.id === roomId ? " is-current" : ""}`} aria-current={r.id === roomId ? "page" : undefined} onClick={() => setRoomId(r.id)}>
                <span className="room-hash" aria-hidden="true">
                  #
                </span>
                <span className="room-name">{r.name}</span>
                {r.paused ? <Icon name="pause" size={14} /> : null}
              </button>
            </li>
          ))}
        </ul>
        {creating ? (
          <form onSubmit={createRoom} className="room-new">
            <input value={newName} onChange={(e) => setNewName(e.target.value)} placeholder={t.room.newRoomName} aria-label={t.room.newRoomName} maxLength={60} autoFocus />
            <div className="actions">
              <button type="button" className="btn btn-quiet" onClick={() => setCreating(false)}>
                {t.common.cancel}
              </button>
              <button type="submit" className="btn btn-primary" disabled={!newName.trim()}>
                {t.room.create}
              </button>
            </div>
          </form>
        ) : (
          <button type="button" className="btn btn-quiet" onClick={() => setCreating(true)}>
            <Icon name="plus" size={16} /> {t.room.newRoom}
          </button>
        )}
      </nav>

      <section className="room-chat" aria-label={room?.name ?? t.nav.room}>
        <header className="room-head">
          <select className="room-select" value={roomId ?? ""} onChange={(e) => setRoomId(Number(e.target.value))} aria-label={t.room.rooms}>
            {rooms.map((r) => (
              <option key={r.id} value={r.id}>
                {r.name}
              </option>
            ))}
          </select>
          <h1 className="room-title">{room?.name ?? ""}</h1>
          <div className="room-head-actions">
            {room ? (
              <button type="button" className={`btn ${room.paused ? "btn-warn" : ""}`} onClick={toggleRoomPause} aria-pressed={room.paused}>
                <Icon name={room.paused ? "play" : "pause"} size={16} />
                <span className="hide-narrow">{room.paused ? t.room.resumeRoom : t.room.pauseRoom}</span>
              </button>
            ) : null}
            <button type="button" className="btn btn-icon room-members-toggle" onClick={() => setDrawer(true)} aria-label={t.room.showMembers}>
              <Icon name="users" />
            </button>
          </div>
        </header>
        {room?.paused ? (
          <p className="banner banner-warn" role="status">
            <Icon name="pause" size={15} /> {t.room.roomPaused}
          </p>
        ) : null}
        {error ? (
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        ) : null}
        <MessageList messages={messages} notices={notices} handles={handles} names={names} selfId={me.id} hasOlder={roomId ? hasOlder[roomId] : false} onLoadOlder={loadOlder} />
        <Composer members={members} maxChars={room?.settings.max_message_chars ?? 8000} onSend={send} />
      </section>

      <aside className={`room-members${drawer ? " is-open" : ""}`} aria-label={t.room.members}>
        <button type="button" className="btn btn-icon drawer-close" onClick={() => setDrawer(false)} aria-label={t.common.close}>
          <Icon name="x" />
        </button>
        <MemberList members={members} onTogglePause={togglePause} />
      </aside>
      {drawer ? <button type="button" className="scrim" aria-label={t.common.close} onClick={() => setDrawer(false)} /> : null}
    </div>
  );
}
