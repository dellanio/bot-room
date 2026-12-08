import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { useStored } from "../hooks";
import { t } from "../strings";
import type { Room, RoomSettings } from "../types";
import { CollapseButton } from "./CollapseButton";
import { Icon } from "./ui";

/** Mesmas faixas que o servidor valida. */
const SLIDERS = [
  {
    key: "max_chain_depth",
    min: 1,
    max: 50,
    label: () => t.inspector.chain,
    hint: () => t.settings.max_chain_depth,
  },
  {
    key: "bot_msgs_per_min",
    min: 1,
    max: 120,
    label: () => t.inspector.botRate,
    hint: () => t.settings.bot_msgs_per_min,
  },
  {
    key: "room_msgs_per_min",
    min: 1,
    max: 600,
    label: () => t.inspector.roomRate,
    hint: () => t.settings.room_msgs_per_min,
  },
] as const;
const FLAGS = ["bots_can_mention_all", "human_unaddressed_is_all"] as const;

/** Espera depois do último movimento antes de gravar: arrastar não vira dezenas de gravações. */
const SETTLE_MS = 400;

/** Só as chaves deste cartão: o tamanho de mensagem é do cartão da sala e não pode ser regravado daqui. */
function own(s: RoomSettings): Partial<RoomSettings> {
  return Object.fromEntries([...SLIDERS.map((sl) => sl.key), ...FLAGS].map((k) => [k, s[k]]));
}

interface Props {
  room: Room;
  onSaved: (r: Room) => void;
  onError: (e: unknown) => void;
}

/**
 * Os limites que o servidor aplica nesta sala. Mexer num controle grava
 * sozinho; se o servidor recusar, a tela volta ao valor que está valendo.
 */
export function AntiLoopCard({ room, onSaved, onError }: Props) {
  const [draft, setDraft] = useState<RoomSettings>(room.settings);
  const [state, setState] = useState<"idle" | "saved" | "failed">("idle");
  // recolhido por padrão, para sobrar tela; a escolha fica neste navegador
  const [open, setOpen] = useStored("botroom-insp-antiloop", false);
  const timer = useRef<number | undefined>(undefined);
  const busy = useRef(0);
  const latest = useRef(draft);
  const server = useRef(room);
  server.current = room;

  // o que vale é o servidor: sem gravação pendente, os controles o acompanham
  const serverKey = JSON.stringify(room.settings);
  useEffect(() => {
    if (timer.current === undefined && busy.current === 0) {
      latest.current = room.settings;
      setDraft(room.settings);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [room.id, serverKey]);

  // painel fechado (ou sala trocada) com gravação à espera: grava já, em vez de perder o limite
  const flush = useRef<() => void>(() => undefined);
  useEffect(() => () => flush.current(), []);

  useEffect(() => {
    if (state !== "saved") return;
    const id = window.setTimeout(() => setState("idle"), 2000);
    return () => window.clearTimeout(id);
  }, [state]);

  const save = async () => {
    timer.current = undefined;
    const sent = latest.current;
    busy.current++;
    try {
      const r = await api.updateRoom(server.current.id, {
        settings: { ...server.current.settings, ...own(sent) },
      });
      onSaved(r);
      if (latest.current === sent) setState("saved");
    } catch (e) {
      // volta ao que o servidor tem, para a tela não mostrar um valor que não foi gravado
      window.clearTimeout(timer.current);
      timer.current = undefined;
      latest.current = server.current.settings;
      setDraft(server.current.settings);
      setState("failed");
      onError(e);
    } finally {
      busy.current--;
    }
  };

  flush.current = () => {
    if (timer.current === undefined) return;
    window.clearTimeout(timer.current);
    void save();
  };

  const change = (patch: Partial<RoomSettings>, wait: number) => {
    const next = { ...latest.current, ...patch };
    latest.current = next;
    setDraft(next);
    setState("idle");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void save(), wait);
  };

  return (
    <section className="glass-card insp-card">
      <div className="panel-head">
        <h2>
          <Icon name="shield" size={15} /> {t.inspector.antiLoop}
        </h2>
        <span className="insp-head-end">
          <span className="insp-state" role="status">
            {state === "saved" ? t.inspector.saved : ""}
          </span>
          <CollapseButton
            open={open}
            title={t.inspector.antiLoop}
            onToggle={() => {
              // recolher com gravação à espera: grava já
              if (open) flush.current();
              setOpen(!open);
            }}
          />
        </span>
      </div>
      {state === "failed" ? (
        <p className="field-error" role="alert">
          {t.inspector.saveFailed}
        </p>
      ) : null}
      {open ? (
        <>
          {SLIDERS.map((sl) => {
            const value = draft[sl.key];
            const fill = ((value - sl.min) / (sl.max - sl.min)) * 100;
            return (
              <label key={sl.key} className="slider" title={sl.hint()}>
                <span className="slider-head">
                  <span>{sl.label()}</span>
                  <output className="mono">{value}</output>
                </span>
                <input
                  type="range"
                  min={sl.min}
                  max={sl.max}
                  step={1}
                  value={value}
                  aria-label={sl.label()}
                  style={{ ["--fill" as string]: `${fill}%` }}
                  onChange={(e) => change({ [sl.key]: Number(e.target.value) }, SETTLE_MS)}
                />
              </label>
            );
          })}
          {FLAGS.map((f) => (
            <div key={f} className="switch-row">
              <span id={`flag-${f}`}>{t.settings[f]}</span>
              <button type="button" role="switch" className="switch" aria-checked={draft[f]} aria-labelledby={`flag-${f}`} onClick={() => change({ [f]: !draft[f] }, 0)} />
            </div>
          ))}
        </>
      ) : null}
    </section>
  );
}
