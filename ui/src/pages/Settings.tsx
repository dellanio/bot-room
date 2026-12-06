import { useCallback, useEffect, useState } from "react";
import { api, ApiError } from "../api";
import { Spinner } from "../components/ui";
import { useApp } from "../context";
import { clock, fullTime } from "../format";
import { t } from "../strings";
import type { AuditEvent, Room, RoomSettings } from "../types";

const PAGE = 50;

/** Mesmas faixas que o servidor valida. */
const LIMITS: { key: "max_chain_depth" | "bot_msgs_per_min" | "room_msgs_per_min" | "max_message_chars"; min: number; max: number }[] = [
  { key: "max_chain_depth", min: 1, max: 50 },
  { key: "bot_msgs_per_min", min: 1, max: 120 },
  { key: "room_msgs_per_min", min: 1, max: 600 },
  { key: "max_message_chars", min: 100, max: 32000 },
];
const FLAGS = ["human_unaddressed_is_all", "bots_can_mention_all"] as const;

function RoomForm({ room, onSaved, onError }: { room: Room; onSaved: (r: Room) => void; onError: (e: unknown) => void }) {
  const [name, setName] = useState(room.name);
  const [s, setS] = useState<RoomSettings>(room.settings);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);

  const bad = LIMITS.filter((l) => !Number.isInteger(s[l.key]) || s[l.key] < l.min || s[l.key] > l.max).map((l) => l.key);
  const dirty = name.trim() !== room.name || JSON.stringify(s) !== JSON.stringify(room.settings);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy || bad.length || !name.trim()) return;
    setBusy(true);
    try {
      onSaved(await api.updateRoom(room.id, { name: name.trim(), settings: s }));
      setSaved(true);
    } catch (err) {
      onError(err);
    } finally {
      setBusy(false);
    }
  };

  const change = (patch: Partial<RoomSettings>) => {
    setSaved(false);
    setS((cur) => ({ ...cur, ...patch }));
  };

  return (
    <form className="form-panel" onSubmit={submit} noValidate>
      <label className="field">
        <span>{t.settings.roomName}</span>
        <input
          value={name}
          onChange={(e) => {
            setSaved(false);
            setName(e.target.value);
          }}
          maxLength={60}
          required
        />
      </label>
      <div>
        <h3 className="form-title">{t.settings.limits}</h3>
        <p className="muted">{t.settings.limitsIntro}</p>
      </div>
      <div className="form-grid">
        {LIMITS.map((l) => (
          <label key={l.key} className="field">
            <span>{t.settings[l.key]}</span>
            <input
              type="number"
              inputMode="numeric"
              min={l.min}
              max={l.max}
              step={1}
              value={Number.isNaN(s[l.key]) ? "" : s[l.key]}
              onChange={(e) => change({ [l.key]: e.target.value === "" ? NaN : Number(e.target.value) })}
              aria-invalid={bad.includes(l.key)}
            />
            <small className={bad.includes(l.key) ? "field-error" : undefined}>{t.settings.range(l.min, l.max)}</small>
          </label>
        ))}
      </div>
      {FLAGS.map((f) => (
        <label key={f} className="checkrow">
          <input type="checkbox" checked={s[f]} onChange={(e) => change({ [f]: e.target.checked })} />
          <span className="checkrow-label">{t.settings[f]}</span>
        </label>
      ))}
      <div className="actions">
        <span className="muted actions-note" role="status">
          {bad.length ? t.settings.invalid : saved && !dirty ? t.settings.saved : ""}
        </span>
        <button type="submit" className="btn btn-primary" disabled={busy || !dirty || bad.length > 0 || !name.trim()}>
          {busy ? t.common.saving : t.common.save}
        </button>
      </div>
    </form>
  );
}

function detailText(e: AuditEvent): string {
  const d = e.detail ?? {};
  const parts: string[] = [];
  if (typeof d.code === "string") parts.push(t.rejections[d.code] ?? d.code);
  if (typeof d.excerpt === "string" && d.excerpt) parts.push(`“${d.excerpt}”`);
  if (typeof d.handle === "string") parts.push(`@${d.handle}`);
  if (typeof d.name === "string") parts.push(d.name);
  if (typeof d.limit === "number") parts.push(`${t.settings.limitWord} ${d.limit}`);
  if (typeof d.from === "string") parts.push(d.from);
  if (d.regenerated === true) parts.push(t.settings.regenerated);
  return parts.join(" · ");
}

function Audit({ rooms, onError }: { rooms: Room[]; onError: (e: unknown) => void }) {
  const [events, setEvents] = useState<AuditEvent[] | null>(null);
  const [kind, setKind] = useState("");
  const [more, setMore] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    setEvents(null);
    api
      .events(undefined, kind || undefined, PAGE)
      .then((list) => {
        if (!alive) return;
        setEvents(list);
        setMore(list.length === PAGE);
      })
      .catch((e) => alive && onError(e));
    return () => {
      alive = false;
    };
  }, [kind, onError]);

  const loadMore = () => {
    if (!events?.length || busy) return;
    setBusy(true);
    api
      .events(events[events.length - 1].id, kind || undefined, PAGE)
      .then((list) => {
        setEvents((cur) => [...(cur ?? []), ...list]);
        setMore(list.length === PAGE);
      })
      .catch(onError)
      .finally(() => setBusy(false));
  };

  return (
    <section className="section" aria-labelledby="audit-title">
      <header className="page-head">
        <div>
          <h2 id="audit-title">{t.settings.audit}</h2>
          <p className="muted">{t.settings.auditIntro}</p>
        </div>
        <select className="filter" value={kind} onChange={(e) => setKind(e.target.value)} aria-label={t.settings.what}>
          <option value="">{t.settings.filterAll}</option>
          {Object.entries(t.events).map(([k, label]) => (
            <option key={k} value={k}>
              {label}
            </option>
          ))}
        </select>
      </header>
      {events === null ? (
        <Spinner />
      ) : events.length === 0 ? (
        <p className="empty">{t.settings.auditEmpty}</p>
      ) : (
        <div className="audit-wrap" tabIndex={0} role="region" aria-labelledby="audit-title">
          <table className="audit">
            <thead>
              <tr>
                <th scope="col">{t.settings.when}</th>
                <th scope="col">{t.settings.what}</th>
                <th scope="col">{t.settings.who}</th>
                <th scope="col">{t.settings.where}</th>
                <th scope="col">{t.settings.detail}</th>
              </tr>
            </thead>
            <tbody>
              {events.map((e) => (
                <tr key={e.id}>
                  <td title={fullTime(e.at)}>{clock(e.at)}</td>
                  <td>{t.events[e.kind] ?? e.kind}</td>
                  <td>{e.actor ? e.actor.name : ""}</td>
                  <td>{e.room_id ? (rooms.find((r) => r.id === e.room_id)?.name ?? "") : ""}</td>
                  <td>{detailText(e)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {more ? (
        <div className="actions actions-center">
          <button type="button" className="btn" onClick={loadMore} disabled={busy}>
            {busy ? t.common.loading : t.settings.more}
          </button>
        </div>
      ) : null}
    </section>
  );
}

export function Settings() {
  const { live, onAuthLost } = useApp();
  const [rooms, setRooms] = useState<Room[] | null>(null);
  const [roomId, setRoomId] = useState<number | null>(() => Number(localStorage.getItem("botroom.room")) || null);
  const [error, setError] = useState<string | null>(null);

  const fail = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) onAuthLost();
      else setError(e instanceof ApiError && e.status === 0 ? t.errors.offline : e instanceof ApiError && e.message !== e.code ? e.message : t.errors.generic);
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

  const room = rooms?.find((r) => r.id === roomId) ?? null;

  return (
    <main className="page">
      <div className="page-inner">
        <header className="page-head">
          <div>
            <h1>{t.settings.title}</h1>
          </div>
          {rooms && rooms.length > 1 ? (
            <label className="field field-inline">
              <span>{t.settings.where}</span>
              <select className="filter" value={roomId ?? ""} onChange={(e) => setRoomId(Number(e.target.value))}>
                {rooms.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name}
                  </option>
                ))}
              </select>
            </label>
          ) : null}
        </header>

        {error ? (
          <p className="callout callout-error" role="alert">
            {error}
          </p>
        ) : null}

        <section className="section" aria-label={t.settings.room}>
          {rooms === null ? (
            <Spinner />
          ) : room ? (
            <RoomForm
              key={room.id}
              room={room}
              onError={fail}
              onSaved={(r) => {
                setError(null);
                setRooms((list) => (list ?? []).map((x) => (x.id === r.id ? r : x)));
              }}
            />
          ) : (
            <p className="empty">{t.settings.noRoom}</p>
          )}
        </section>

        <Audit rooms={rooms ?? []} onError={fail} />
      </div>
    </main>
  );
}
