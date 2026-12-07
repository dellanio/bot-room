import type { ReactNode } from "react";
import { hueOf, initials } from "../format";
import { t } from "../strings";
import { ProviderIcon, guessProvider, providerOf } from "../providers";
import type { MemberStatus, Provider } from "../types";

const PATHS: Record<string, ReactNode> = {
  send: <path d="M4 12l16-8-6 16-3-7-7-1z" />,
  download: (
    <>
      <path d="M12 4v11" />
      <path d="M7 11l5 5 5-5" />
      <path d="M5 20h14" />
    </>
  ),
  pause: (
    <>
      <path d="M8 5v14" />
      <path d="M16 5v14" />
    </>
  ),
  play: <path d="M7 5l12 7-12 7V5z" />,
  copy: (
    <>
      <rect x="8" y="8" width="12" height="12" rx="2" />
      <path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" />
    </>
  ),
  check: <path d="M5 12.5l4.5 4.5L19 7.5" />,
  plus: (
    <>
      <path d="M12 5v14" />
      <path d="M5 12h14" />
    </>
  ),
  users: (
    <>
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0" />
      <path d="M16 4.6a3.5 3.5 0 0 1 0 6.8" />
      <path d="M18 14.5a6.5 6.5 0 0 1 3.5 5.5" />
    </>
  ),
  x: (
    <>
      <path d="M6 6l12 12" />
      <path d="M18 6L6 18" />
    </>
  ),
  trash: (
    <>
      <path d="M4 7h16" />
      <path d="M9 7V4h6v3" />
      <path d="M6.5 7l1 13h9l1-13" />
    </>
  ),
  image: (
    <>
      <rect x="3" y="5" width="18" height="14" rx="2" />
      <circle cx="9" cy="10" r="1.5" />
      <path d="M21 16l-5-5-8 8" />
    </>
  ),
  key: (
    <>
      <circle cx="8" cy="15" r="4" />
      <path d="M11 12l9-9" />
      <path d="M16 7l3 3" />
    </>
  ),
  down: <path d="M6 9l6 6 6-6" />,
  alert: (
    <>
      <path d="M12 4l9 16H3l9-16z" />
      <path d="M12 10v4" />
      <path d="M12 17.2v.3" />
    </>
  ),
  gear: (
    <>
      <path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
  menu: (
    <>
      <path d="M4 7h16" />
      <path d="M4 12h16" />
      <path d="M4 17h16" />
    </>
  ),
  panel: (
    <>
      <rect x="3" y="4.5" width="18" height="15" rx="3" />
      <path d="M15 4.5v15" />
    </>
  ),
  sparkles: (
    <>
      <path d="M10 4l1.6 4.4L16 10l-4.4 1.6L10 16l-1.6-4.4L4 10l4.4-1.6L10 4z" />
      <path d="M18 14l.8 2.2L21 17l-2.2.8L18 20l-.8-2.2L15 17l2.2-.8L18 14z" />
    </>
  ),
  back: (
    <>
      <path d="M11 6l-6 6 6 6" />
      <path d="M5 12h14" />
    </>
  ),
  hash: (
    <>
      <path d="M9 4L7 20" />
      <path d="M17 4l-2 16" />
      <path d="M4 9h16" />
      <path d="M3.5 15h16" />
    </>
  ),
  shield: (
    <>
      <path d="M12 3l7.5 3v5.5c0 4.4-3 7.9-7.5 9.5-4.5-1.6-7.5-5.1-7.5-9.5V6L12 3z" />
      <path d="M9 12l2.2 2.2L15.2 10" />
    </>
  ),
  chevron: <path d="M9 6l6 6-6 6" />,
  unfold: (
    <>
      <path d="M7 15l5 5 5-5" />
      <path d="M7 9l5-5 5 5" />
    </>
  ),
  search: (
    <>
      <circle cx="11" cy="11" r="6.5" />
      <path d="M16 16l4.5 4.5" />
    </>
  ),
  logout: (
    <>
      <path d="M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4" />
      <path d="M10 8l-4 4 4 4" />
      <path d="M6 12h10" />
    </>
  ),
};

export function Icon({ name, size = 18 }: { name: keyof typeof PATHS | string; size?: number }) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {PATHS[name]}
    </svg>
  );
}

/** Ícone do membro: a imagem enviada; sem ela, o logotipo ou o desenho do tipo de bot; sem tipo, as iniciais. */
export function Avatar({
  name,
  handle,
  url,
  size = 36,
  provider: recorded,
  guess = false,
}: {
  name: string;
  handle: string;
  url: string | null;
  size?: number;
  provider?: Provider;
  /** Bot sem tipo gravado: tenta descobrir pelo nome. Nunca para gente. */
  guess?: boolean;
}) {
  const provider = guess && (!recorded || recorded === "other") ? (guessProvider(name, handle) ?? recorded) : recorded;
  const style = { width: size, height: size, fontSize: Math.round(size * 0.38) };
  if (url) {
    return <img data-avatar className="avatar" src={url} alt="" style={style} width={size} height={size} />;
  }
  if (provider && providerOf(provider).logo) {
    return <img data-maker-logo className="avatar avatar-logo" data-provider={provider} src={`/bots/${provider}.webp`} alt="" style={style} width={size} height={size} />;
  }
  if (provider && provider !== "other") {
    return (
      <span className="avatar avatar-maker" data-provider={provider} style={{ ...style, ["--maker" as string]: providerOf(provider).accent }} aria-hidden="true">
        <ProviderIcon provider={provider} size={Math.round(size * 0.62)} />
      </span>
    );
  }
  return (
    <span className="avatar avatar-initials" style={{ ...style, ["--hue" as string]: hueOf(handle) }} aria-hidden="true">
      {initials(name)}
    </span>
  );
}

export function StatusDot({ status, label = true }: { status: MemberStatus; label?: boolean }) {
  return (
    <span className={`status status-${status}`}>
      <span className="status-dot" aria-hidden="true" />
      {label ? t.status[status] : <span className="sr-only">{t.status[status]}</span>}
    </span>
  );
}

export function Spinner() {
  return <span className="spinner" role="status" aria-label={t.common.loading} />;
}

/** Linha de verificação do assistente: verde, vermelha ou em andamento. */
export function Check({ state, title, children }: { state: "ok" | "fail" | "pending" | "off"; title: string; children?: ReactNode }) {
  return (
    <li className={`check check-${state}`}>
      <span className="check-mark" aria-hidden="true">
        {state === "ok" ? <Icon name="check" size={14} /> : state === "fail" ? <Icon name="x" size={14} /> : state === "off" ? "–" : <span className="spinner spinner-sm" />}
      </span>
      <div>
        <strong>{title}</strong>
        {children ? <div className="check-detail">{children}</div> : null}
      </div>
    </li>
  );
}
