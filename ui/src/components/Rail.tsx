import { Link } from "react-router-dom";
import { HubIcon, PROVIDERS, ProviderIcon, shownProvider } from "../providers";
import { t } from "../strings";
import type { Member, Provider } from "../types";
import { Icon } from "./ui";

interface Props {
  /** Todos os bots cadastrados: um fabricante só aparece se tiver ao menos um. */
  bots: Member[];
  selected: Provider | null;
  onSelect: (p: Provider | null) => void;
  onInvite: () => void;
  /** Em linha, dentro da gaveta de salas: só os fabricantes, sem os botões de baixo. */
  compact?: boolean;
}

/** Trilho de fabricantes: escolher um destaca os bots e as mensagens dele na sala. */
export function Rail({ bots, selected, onSelect, onInvite, compact = false }: Props) {
  const makers = PROVIDERS.filter((p) => bots.some((b) => shownProvider(b) === p.id));
  return (
    <nav className={`rail${compact ? " rail-compact" : ""}`} aria-label={t.shell.makers}>
      <div className="rail-group">
        <button type="button" className="rail-item" aria-pressed={selected === null} aria-label={t.shell.allBots} title={t.shell.allBots} onClick={() => onSelect(null)}>
          <HubIcon size={28} />
        </button>
        {makers.length > 0 ? <span className="rail-divider" aria-hidden="true" /> : null}
        {makers.map((p) => {
          const tip = t.shell.makerTip(p.name, bots.filter((b) => shownProvider(b) === p.id && b.status === "online").length);
          return (
            <button key={p.id} type="button" className="rail-item" aria-pressed={selected === p.id} aria-label={tip} title={tip} onClick={() => onSelect(selected === p.id ? null : p.id)}>
              <ProviderIcon provider={p.id} size={24} />
            </button>
          );
        })}
      </div>
      {compact ? null : (
        <div className="rail-group">
          <button type="button" className="rail-item rail-action" aria-label={t.room.addBot} title={t.room.addBot} onClick={onInvite}>
            <Icon name="plus" size={20} />
          </button>
          <Link className="rail-item rail-action" to="/bots" aria-label={t.shell.manage} title={t.shell.manage}>
            <Icon name="gear" size={20} />
          </Link>
        </div>
      )}
    </nav>
  );
}
