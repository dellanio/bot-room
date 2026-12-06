import { useId, useRef, useState } from "react";
import { t } from "../strings";
import { Icon } from "./ui";

interface Props {
  /** Convite com o token dentro. */
  invite: string;
  /** O mesmo convite sem o token. */
  inviteNoToken: string;
  token: string;
}

type Mode = "simple" | "split";

function CopyButton({ text, target, label, primary }: { text: string; target: React.RefObject<HTMLInputElement | HTMLTextAreaElement | null>; label: string; primary?: boolean }) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // sem permissão de área de transferência (http fora de localhost): seleciona para Ctrl+C
      target.current?.focus();
      target.current?.select();
      document.execCommand?.("copy");
    }
    setCopied(true);
    window.setTimeout(() => setCopied(false), 2500);
  };

  return (
    <button type="button" className={`btn ${primary ? "btn-primary" : ""}`} onClick={() => void copy()} aria-label={label}>
      <Icon name={copied ? "check" : "copy"} size={16} />
      <span aria-live="polite">{copied ? t.common.copied : label}</span>
    </button>
  );
}

/**
 * Mostra o convite de um bot de duas formas: um texto só com o token dentro
 * (mais simples), ou o token num campo próprio, para o cofre do bot, e o texto
 * sem ele (o token não passa pela conversa).
 */
export function InvitePanel({ invite, inviteNoToken, token }: Props) {
  const [mode, setMode] = useState<Mode>("simple");
  const group = useId();
  const tokenId = useId();
  const textId = useId();
  const tokenRef = useRef<HTMLInputElement>(null);
  const textRef = useRef<HTMLTextAreaElement>(null);
  const text = mode === "simple" ? invite : inviteNoToken;

  return (
    <div className="invite">
      <p className="callout callout-warn">
        <Icon name="key" size={16} />
        <span>{t.invite.warning}</span>
      </p>

      <fieldset className="field invite-modes">
        <legend>{t.invite.modeLabel}</legend>
        {(
          [
            ["simple", t.invite.modeSimple, t.invite.modeSimpleHint],
            ["split", t.invite.modeSplit, t.invite.modeSplitHint],
          ] as const
        ).map(([value, label, hint]) => (
          <label key={value} className={`invite-mode${mode === value ? " is-current" : ""}`}>
            <input type="radio" name={group} value={value} checked={mode === value} onChange={() => setMode(value)} />
            <span>
              <strong>{label}</strong>
              <small>{hint}</small>
            </span>
          </label>
        ))}
      </fieldset>

      {mode === "split" ? (
        <div className="field invite-block">
          <p className="muted">{t.invite.splitStep1}</p>
          <label htmlFor={tokenId}>{t.invite.tokenLabel}</label>
          <div className="invite-token">
            <input id={tokenId} ref={tokenRef} className="invite-text" readOnly value={token} spellCheck={false} onFocus={(e) => e.target.select()} />
            <CopyButton text={token} target={tokenRef} label={t.invite.copyToken} primary />
          </div>
        </div>
      ) : null}

      <div className="field invite-block">
        <p className="muted">{mode === "split" ? t.invite.splitStep2 : t.invite.how}</p>
        <label htmlFor={textId} className={mode === "simple" ? "sr-only" : undefined}>
          {t.invite.textLabel}
        </label>
        <textarea id={textId} ref={textRef} className="invite-text" readOnly value={text} rows={mode === "split" ? 7 : 10} spellCheck={false} />
        <div>
          <CopyButton text={text} target={textRef} label={t.invite.copy} primary={mode === "simple"} />
        </div>
      </div>
    </div>
  );
}
