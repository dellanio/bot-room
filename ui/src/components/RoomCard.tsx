import { useEffect, useId, useState } from "react";
import { api } from "../api";
import { useStored } from "../hooks";
import { t } from "../strings";
import type { Room } from "../types";
import { CollapseButton } from "./CollapseButton";

const MIN_CHARS = 100;
const MAX_CHARS = 32000;

interface Props {
  room: Room;
  onSaved: (r: Room) => void;
  onError: (e: unknown) => void;
}

/** Nome da sala e tamanho máximo de mensagem. Grava ao sair do campo ou com Enter. */
export function RoomCard({ room, onSaved, onError }: Props) {
  const [name, setName] = useState(room.name);
  const [chars, setChars] = useState(String(room.settings.max_message_chars));
  const [bad, setBad] = useState<{ name?: boolean; chars?: boolean }>({});
  const hintId = useId();
  const [open, setOpen] = useStored("botroom-insp-room", false);

  useEffect(() => {
    setName(room.name);
    setChars(String(room.settings.max_message_chars));
    setBad({});
  }, [room.id, room.name, room.settings.max_message_chars]);

  const saveName = async () => {
    const next = name.trim();
    if (next === room.name) return setBad((b) => ({ ...b, name: false }));
    if (!next || [...next].length > 60) return setBad((b) => ({ ...b, name: true }));
    setBad((b) => ({ ...b, name: false }));
    try {
      onSaved(await api.updateRoom(room.id, { name: next }));
    } catch (e) {
      setName(room.name);
      onError(e);
    }
  };

  const saveChars = async () => {
    const n = Number(chars);
    if (chars.trim() === "" || !Number.isInteger(n) || n < MIN_CHARS || n > MAX_CHARS) return setBad((b) => ({ ...b, chars: true }));
    setBad((b) => ({ ...b, chars: false }));
    if (n === room.settings.max_message_chars) return;
    try {
      onSaved(
        await api.updateRoom(room.id, {
          settings: { ...room.settings, max_message_chars: n },
        }),
      );
    } catch (e) {
      setChars(String(room.settings.max_message_chars));
      onError(e);
    }
  };

  const onEnter = (save: () => void) => (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      save();
    }
  };

  return (
    <section className="glass-card insp-card">
      <div className="panel-head">
        <h2>{t.settings.room}</h2>
        <CollapseButton open={open} title={t.settings.room} onToggle={() => setOpen(!open)} />
      </div>
      {open ? (
        <>
          <label className="field">
            <span>{t.settings.roomName}</span>
            <input
              value={name}
              maxLength={60}
              aria-invalid={bad.name || undefined}
              onChange={(e) => setName(e.target.value)}
              onBlur={() => void saveName()}
              onKeyDown={onEnter(() => void saveName())}
            />
          </label>
          {bad.name ? (
            <small className="field-error" role="alert">
              {t.inspector.nameInvalid}
            </small>
          ) : null}
          <label className="field">
            <span>{t.settings.max_message_chars}</span>
            <input
              type="number"
              inputMode="numeric"
              min={MIN_CHARS}
              max={MAX_CHARS}
              step={1}
              value={chars}
              aria-invalid={bad.chars || undefined}
              aria-describedby={hintId}
              onChange={(e) => setChars(e.target.value)}
              onBlur={() => void saveChars()}
              onKeyDown={onEnter(() => void saveChars())}
            />
          </label>
          <small id={hintId} className={bad.chars ? "field-error" : undefined}>
            {t.settings.range(MIN_CHARS, MAX_CHARS)}
          </small>
        </>
      ) : null}
    </section>
  );
}
