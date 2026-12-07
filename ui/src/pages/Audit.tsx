import { useCallback, useEffect, useState } from "react";
import { api, ApiError } from "../api";
import { Spinner } from "../components/ui";
import { useApp } from "../context";
import { clock, fullTime } from "../format";
import { t } from "../strings";
import type { AuditEvent, Room } from "../types";

const PAGE = 50;

function detailText(e: AuditEvent): string {
  const d = e.detail ?? {};
  const parts: string[] = [];
  if (typeof d.code === "string") parts.push((t.rejections as Record<string, string>)[d.code] ?? d.code);
  if (typeof d.excerpt === "string" && d.excerpt) parts.push(`“${d.excerpt}”`);
  if (typeof d.text === "string" && d.text) parts.push(`“${d.text}”`);
  if (typeof d.url === "string") parts.push(d.url);
  if (typeof d.reason === "string") parts.push(d.reason);
  if (typeof d.handle === "string") parts.push(`@${d.handle}`);
  if (typeof d.name === "string") parts.push(d.name);
  if (typeof d.limit === "number") parts.push(`${t.settings.limitWord} ${d.limit}`);
  if (typeof d.from === "string") parts.push(d.from);
  if (d.regenerated === true) parts.push(t.settings.regenerated);
  return parts.join(" · ");
}

function AuditList({ rooms, onError }: { rooms: Room[]; onError: (e: unknown) => void }) {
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
          <h1 id="audit-title">{t.settings.audit}</h1>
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
                  <td>{(t.events as Record<string, string>)[e.kind] ?? e.kind}</td>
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

/** Registro de atividade: tudo que foi dito, recusado, pausado ou alterado. */
export function Audit() {
  const { live, onAuthLost } = useApp();
  const [rooms, setRooms] = useState<Room[]>([]);
  const [error, setError] = useState<string | null>(null);

  const fail = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) onAuthLost();
      else setError(e instanceof ApiError && e.status === 0 ? t.errors.offline : e instanceof ApiError && e.message !== e.code ? e.message : t.errors.generic);
    },
    [onAuthLost],
  );

  // só para mostrar o nome da sala de cada evento
  useEffect(() => {
    api.rooms().then(setRooms).catch(fail);
  }, [live.roomsVersion, fail]);

  return (
    <div className="page-inner">
      {error ? (
        <p className="callout callout-error" role="alert">
          {error}
        </p>
      ) : null}
      <AuditList rooms={rooms} onError={fail} />
    </div>
  );
}
