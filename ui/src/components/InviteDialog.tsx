import { useEffect, useId, useRef, type ReactNode } from "react";
import { t } from "../strings";
import { InvitePanel } from "./InvitePanel";
import { Icon } from "./ui";

interface ModalProps {
  title: string;
  onClose: () => void;
  /** Falso para diálogos que não devem sumir com Esc (o convite aparece uma vez só). */
  dismissable?: boolean;
  /** Diálogo largo, de duas colunas (o convite). */
  wide?: boolean;
  children: ReactNode;
}

/** Diálogo modal nativo: foco preso, Esc e leitores de tela por conta do navegador. */
export function Modal({ title, onClose, dismissable = true, wide = false, children }: ModalProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (typeof d.showModal === "function") {
      if (!d.open) d.showModal();
    } else {
      d.setAttribute("open", "");
    }
    return () => {
      if (typeof d.close === "function" && d.open) d.close();
    };
  }, []);

  return (
    <dialog
      ref={ref}
      className={`modal${wide ? " modal-wide" : ""}`}
      aria-labelledby={titleId}
      onCancel={(e) => {
        e.preventDefault();
        if (dismissable) onClose();
      }}
    >
      <header className="modal-head">
        <h2 id={titleId}>{title}</h2>
        {dismissable ? (
          <button type="button" className="btn btn-icon" onClick={onClose} aria-label={t.common.close}>
            <Icon name="x" />
          </button>
        ) : null}
      </header>
      {children}
    </dialog>
  );
}

/** O convite de um bot. É a única vez que o token aparece. */
export function InviteDialog({ name, invite, inviteNoToken, token, onClose }: { name: string; invite: string; inviteNoToken: string; token: string; onClose: () => void }) {
  return (
    <Modal title={t.invite.title(name)} onClose={onClose} dismissable={false}>
      <div className="stack">
        <InvitePanel invite={invite} inviteNoToken={inviteNoToken} token={token} />
        <div className="actions">
          <button type="button" className="btn" onClick={onClose}>
            {t.invite.done}
          </button>
        </div>
      </div>
    </Modal>
  );
}

interface ConfirmProps {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

export function ConfirmDialog({ title, message, confirmLabel, danger, onConfirm, onCancel }: ConfirmProps) {
  return (
    <Modal title={title} onClose={onCancel}>
      <div className="stack">
        <p>{message}</p>
        <div className="actions">
          <button type="button" className="btn btn-quiet" onClick={onCancel}>
            {t.common.cancel}
          </button>
          <button type="button" className={`btn ${danger ? "btn-danger" : "btn-primary"}`} onClick={onConfirm}>
            {confirmLabel}
          </button>
        </div>
      </div>
    </Modal>
  );
}
