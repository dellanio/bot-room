import { useState } from "react";
import { api } from "../api";
import { LANGS, setLang, t, useLang } from "../strings";

/**
 * Escolha do idioma da instalação. O servidor guarda a escolha, porque ela
 * vale também para o convite dos bots e para o ícone ao lado do relógio; a
 * tela só troca depois que ele aceita.
 */
export function LanguageField() {
  const lang = useLang();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  const change = async (code: string) => {
    setBusy(true);
    setFailed(false);
    try {
      const saved = await api.setLang(code);
      setLang(saved.lang);
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="lang-field">
      <label className="field">
        <span>{t.lang.label}</span>
        <select value={lang} disabled={busy} aria-describedby="lang-hint" onChange={(e) => void change(e.target.value)}>
          {LANGS.map((l) => (
            <option key={l.code} value={l.code} lang={l.code}>
              {l.name}
            </option>
          ))}
        </select>
      </label>
      <small id="lang-hint" className="muted">
        {t.lang.hint}
      </small>
      {failed ? (
        <p className="callout callout-error" role="alert">
          {t.lang.saveFailed}
        </p>
      ) : null}
    </div>
  );
}
