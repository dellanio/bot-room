import { useEffect, useRef, type ReactNode } from "react";
import { t } from "../strings";
import { Icon } from "./ui";

interface Props {
  side: "left" | "right";
  /** Verdadeiro em telas menores: a coluna vira uma gaveta por cima da conversa. */
  modal: boolean;
  open: boolean;
  onClose: () => void;
  label: string;
  children: ReactNode;
}

/**
 * Coluna lateral. Em tela larga é um painel fixo; em tela menor é um diálogo
 * modal nativo, que já prende o foco e fecha com Esc; ao fechar, o foco volta
 * para o botão que a abriu.
 */
export function Drawer({ side, modal, open, onClose, label, children }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const shown = modal && open;

  useEffect(() => {
    const d = ref.current;
    if (!shown || !d) return;
    // quem tinha o foco ao abrir: o diálogo sai da tela antes de poder devolvê-lo sozinho
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    if (typeof d.showModal === "function") {
      if (!d.open) d.showModal();
    } else {
      d.setAttribute("open", "");
    }
    return () => {
      if (typeof d.close === "function" && d.open) d.close();
      if (opener?.isConnected && (document.activeElement === document.body || !document.activeElement?.isConnected)) opener.focus();
    };
  }, [shown]);

  if (!modal) {
    return (
      <aside className={`col col-${side} glass-panel`} aria-label={label}>
        {children}
      </aside>
    );
  }
  if (!open) return null;
  return (
    <dialog
      ref={ref}
      className={`drawer drawer-${side}`}
      aria-label={label}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        // toque no fundo escuro (fora do conteúdo) fecha
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="drawer-body">
        <button type="button" className="btn btn-icon drawer-close" onClick={onClose} aria-label={t.common.close}>
          <Icon name="x" />
        </button>
        {children}
      </div>
    </dialog>
  );
}
