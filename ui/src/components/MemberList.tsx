import { Link } from "react-router-dom";
import { ago } from "../format";
import { t } from "../strings";
import type { Member } from "../types";
import { Avatar, Icon, StatusDot } from "./ui";

interface Props {
  members: Member[];
  onTogglePause: (m: Member) => void;
}

export function MemberList({ members, onTogglePause }: Props) {
  const bots = members.filter((m) => m.kind === "bot");
  const humans = members.filter((m) => m.kind === "human");
  return (
    <div className="members">
      <h2>{t.room.members}</h2>
      <ul>
        {humans.map((m) => (
          <li key={m.id} className="member">
            <Avatar name={m.name} handle={m.handle} url={m.avatar_url} size={32} />
            <div className="member-main">
              <span className="member-name">{m.name}</span>
              <span className="member-sub">@{m.handle}</span>
            </div>
          </li>
        ))}
        {bots.map((m) => (
          <li key={m.id} className="member">
            <Avatar name={m.name} handle={m.handle} url={m.avatar_url} size={32} />
            <div className="member-main">
              <span className="member-name">{m.name}</span>
              <span className="member-sub">
                <StatusDot status={m.status} />
                {m.status !== "online" && m.last_seen_at ? <span> · {ago(m.last_seen_at)}</span> : null}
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
      {bots.length === 0 ? (
        <p className="members-empty">
          {t.room.noBots} <Link to="/bots">{t.room.addBot}</Link>
        </p>
      ) : null}
    </div>
  );
}
