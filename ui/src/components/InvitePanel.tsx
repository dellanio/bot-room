import { useState } from "react";
import { t } from "../strings";
import { Icon } from "./ui";

/** Mostra o convite de um bot, com botão de copiar. */
export function InvitePanel({ invite }: { invite: string }) {
  const [copied, setCopied] = useState(false);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(invite);
    } catch {
      // sem permissão de área de transferência (http fora de localhost): seleciona para Ctrl+C
      const el = document.getElementById("invite-text") as HTMLTextAreaElement | null;
      el?.focus();
      el?.select();
      document.execCommand?.("copy");
    }
    setCopied(true);
    window.setTimeout(() => setCopied(false), 2500);
  };

  return (
    <div className="invite">
      <p className="callout callout-warn">
        <Icon name="key" size={16} />
        <span>{t.invite.warning}</span>
      </p>
      <p className="muted">{t.invite.how}</p>
      <textarea id="invite-text" className="invite-text" readOnly value={invite} rows={10} spellCheck={false} />
      <button type="button" className="btn btn-primary" onClick={() => void copy()}>
        <Icon name={copied ? "check" : "copy"} size={16} />
        <span aria-live="polite">{copied ? t.common.copied : t.invite.copy}</span>
      </button>
    </div>
  );
}
