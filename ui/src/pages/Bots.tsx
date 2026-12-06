import { useCallback, useEffect, useId, useRef, useState } from "react";
import { api, ApiError } from "../api";
import { ConfirmDialog, InviteDialog } from "../components/InviteDialog";
import { Avatar, Icon, Spinner, StatusDot } from "../components/ui";
import { useApp } from "../context";
import { ago, fullTime } from "../format";
import { isValidHandle, suggestHandle } from "../mentions";
import { t } from "../strings";
import type { InviteResult, Member, Room } from "../types";

const AVATAR_TYPES = ["image/png", "image/jpeg", "image/webp"];
const AVATAR_MAX = 2 * 1024 * 1024;

type Confirm = { kind: "delete" | "invite" | "revoke"; bot: Member };

function RoomChecks({ rooms, value, onChange }: { rooms: Room[]; value: number[]; onChange: (ids: number[]) => void }) {
  return (
    <fieldset className="field">
      <legend>{t.bots.rooms}</legend>
      <div className="checkrow-group">
        {rooms.map((r) => (
          <label key={r.id} className="checkrow">
            <input
              type="checkbox"
              checked={value.includes(r.id)}
              onChange={(e) => onChange(e.target.checked ? [...value, r.id] : value.filter((id) => id !== r.id))}
            />
            <span className="checkrow-label">{r.name}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}

function NewBotForm({ rooms, onCreated, onCancel, onError }: { rooms: Room[]; onCreated: (r: InviteResult) => void; onCancel: () => void; onError: (e: unknown) => void }) {
  const [name, setName] = useState("");
  const [handle, setHandle] = useState("");
  const [touched, setTouched] = useState(false);
  const [description, setDescription] = useState("");
  const [roomIds, setRoomIds] = useState<number[]>(() => rooms.slice(0, 1).map((r) => r.id));
  const [tried, setTried] = useState(false);
  const [taken, setTaken] = useState(false);
  const [busy, setBusy] = useState(false);
  const hintId = useId();
  const errId = useId();

  const effective = touched ? handle : suggestHandle(name);
  const invalid = !isValidHandle(effective);
  const showInvalid = invalid && (tried || (touched && handle !== ""));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setTried(true);
    if (busy || !name.trim() || invalid) return;
    setBusy(true);
    setTaken(false);
    try {
      onCreated(await api.createBot(name.trim(), effective, description.trim(), roomIds));
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) setTaken(true);
      else onError(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="form-panel" onSubmit={submit} noValidate>
      <div className="form-grid">
        <label className="field">
          <span>{t.bots.name}</span>
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t.bots.namePlaceholder} maxLength={60} autoFocus required />
        </label>
        <div className="field">
          <label className="field">
            <span>{t.bots.handle}</span>
            <span className="input-prefix">
              <span aria-hidden="true">@</span>
              <input
                value={effective}
                onChange={(e) => {
                  setTouched(true);
                  setTaken(false);
                  setHandle(e.target.value);
                }}
                maxLength={32}
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
                aria-invalid={showInvalid || taken}
                aria-describedby={`${hintId} ${errId}`}
              />
            </span>
          </label>
          <small id={hintId}>{t.bots.handleHint}</small>
          <span id={errId} className="field-error" role="alert">
            {showInvalid ? t.bots.handleInvalid : taken ? t.bots.handleTaken : ""}
          </span>
        </div>
      </div>
      <label className="field">
        <span>{t.bots.description}</span>
        <input value={description} onChange={(e) => setDescription(e.target.value)} placeholder={t.bots.descriptionPlaceholder} maxLength={300} />
      </label>
      {rooms.length > 1 ? <RoomChecks rooms={rooms} value={roomIds} onChange={setRoomIds} /> : null}
      <div className="actions">
        <button type="button" className="btn btn-quiet" onClick={onCancel}>
          {t.common.cancel}
        </button>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {t.bots.create}
        </button>
      </div>
    </form>
  );
}

function EditBotForm({ bot, rooms, onDone, onCancel, onError }: { bot: Member; rooms: Room[]; onDone: () => void; onCancel: () => void; onError: (e: unknown) => void }) {
  const [name, setName] = useState(bot.name);
  const [description, setDescription] = useState(bot.description);
  const [roomIds, setRoomIds] = useState<number[]>(bot.rooms ?? []);
  const [busy, setBusy] = useState(false);

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (busy || !name.trim()) return;
    setBusy(true);
    try {
      await api.updateBot(bot.id, { name: name.trim(), description: description.trim() });
      const before = bot.rooms ?? [];
      await Promise.all([
        ...roomIds.filter((id) => !before.includes(id)).map((id) => api.addToRoom(id, bot.id)),
        ...before.filter((id) => !roomIds.includes(id)).map((id) => api.removeFromRoom(id, bot.id)),
      ]);
      onDone();
    } catch (err) {
      onError(err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="form-panel bot-edit" onSubmit={submit}>
      <label className="field">
        <span>{t.bots.name}</span>
        <input value={name} onChange={(e) => setName(e.target.value)} maxLength={60} required autoFocus />
      </label>
      <label className="field">
        <span>{t.bots.description}</span>
        <input value={description} onChange={(e) => setDescription(e.target.value)} placeholder={t.bots.descriptionPlaceholder} maxLength={300} />
      </label>
      <RoomChecks rooms={rooms} value={roomIds} onChange={setRoomIds} />
      <div className="actions">
        <button type="button" className="btn btn-quiet" onClick={onCancel}>
          {t.common.cancel}
        </button>
        <button type="submit" className="btn btn-primary" disabled={busy || !name.trim()}>
          {busy ? t.common.saving : t.common.save}
        </button>
      </div>
    </form>
  );
}

export function Bots() {
  const { live, onAuthLost } = useApp();
  const [bots, setBots] = useState<Member[] | null>(null);
  const [rooms, setRooms] = useState<Room[]>([]);
  const [creating, setCreating] = useState(false);
  const [editing, setEditing] = useState<number | null>(null);
  const [invite, setInvite] = useState<{ name: string; text: string } | null>(null);
  const [confirm, setConfirm] = useState<Confirm | null>(null);
  const [error, setError] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const avatarFor = useRef<number | null>(null);

  const fail = useCallback(
    (e: unknown) => {
      if (e instanceof ApiError && e.status === 401) onAuthLost();
      else setError(e instanceof ApiError && e.status === 0 ? t.errors.offline : e instanceof ApiError && e.message !== e.code ? e.message : t.errors.generic);
    },
    [onAuthLost],
  );

  const load = useCallback(() => {
    return Promise.all([api.bots(), api.rooms()])
      .then(([b, r]) => {
        setBots(b);
        setRooms(r);
      })
      .catch(fail);
  }, [fail]);

  // recarrega quando o servidor avisa mudança e a cada 20 s ("online" depende do tempo)
  useEffect(() => {
    void load();
    const id = window.setInterval(() => void load(), 20_000);
    return () => window.clearInterval(id);
  }, [load, live.botsVersion, live.membersVersion, live.roomsVersion]);

  const run = (p: Promise<unknown>) => {
    setError(null);
    return p.then(load).catch(fail);
  };

  const onConfirm = () => {
    if (!confirm) return;
    const { kind, bot } = confirm;
    setConfirm(null);
    if (kind === "delete") void run(api.deleteBot(bot.id));
    else if (kind === "revoke") void run(api.revokeToken(bot.id));
    else
      void run(
        api.newInvite(bot.id).then((r) => {
          setInvite({ name: r.bot.name, text: r.invite });
        }),
      );
  };

  const pickAvatar = (bot: Member) => {
    avatarFor.current = bot.id;
    fileInput.current?.click();
  };

  const onFile = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    const id = avatarFor.current;
    if (!file || id === null) return;
    if (!AVATAR_TYPES.includes(file.type) || file.size > AVATAR_MAX) {
      setError(t.bots.avatarBad);
      return;
    }
    void run(api.setAvatar(id, file));
  };

  const roomNames = (ids: number[] | undefined) => {
    const names = (ids ?? []).map((id) => rooms.find((r) => r.id === id)?.name).filter(Boolean);
    return names.length ? names.join(", ") : t.bots.noRooms;
  };

  const confirmText: Record<Confirm["kind"], { title: string; message: (b: Member) => string; label: string }> = {
    delete: { title: t.bots.deleteTitle, message: (b) => t.bots.deleteConfirm(b.name), label: t.bots.delete },
    invite: { title: t.bots.newInviteTitle, message: () => t.bots.newInviteConfirm, label: t.bots.newInvite },
    revoke: { title: t.bots.revokeTitle, message: () => t.bots.revokeConfirm, label: t.bots.revoke },
  };

  return (
    <main className="page">
      <div className="page-inner">
        <header className="page-head">
          <div>
            <h1>{t.bots.title}</h1>
            <p className="muted">{t.bots.intro}</p>
          </div>
          {creating ? null : (
            <button type="button" className="btn btn-primary" onClick={() => setCreating(true)}>
              <Icon name="plus" size={16} /> {t.bots.new}
            </button>
          )}
        </header>

        {error ? (
          <p className="callout callout-error" role="alert">
            {error}
          </p>
        ) : null}

        {creating ? (
          <NewBotForm
            rooms={rooms}
            onCancel={() => setCreating(false)}
            onError={fail}
            onCreated={(r) => {
              setCreating(false);
              setInvite({ name: r.bot.name, text: r.invite });
              void load();
            }}
          />
        ) : null}

        {bots === null ? (
          <Spinner />
        ) : bots.length === 0 ? (
          creating ? null : (
            <p className="empty">{t.bots.empty}</p>
          )
        ) : (
          <ul className="bot-list" aria-label={t.bots.count(bots.length)}>
            {bots.map((b) => (
              <li key={b.id} className="bot">
                <Avatar name={b.name} handle={b.handle} url={b.avatar_url} size={44} />
                <div className="bot-main">
                  <div className="bot-title">
                    <strong>{b.name}</strong>
                    <span className="muted">@{b.handle}</span>
                  </div>
                  <div className="bot-meta">
                    <StatusDot status={b.status} />
                    <span title={b.last_seen_at ? fullTime(b.last_seen_at) : undefined}>
                      {t.bots.lastSeen}: {b.last_seen_at ? ago(b.last_seen_at) : t.bots.never}
                    </span>
                    {b.entry_mode ? <span>{t.bots.mode[b.entry_mode] ?? b.entry_mode}</span> : null}
                    <span>
                      {t.bots.rooms}: {roomNames(b.rooms)}
                    </span>
                    {b.has_token ? null : <span className="bot-error">{t.bots.noToken}</span>}
                  </div>
                  {b.description ? <p className="bot-desc">{b.description}</p> : null}
                  {b.last_error ? (
                    <p className="bot-error">
                      {t.bots.lastError}: {b.last_error}
                    </p>
                  ) : null}
                </div>
                {editing === b.id ? (
                  <EditBotForm
                    bot={b}
                    rooms={rooms}
                    onCancel={() => setEditing(null)}
                    onError={fail}
                    onDone={() => {
                      setEditing(null);
                      void load();
                    }}
                  />
                ) : (
                  <div className="bot-actions">
                    <button type="button" className={`btn ${b.paused ? "btn-warn" : ""}`} aria-pressed={b.paused} aria-label={`${b.paused ? t.bots.resume : t.bots.pause} ${b.name}`} onClick={() => void run(api.updateBot(b.id, { paused: !b.paused }))}>
                      <Icon name={b.paused ? "play" : "pause"} size={16} /> {b.paused ? t.bots.resume : t.bots.pause}
                    </button>
                    <button type="button" className="btn" aria-label={`${t.bots.edit} ${b.name}`} onClick={() => setEditing(b.id)}>
                      {t.bots.edit}
                    </button>
                    <button type="button" className="btn" aria-label={`${t.bots.newInvite} ${b.name}`} onClick={() => (b.has_token ? setConfirm({ kind: "invite", bot: b }) : void run(api.newInvite(b.id).then((r) => setInvite({ name: r.bot.name, text: r.invite }))))}>
                      <Icon name="key" size={16} /> {t.bots.newInvite}
                    </button>
                    {b.has_token ? (
                      <button type="button" className="btn" aria-label={`${t.bots.revoke} ${b.name}`} onClick={() => setConfirm({ kind: "revoke", bot: b })}>
                        {t.bots.revoke}
                      </button>
                    ) : null}
                    <button type="button" className="btn" aria-label={`${t.bots.avatar} ${b.name}`} onClick={() => pickAvatar(b)}>
                      <Icon name="image" size={16} /> {t.bots.avatar}
                    </button>
                    {b.avatar_url ? (
                      <button type="button" className="btn btn-quiet" aria-label={`${t.bots.avatarRemove} ${b.name}`} onClick={() => void run(api.clearAvatar(b.id))}>
                        {t.bots.avatarRemove}
                      </button>
                    ) : null}
                    <button type="button" className="btn btn-danger" aria-label={`${t.bots.delete} ${b.name}`} onClick={() => setConfirm({ kind: "delete", bot: b })}>
                      <Icon name="trash" size={16} /> {t.bots.delete}
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}

        <input ref={fileInput} type="file" accept={AVATAR_TYPES.join(",")} className="sr-only" tabIndex={-1} aria-hidden="true" onChange={onFile} />
      </div>

      {invite ? <InviteDialog name={invite.name} invite={invite.text} onClose={() => setInvite(null)} /> : null}
      {confirm ? (
        <ConfirmDialog
          title={confirmText[confirm.kind].title}
          message={confirmText[confirm.kind].message(confirm.bot)}
          confirmLabel={confirmText[confirm.kind].label}
          danger={confirm.kind !== "invite"}
          onConfirm={onConfirm}
          onCancel={() => setConfirm(null)}
        />
      ) : null}
    </main>
  );
}
