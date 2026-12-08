import { useRef, useState } from "react";
import { api } from "../api";
import { Avatar, Icon } from "../components/ui";
import { useApp } from "../context";
import { t } from "../strings";
import { THEMES, setTheme, useTheme } from "../theme";

const PHOTO_TYPES = ["image/png", "image/jpeg", "image/webp"];
const PHOTO_MAX = 2 * 1024 * 1024;

/** Como o painel aparece neste navegador (tema) e como o dono aparece na sala (foto). */
export function Appearance() {
  const { me, onMeChanged } = useApp();
  const theme = useTheme();
  const fileInput = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async (change: Promise<typeof me>) => {
    setBusy(true);
    setError(null);
    try {
      onMeChanged?.(await change);
    } catch {
      setError(t.appearance.photoFailed);
    } finally {
      setBusy(false);
    }
  };

  const onFile = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    if (!PHOTO_TYPES.includes(file.type) || file.size > PHOTO_MAX) {
      setError(t.bots.avatarBad);
      return;
    }
    void save(api.setAvatar(me.id, file));
  };

  return (
    <div className="page-inner">
      <header className="page-head">
        <div>
          <h1>{t.manage.appearance}</h1>
          <p className="muted">{t.appearance.intro}</p>
        </div>
      </header>

      <section className="section">
        <div>
          <h2 id="theme-title">{t.appearance.theme}</h2>
          <p className="muted">{t.appearance.themeHint}</p>
        </div>
        <div className="theme-grid" role="radiogroup" aria-labelledby="theme-title">
          {THEMES.map((th) => (
            <label key={th.id} className={`theme-option${theme === th.id ? " is-current" : ""}`}>
              <input type="radio" className="sr-only" name="theme" value={th.id} checked={theme === th.id} onChange={() => setTheme(th.id)} />
              <span className="theme-swatch" aria-hidden="true" style={{ ["--swatch-bg" as string]: th.bg, ["--swatch-accent" as string]: th.accent }} />
              <span className="theme-name">
                {th.name}
                {th.light ? <small> ({t.appearance.light})</small> : null}
              </span>
              {theme === th.id ? <Icon name="check" size={16} /> : null}
            </label>
          ))}
        </div>
      </section>

      <section className="section" aria-labelledby="photo-title">
        <div>
          <h2 id="photo-title">{t.appearance.photo}</h2>
          <p className="muted">{t.appearance.photoHint}</p>
        </div>
        <div className="photo-row">
          <Avatar name={me.name} handle={me.handle} url={me.avatar_url} size={64} />
          <div className="photo-actions">
            <button type="button" className="btn" disabled={busy} onClick={() => fileInput.current?.click()}>
              <Icon name="image" size={16} /> {t.appearance.photoChoose}
            </button>
            {me.avatar_url ? (
              <button type="button" className="btn btn-quiet" disabled={busy} onClick={() => void save(api.clearAvatar(me.id))}>
                {t.appearance.photoRemove}
              </button>
            ) : null}
          </div>
          <input ref={fileInput} type="file" className="sr-only" tabIndex={-1} accept={PHOTO_TYPES.join(",")} aria-label={t.appearance.photoChoose} onChange={onFile} />
        </div>
        {error ? (
          <p className="callout callout-error" role="alert">
            {error}
          </p>
        ) : null}
      </section>
    </div>
  );
}
