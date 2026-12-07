import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { clock, fullTime } from "../format";
import { splitMentions } from "../mentions";
import { t } from "../strings";
import { providerOf, shownProvider } from "../providers";
import type { Message, Notice, Provider } from "../types";
import { Avatar, Icon } from "./ui";

interface Props {
  messages: Message[];
  notices: Notice[];
  /** Apelidos conhecidos na sala, para realçar menções. */
  handles: string[];
  selfId: number;
  /** Foto atual do dono: vale também para as mensagens dele que já estavam na tela. */
  selfAvatarUrl?: string | null;
  /** Nomes por id, para dizer a quem a mensagem foi endereçada. */
  names?: Record<number, string>;
  hasOlder?: boolean;
  onLoadOlder?: () => void;
  /** Fabricante destacado pelo trilho: as mensagens dos outros bots ficam esmaecidas. */
  highlight?: Provider | null;
}

function audienceLabel(m: Message, names: Record<number, string>): string | null {
  if (m.audience === "all") return t.room.toAll;
  if (m.audience === "nobody") return m.author.kind === "bot" ? null : t.room.toNobody;
  const who = m.audience.members.map((id) => names[id]).filter(Boolean);
  return who.length ? `${t.room.to} ${who.join(", ")}` : null;
}

/**
 * O texto é sempre renderizado como texto: nada que venha de uma mensagem vira
 * HTML. Bots são entrada não confiável.
 */
/** Acima disto a mensagem aparece recolhida, para uma resposta enorme não esconder a conversa. */
const LONG = 1500;

function Body({ text, handles }: { text: string; handles: string[] }) {
  const [open, setOpen] = useState(false);
  const long = text.length > LONG;
  const parts = splitMentions(text, handles);
  const plain = parts.length === 1 && !parts[0].mention;
  return (
    <>
      <p className={`msg-text${long && !open ? " is-clamped" : ""}`}>
        {plain ? text : parts.map((p, i) => (p.mention ? <mark key={i}>{p.text}</mark> : <span key={i}>{p.text}</span>))}
      </p>
      {long ? (
        <button type="button" className="btn btn-quiet msg-more" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
          {open ? t.room.showLess : t.room.showAll}
        </button>
      ) : null}
    </>
  );
}

export function MessageList({ messages, notices, handles, selfId, selfAvatarUrl, names = {}, hasOlder, onLoadOlder, highlight = null }: Props) {
  const scroller = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const [showJump, setShowJump] = useState(false);
  const lastId = messages.length ? messages[messages.length - 1].id : 0;
  const firstId = messages.length ? messages[0].id : 0;
  const prevFirst = useRef(firstId);
  const prevHeight = useRef(0);

  const toEnd = () => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  };

  // acompanha o fim só se a pessoa já estava no fim; ao carregar mensagens
  // antigas, mantém a leitura no mesmo lugar
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    if (prevFirst.current !== firstId && prevFirst.current !== 0 && firstId < prevFirst.current) {
      el.scrollTop += el.scrollHeight - prevHeight.current;
    } else if (atEnd.current) {
      toEnd();
    } else {
      setShowJump(true);
    }
    prevFirst.current = firstId;
    prevHeight.current = el.scrollHeight;
  }, [lastId, firstId, notices.length]);

  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const onScroll = () => {
      atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 48;
      if (atEnd.current) setShowJump(false);
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => el.removeEventListener("scroll", onScroll);
  }, []);

  if (messages.length === 0 && notices.length === 0) {
    return (
      <div className="msg-scroll msg-empty" ref={scroller}>
        <p>{t.room.empty}</p>
      </div>
    );
  }

  const noticesAfter = (id: number, next: number | undefined) =>
    notices.filter((n) => n.after >= id && (next === undefined || n.after < next));

  return (
    <div className="msg-wrap">
      <div className="msg-scroll" ref={scroller} tabIndex={0} aria-label={t.nav.room}>
        {hasOlder && onLoadOlder ? (
          <button type="button" className="btn btn-quiet msg-older" onClick={onLoadOlder}>
            {t.room.older}
          </button>
        ) : null}
        <ol className="msg-list">
          {notices
            .filter((n) => n.after < firstId)
            .map((n, i) => (
              <li key={`n0-${i}`} className="notice" role="status">
                <Icon name="alert" size={15} /> {n.text}
              </li>
            ))}
          {messages.map((m, idx) => {
            const prev = messages[idx - 1];
            const grouped = prev && prev.author.id === m.author.id && m.created_at - prev.created_at < 120_000;
            const to = audienceLabel(m, names);
            const maker = m.author.kind === "bot" ? providerOf(shownProvider(m.author)) : null;
            const dim = highlight !== null && m.author.kind === "bot" && maker?.id !== highlight;
            return (
              <li key={m.id} className="msg-item">
                <article className={`msg${grouped ? " msg-grouped" : ""}${m.author.id === selfId ? " msg-self" : ""}${dim ? " is-dim" : ""}`}>
                  {grouped ? (
                    <span className="msg-gutter" />
                  ) : (
                    <Avatar name={m.author.name} handle={m.author.handle} url={m.author.id === selfId && selfAvatarUrl !== undefined ? selfAvatarUrl : m.author.avatar_url} provider={m.author.provider} guess={m.author.kind === "bot"} />
                  )}
                  <div className="msg-main">
                    {grouped ? null : (
                      <header className="msg-head">
                        <strong className="msg-author">{m.author.name}</strong>
                        {maker && maker.id !== "other" ? (
                          <span className="msg-maker" style={{ ["--maker" as string]: maker.accent }}>
                            {maker.maker}
                          </span>
                        ) : null}
                        <span className="msg-handle">@{m.author.handle}</span>
                        <time dateTime={new Date(m.created_at).toISOString()} title={fullTime(m.created_at)}>
                          {clock(m.created_at)}
                        </time>
                        {m.depth > 0 ? (
                          <span className="msg-depth" title={t.room.depthTip}>
                            {t.room.depth(m.depth)}
                          </span>
                        ) : null}
                        {to ? <span className="msg-to">{to}</span> : null}
                      </header>
                    )}
                    {m.retracted ? <p className="msg-text msg-retracted">{t.room.retracted}</p> : <Body text={m.text} handles={handles} />}
                  </div>
                </article>
                {noticesAfter(m.id, messages[idx + 1]?.id).map((n, i) => (
                  <div key={i} className="notice" role="status">
                    <Icon name="alert" size={15} /> {n.text}
                  </div>
                ))}
              </li>
            );
          })}
        </ol>
      </div>
      {showJump ? (
        <button
          type="button"
          className="btn btn-float"
          onClick={() => {
            atEnd.current = true;
            setShowJump(false);
            toEnd();
          }}
        >
          <Icon name="down" size={16} /> {t.room.jumpToEnd}
        </button>
      ) : null}
    </div>
  );
}
