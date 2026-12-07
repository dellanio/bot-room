import { useId, useState } from "react";
import { PROVIDERS, ProviderIcon, providerOf, type ProviderInfo } from "../providers";
import { t } from "../strings";
import type { Provider } from "../types";
import { Icon } from "./ui";

type Group = ProviderInfo["group"];

/** Minúsculas e sem acento, para a busca não depender de como a pessoa digita. */
const fold = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();

/**
 * Seletor do tipo de bot: os principais numa aba, o resto do catálogo na outra,
 * e uma busca que procura nas duas pelo nome do bot ou do fabricante.
 */
export function ProviderPicker({ value, onChange, disabled }: { value: Provider; onChange: (p: Provider) => void; disabled?: boolean }) {
  const [group, setGroup] = useState<Group>(value === "other" ? "main" : providerOf(value).group);
  const [query, setQuery] = useState("");
  const panelId = useId();
  const q = fold(query.trim());
  const shown = q ? PROVIDERS.filter((p) => fold(p.name).includes(q) || fold(p.maker).includes(q)) : PROVIDERS.filter((p) => p.group === group);

  return (
    <fieldset className="field maker-picker" disabled={disabled}>
      <legend>{t.bots.provider}</legend>
      <div className="maker-bar">
        <div className="maker-tabs" role="tablist" aria-label={t.bots.provider}>
          {(["main", "other"] as const).map((g) => (
            <button
              key={g}
              type="button"
              role="tab"
              className="maker-tab"
              aria-selected={!q && group === g}
              aria-controls={panelId}
              onClick={() => {
                setGroup(g);
                setQuery("");
              }}
            >
              {g === "main" ? t.bots.pickerMain : t.bots.pickerOther}
            </button>
          ))}
        </div>
        <label className="maker-search">
          <Icon name="search" size={14} />
          <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t.bots.pickerSearch} aria-label={t.bots.pickerSearch} />
        </label>
      </div>
      <div id={panelId} role="tabpanel" className="maker-grid">
        {shown.map((p) => (
          <label key={p.id} className={`maker-option${value === p.id ? " is-current" : ""}`} style={{ ["--maker" as string]: p.accent }} title={p.maker === p.name ? p.name : `${p.name} · ${p.maker}`}>
            <input type="radio" name="provider" className="sr-only" value={p.id} checked={value === p.id} onChange={() => onChange(p.id)} />
            <ProviderIcon provider={p.id} size={24} />
            <span>{p.name}</span>
          </label>
        ))}
        {shown.length === 0 ? <p className="maker-empty">{t.bots.pickerEmpty}</p> : null}
      </div>
    </fieldset>
  );
}
