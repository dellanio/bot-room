import { ago } from "../format";
import { shownProvider } from "../providers";
import { t } from "../strings";
import type { Member, Provider } from "../types";
import { Avatar, Icon, StatusDot } from "./ui";

/** Quem está ativo aparece primeiro; numa sala cheia é o que interessa ver. */
const ORDER: Record<string, number> = { online: 0, error: 1, paused: 2, away: 3, never_connected: 4, human: 5 };

interface Props {
  members: Member[];
  /** Fabricante destacado pelo trilho: os bots dos outros ficam esmaecidos. */
  highlight?: Provider | null;
  onTogglePause: (m: Member) => void;
  onInvite: () => void;
}

/** Os bots da sala, com estado e o botão de pausar de cada um. */
export function MemberList({ members, highlight = null, onTogglePause, onInvite }: Props) {
  const bots = members.filter((m) => m.kind === "bot").sort((a, b) => ORDER[a.status] - ORDER[b.status] || a.name.localeCompare(b.name, t.locale, { numeric: true }));
  return (
    <section className="members">
      <div className="panel-head">
        <h2>{t.inspector.bots}</h2>
        <span className="glass-pill count-pill">{t.bots.count(bots.length)}</span>
      </div>
      {bots.length === 0 ? (
        <div className="members-empty">
          <p>{t.room.noBots}</p>
          <button type="button" className="btn" onClick={onInvite}>
            <Icon name="plus" size={16} /> {t.room.addBot}
          </button>
        </div>
      ) : (
        <ul aria-label={t.inspector.bots}>
          {bots.map((m) => (
            <li key={m.id} className={`member${highlight !== null && shownProvider(m) !== highlight ? " is-dim" : ""}`}>
              <Avatar name={m.name} handle={m.handle} url={m.avatar_url} provider={m.provider} guess={m.kind === "bot"} size={34} />
              <div className="member-main">
                <span className="member-name" title={m.name}>
                  {m.name}
                </span>
                <span className="member-sub">
                  <span className="member-handle">@{m.handle}</span>
                  <StatusDot status={m.status} />
                  {m.status !== "online" && m.last_seen_at ? <span>· {ago(m.last_seen_at)}</span> : null}
                </span>
                {m.status === "error" && m.last_error ? <span className="member-error">{m.last_error}</span> : null}
              </div>
              <button
                type="button"
                className="btn btn-icon"
                onClick={() => onTogglePause(m)}
                aria-label={`${m.paused ? t.room.resumeBot : t.room.pauseBot} ${m.name}`}
                title={m.paused ? t.room.resumeBot : t.room.pauseBot}
              >
                <Icon name={m.paused ? "play" : "pause"} size={16} />
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
