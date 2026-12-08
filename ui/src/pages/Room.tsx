import { useCallback, useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { api, ApiError } from "../api";
import { Composer } from "../components/Composer";
import { Drawer } from "../components/Drawer";
import { Inspector } from "../components/Inspector";
import { InviteModal } from "../components/InviteModal";
import { MessageList } from "../components/MessageList";
import { Rail } from "../components/Rail";
import { RoomList } from "../components/RoomList";
import { RoomTabs } from "../components/RoomTabs";
import { TopBar } from "../components/TopBar";
import { Icon } from "../components/ui";
import { useApp } from "../context";
import { useLayout, useStored } from "../hooks";
import { chainBlocked, chainDepth } from "../live";
import { providerOf } from "../providers";
import { t } from "../strings";
import type { Member, Provider, Room as RoomT } from "../types";

const PAGE = 50;
const TABS_KEY = "botroom.tabs";

/** Abas guardadas da última visita; nada guardado quer dizer "abra todas as salas". */
function storedTabs(): number[] | null {
  try {
    const raw = JSON.parse(localStorage.getItem(TABS_KEY) ?? "null");
    return Array.isArray(raw) ? raw.filter((x): x is number => typeof x === "number") : null;
  } catch {
    return null;
  }
}

export function Room() {
  const { live, dispatch, me, onAuthLost } = useApp();
  const [rooms, setRooms] = useState<RoomT[]>([]);
  const [roomId, setRoomId] = useState<number | null>(() => Number(localStorage.getItem("botroom.room")) || null);
  const [members, setMembers] = useState<Member[]>([]);
  const [hasOlder, setHasOlder] = useState<Record<number, boolean>>({});
  const [bots, setBots] = useState<Member[]>([]);
  const [maker, setMaker] = useState<Provider | null>(null);
  const [roomsOpen, setRoomsOpen] = useState(false);
  const [inspectorOpen, setInspectorOpen] = useState(false);
  const [inspectorOn, setInspectorOn] = useStored("botroom.inspector", true);
  const [error, setError] = useState<string | null>(null);
  const layout = useLayout();
  const [inviting, setInviting] = useState(false);
  const [tabs, setTabs] = useState<number[] | null>(storedTabs);
  const [mention, setMention] = useState<{ handle: string; n: number } | null>(null);

  // mudou a arrumação da tela: nenhuma gaveta fica aberta por cima da nova
  useEffect(() => {
    setRoomsOpen(false);
    setInspectorOpen(false);
  }, [layout]);

  // todos os bots cadastrados: o trilho mostra os fabricantes e a árvore, quem está em cada
  // sala. Recarrega a cada aviso do servidor e a cada 20 s ("online" depende do tempo).
  useEffect(() => {
    let alive = true;
    const load = () =>
      api
        .bots()
        .then((list) => alive && setBots(list))
        .catch(() => undefined);
    void load();
    const id = window.setInterval(load, 20_000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [live.botsVersion, live.membersVersion]);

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

  // abas: só de salas que existem, e a sala aberta sempre tem a sua
  const openTabs = useMemo(() => {
    const known = (tabs ?? rooms.map((r) => r.id)).filter((id) => rooms.some((r) => r.id === id));
    return roomId && rooms.some((r) => r.id === roomId) && !known.includes(roomId) ? [...known, roomId] : known;
  }, [tabs, rooms, roomId]);
  const saveTabs = (next: number[]) => {
    localStorage.setItem(TABS_KEY, JSON.stringify(next));
    setTabs(next);
  };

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

  const createRoom = async (name: string) => {
    try {
      const r = await api.createRoom(name);
      setRooms((list) => [...list, r]);
      saveTabs([...openTabs, r.id]);
      setRoomId(r.id);
    } catch (err) {
      fail(err);
      throw err;
    }
  };

  const renameRoom = async (id: number, name: string) => {
    try {
      const r = await api.updateRoom(id, { name });
      setRooms((list) => list.map((x) => (x.id === r.id ? r : x)));
    } catch (err) {
      fail(err);
      throw err;
    }
  };

  const pickRoom = (id: number) => {
    if (!openTabs.includes(id)) saveTabs([...openTabs, id]);
    setRoomId(id);
    setRoomsOpen(false);
  };

  const closeTab = (id: number) => {
    if (openTabs.length <= 1) return;
    const at = openTabs.indexOf(id);
    const next = openTabs.filter((x) => x !== id);
    saveTabs(next);
    if (id === roomId) setRoomId(next[Math.max(0, at - 1)]);
  };

  const mentionIn = (id: number, handle: string) => {
    pickRoom(id);
    setMention((m) => ({ handle, n: (m?.n ?? 0) + 1 }));
  };

  const invite = () => {
    setRoomsOpen(false);
    setInspectorOpen(false);
    setInviting(true);
  };

  const narrow = layout === "narrow";
  const depth = chainDepth(messages);
  const blocked = chainBlocked(messages, notices);
  const toggleInspector = () => (layout === "wide" ? setInspectorOn(!inspectorOn) : setInspectorOpen((v) => !v));

  return (
    <div className="app">
      <TopBar
        start={
          narrow ? (
            <button type="button" className="btn btn-icon" onClick={() => setRoomsOpen(true)} aria-label={t.shell.showRooms} title={t.shell.showRooms}>
              <Icon name="menu" />
            </button>
          ) : null
        }
        end={
          <button type="button" className="btn btn-icon" onClick={toggleInspector} aria-label={t.shell.toggleInspector} title={t.shell.toggleInspector} aria-pressed={layout === "wide" ? inspectorOn : undefined}>
            <Icon name="panel" size={17} />
          </button>
        }
      />
      <div className="workspace">
        {narrow ? null : <Rail bots={bots} selected={maker} onSelect={setMaker} onInvite={invite} />}
        <div className="cols">
          <Drawer side="left" modal={narrow} open={roomsOpen} onClose={() => setRoomsOpen(false)} label={t.room.rooms}>
            <RoomList
              rooms={rooms}
              roomId={roomId}
              onPick={pickRoom}
              onCreate={createRoom}
              bots={bots}
              highlight={maker}
              onMention={mentionIn}
              onRename={renameRoom}
              header={narrow ? <Rail bots={bots} selected={maker} onSelect={setMaker} onInvite={invite} compact /> : null}
              footer={
                narrow ? (
                  <div className="rooms-extra">
                    <button type="button" className="btn btn-wide" onClick={invite}>
                      <Icon name="plus" size={16} /> {t.room.addBot}
                    </button>
                    <Link className="btn btn-quiet btn-wide" to="/bots">
                      <Icon name="gear" size={16} /> {t.shell.manage}
                    </Link>
                  </div>
                ) : null
              }
            />
          </Drawer>

          <section className="col col-chat" aria-label={room?.name ?? t.nav.room}>
            <RoomTabs rooms={rooms} open={openTabs} roomId={roomId} bots={bots} onPick={pickRoom} onClose={closeTab} onCreate={createRoom} />
            <div className="chat-surface">
              <header className="room-head">
                <h1 className="room-title">
                  <span className="room-hash" aria-hidden="true">
                    #
                  </span>
                  {room?.name ?? ""}
                </h1>
                {room ? (
                  <span className={`badge ${room.paused ? "badge-warn" : live.connected ? "badge-live" : "badge-off"}`}>
                    <span className="badge-dot" aria-hidden="true" />
                    {room.paused ? t.room.pausedBadge : live.connected ? t.conn.live : t.conn.reconnecting}
                  </span>
                ) : null}
                <div className="room-head-actions">
                  {room ? (
                    <span className="glass-pill chain-pill" title={t.room.chainTip}>
                      <Icon name="shield" size={14} />
                      <span className="hide-narrow">{t.room.chain(depth, room.settings.max_chain_depth)}</span>
                      <span className="show-narrow" aria-hidden="true">
                        {t.room.chainShort(depth, room.settings.max_chain_depth)}
                      </span>
                    </span>
                  ) : null}
                  {room ? (
                    <button type="button" className={`btn ${room.paused ? "btn-warn" : ""}`} onClick={toggleRoomPause} aria-pressed={room.paused}>
                      <Icon name={room.paused ? "play" : "pause"} size={16} />
                      <span className="hide-narrow">{room.paused ? t.room.resumeRoom : t.room.pauseRoom}</span>
                    </button>
                  ) : null}
                </div>
              </header>
              {room?.paused ? (
                <p className="banner banner-warn" role="status">
                  <Icon name="pause" size={15} /> {t.room.roomPaused}
                </p>
              ) : null}
              {maker ? (
                <p className="banner banner-info" role="status">
                  {t.shell.highlighting(providerOf(maker).name)}
                  <button type="button" className="btn btn-quiet banner-action" onClick={() => setMaker(null)}>
                    {t.shell.showAll}
                  </button>
                </p>
              ) : null}
              {blocked ? (
                <p className="banner banner-warn" role="status">
                  <Icon name="alert" size={15} /> {t.room.chainBlocked}
                </p>
              ) : null}
              {error ? (
                <p className="banner banner-error" role="alert">
                  {error}
                </p>
              ) : null}
              <MessageList messages={messages} notices={notices} handles={handles} names={names} selfId={me.id} selfAvatarUrl={me.avatar_url} hasOlder={roomId ? hasOlder[roomId] : false} onLoadOlder={loadOlder} highlight={maker} />
              <Composer members={members} maxChars={room?.settings.max_message_chars ?? 8000} onSend={send} roomId={roomId} mention={mention} />
            </div>
          </section>

          {layout === "wide" && !inspectorOn ? null : (
            <Drawer side="right" modal={layout !== "wide"} open={inspectorOpen} onClose={() => setInspectorOpen(false)} label={t.shell.inspector}>
              <Inspector room={room} members={members} highlight={maker} onTogglePause={togglePause} onRoomSaved={(r) => setRooms((list) => list.map((x) => (x.id === r.id ? r : x)))} onInvite={invite} onError={fail} />
            </Drawer>
          )}
        </div>
      </div>
      {inviting ? <InviteModal roomId={roomId} onClose={() => setInviting(false)} /> : null}
    </div>
  );
}
