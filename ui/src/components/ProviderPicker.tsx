import { PROVIDERS, ProviderIcon } from "../providers";
import { t } from "../strings";
import type { Provider } from "../types";

/** Seletor visual de fabricante: uma grade de opções, cada uma com ícone e nome. */
export function ProviderPicker({ value, onChange, disabled }: { value: Provider; onChange: (p: Provider) => void; disabled?: boolean }) {
  return (
    <fieldset className="field maker-picker" disabled={disabled}>
      <legend>{t.bots.provider}</legend>
      <div className="maker-grid">
        {PROVIDERS.map((p) => (
          <label key={p.id} className={`maker-option${value === p.id ? " is-current" : ""}`} style={{ ["--maker" as string]: p.accent }}>
            <input type="radio" name="provider" className="sr-only" value={p.id} checked={value === p.id} onChange={() => onChange(p.id)} />
            <ProviderIcon provider={p.id} size={22} />
            <span>{p.name}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
