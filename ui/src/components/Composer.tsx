import { useEffect, useRef, useState } from "react";
import { applyMention, mentionQuery } from "../mentions";
import { t } from "../strings";
import type { Member, Provider } from "../types";
import { Avatar, Icon } from "./ui";

interface Props {
  members: Member[];
  maxChars: number;
  onSend: (text: string) => Promise<void>;
  /** Sala aberta: cada sala guarda o próprio rascunho. */
  roomId?: number | null;
  /** Menção pedida de fora (a árvore de bots); `n` muda a cada pedido. */
  mention?: { handle: string; n: number } | null;
}

interface Suggestion {
  handle: string;
  name: string;
  avatar_url: string | null;
  provider?: Provider;
}

export function Composer({ members, maxChars, onSend, roomId = null, mention = null }: Props) {
  const room = roomId ?? 0;
  const [drafts, setDrafts] = useState<Record<number, string>>({});
  const text = drafts[room] ?? "";
  const setText = (next: string) => setDrafts((d) => ({ ...d, [room]: next }));
  const [caret, setCaret] = useState(0);
  const [picked, setPicked] = useState(0);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const area = useRef<HTMLTextAreaElement>(null);

  const query = mentionQuery(text, caret);
  const options: Suggestion[] = query
    ? [
        ...members.filter((m) => m.kind === "bot").map((m) => ({ handle: m.handle, name: m.name, avatar_url: m.avatar_url, provider: m.provider })),
        { handle: t.mentionAll, name: t.room.allBotsInRoom, avatar_url: null },
      ]
        .filter((o) => o.handle.startsWith(query.query.toLowerCase()) || o.name.toLowerCase().includes(query.query.toLowerCase()))
        .slice(0, 6)
    : [];
  const active = Math.min(picked, Math.max(0, options.length - 1));
  const count = [...text].length;
  const over = count > maxChars;

  const choose = (handle: string) => {
    const next = applyMention(text, caret, handle);
    setText(next.text);
    setCaret(next.caret);
    setPicked(0);
    requestAnimationFrame(() => {
      area.current?.focus();
      area.current?.setSelectionRange(next.caret, next.caret);
    });
  };

  /** Atalho de menção: põe "@apelido " onde o cursor está e devolve o foco à caixa. */
  const insertMention = (handle: string) => {
    const at = Math.min(area.current?.selectionStart ?? caret, text.length);
    const before = text.slice(0, at);
    const lead = before === "" || /\s$/.test(before) ? "" : " ";
    const piece = `${lead}@${handle} `;
    const next = before + piece + text.slice(at);
    const pos = at + piece.length;
    setText(next);
    setCaret(pos);
    setPicked(0);
    area.current?.focus();
    requestAnimationFrame(() => area.current?.setSelectionRange(pos, pos));
  };

  // menção vinda de fora: entra no rascunho da sala que estiver aberta
  const asked = useRef(mention?.n);
  useEffect(() => {
    if (!mention || asked.current === mention.n) return;
    asked.current = mention.n;
    insertMention(mention.handle);
  });

  // ao trocar de sala o cursor vai para o fim do rascunho dela
  useEffect(() => {
    setCaret((drafts[room] ?? "").length);
    setPicked(0);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [room]);

  const botMembers = members.filter((m) => m.kind === "bot");

  const send = async () => {
    const body = text.trim();
    if (!body || over || sending) return;
    setSending(true);
    setError(null);
    try {
      await onSend(body);
      setText("");
      setCaret(0);
    } catch (e) {
      setError(e instanceof Error && e.message ? e.message : t.errors.generic);
    } finally {
      setSending(false);
      area.current?.focus();
    }
  };

  return (
    <form
      className="composer"
      onSubmit={(e) => {
        e.preventDefault();
        void send();
      }}
    >
      {options.length > 0 ? (
        <ul className="suggest" role="listbox" aria-label={t.room.mentionChips}>
          {options.map((o, i) => (
            <li key={o.handle} role="option" aria-selected={i === active}>
              <button
                type="button"
                className={i === active ? "is-active" : undefined}
                onMouseDown={(e) => {
                  e.preventDefault();
                  choose(o.handle);
                }}
              >
                <Avatar name={o.name} handle={o.handle} url={o.avatar_url} provider={o.provider} guess={o.provider !== undefined} size={24} />
                <span className="suggest-handle">@{o.handle}</span>
                <span className="suggest-name">{o.name}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      <div className="chips" role="group" aria-label={t.room.mentionChips}>
        {[t.mentionAll, ...botMembers.map((m) => m.handle)].map((h) => (
          <button key={h} type="button" className="chip" onMouseDown={(e) => e.preventDefault()} onClick={() => insertMention(h)}>
            @{h}
          </button>
        ))}
      </div>
      <div className="composer-row">
        <textarea
          ref={area}
          value={text}
          rows={Math.min(6, Math.max(1, text.split("\n").length))}
          placeholder={t.room.placeholder}
          aria-label={t.room.placeholder}
          enterKeyHint="send"
          onChange={(e) => {
            setText(e.target.value);
            setCaret(e.target.selectionStart);
            setPicked(0);
          }}
          onSelect={(e) => setCaret(e.currentTarget.selectionStart)}
          onKeyDown={(e) => {
            if (options.length > 0) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const step = e.key === "ArrowDown" ? 1 : -1;
                setPicked((active + step + options.length) % options.length);
                return;
              }
              if (e.key === "Enter" || e.key === "Tab") {
                e.preventDefault();
                choose(options[active].handle);
                return;
              }
              if (e.key === "Escape") {
                setCaret(0);
                return;
              }
            }
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void send();
            }
          }}
        />
        <button type="submit" className="btn btn-primary" disabled={!text.trim() || over || sending}>
          <Icon name="send" size={16} />
          <span>{t.room.send}</span>
        </button>
      </div>
      <div className="composer-foot" aria-live="polite">
        {error ? <span className="field-error">{error}</span> : <span />}
        {count >= maxChars - 1000 ? (
          <span className={over ? "field-error" : "muted"}>
            {over ? `${t.room.tooLong} ` : ""}
            {count.toLocaleString(t.locale)} / {maxChars.toLocaleString(t.locale)}
          </span>
        ) : null}
      </div>
    </form>
  );
}
