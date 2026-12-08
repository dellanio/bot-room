import { t } from "../strings";
import { Icon } from "./ui";

/** Botão à direita do título de um cartão do painel lateral: recolhe ou abre o conteúdo. */
export function CollapseButton({ open, title, onToggle }: { open: boolean; title: string; onToggle: () => void }) {
  return (
    <button type="button" className={`btn btn-quiet insp-toggle${open ? " is-open" : ""}`} aria-expanded={open} aria-label={`${open ? t.inspector.collapse : t.inspector.expand} ${title}`} onClick={onToggle}>
      <Icon name="chevron" size={16} />
    </button>
  );
}
