import { useEffect, useState } from "react";
import { api } from "../api";
import { Icon } from "../components/ui";
import { desktop, inDesktop, useAutostart } from "../desktop";
import { t } from "../strings";
import type { About } from "../types";

const AUTHOR = { handle: "@dellanioz", url: "https://x.com/dellanioz" };

/** O aplicativo nesta máquina: abrir com o sistema, versão instalada e pasta de dados. */
export function General() {
  const [about, setAbout] = useState<About | null>(null);
  const [failed, setFailed] = useState(false);
  const here = inDesktop();
  const autostart = useAutostart();

  useEffect(() => {
    api
      .about()
      .then(setAbout)
      .catch(() => setFailed(true));
  }, []);

  const [before, after = ""] = t.general.credit.split("{author}");

  return (
    <div className="page-inner">
      <header className="page-head">
        <div>
          <h1>{t.manage.general}</h1>
          <p className="muted">{t.general.intro}</p>
        </div>
      </header>

      {failed ? (
        <p className="callout callout-error" role="alert">
          <Icon name="alert" size={16} /> {t.general.aboutFailed}
        </p>
      ) : null}

      <section className="section setting">
        <div>
          <h2 id="autostart-title">{t.general.autostart}</h2>
          <p className="muted">{t.general.autostartHint}</p>
          {here ? null : <p className="muted">{t.general.desktopOnly}</p>}
        </div>
        <button
          type="button"
          role="switch"
          className="switch"
          aria-checked={autostart === true}
          aria-labelledby="autostart-title"
          disabled={autostart === null}
          onClick={() => desktop.setAutostart(!autostart)}
        />
      </section>

      <section className="section setting">
        <div>
          <h2>{t.general.version}</h2>
          <p className="muted">{t.general.versionHint}</p>
        </div>
        <span className="setting-value">{about?.version ?? "—"}</span>
      </section>

      <section className="section setting">
        <div>
          <h2>{t.general.dataDir}</h2>
          <p className="muted">{t.general.dataDirHint}</p>
          {about ? <code className="address">{about.data_dir}</code> : null}
        </div>
        {here ? (
          <button type="button" className="btn" onClick={desktop.openDataDir}>
            {t.general.openFolder}
          </button>
        ) : null}
      </section>

      <p className="muted credit">
        {before}
        <a href={AUTHOR.url} target="_blank" rel="noreferrer">
          {AUTHOR.handle}
        </a>
        {after}
      </p>
    </div>
  );
}
