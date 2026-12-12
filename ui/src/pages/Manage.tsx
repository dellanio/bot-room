import { Link, NavLink } from "react-router-dom";
import { TopBar } from "../components/TopBar";
import { Icon } from "../components/ui";
import { t } from "../strings";
import { Appearance } from "./Appearance";
import { Audit } from "./Audit";
import { Bots } from "./Bots";
import { General } from "./General";
import { Server } from "./Server";

export type ManageTab = "general" | "bots" | "audit" | "server" | "appearance";

/** Configurações, abertas pela engrenagem do trilho: geral, bots, registro de atividade, servidor e aparência. */
export function Manage({ tab }: { tab: ManageTab }) {
  return (
    <div className="app">
      <TopBar
        start={
          <Link className="btn btn-quiet" to="/" aria-label={t.shell.back}>
            <Icon name="back" size={16} /> <span className="hide-narrow">{t.shell.back}</span>
          </Link>
        }
      />
      <main className="manage">
        <div className="manage-panel glass-panel">
          <nav className="manage-tabs" aria-label={t.manage.sections}>
            <NavLink to="/geral">{t.manage.general}</NavLink>
            <NavLink to="/bots">{t.nav.bots}</NavLink>
            <NavLink to="/config">{t.manage.audit}</NavLink>
            <NavLink to="/servidor">{t.manage.server}</NavLink>
            <NavLink to="/aparencia">{t.manage.appearance}</NavLink>
          </nav>
          {tab === "general" ? <General /> : tab === "bots" ? <Bots /> : tab === "audit" ? <Audit /> : tab === "server" ? <Server /> : <Appearance />}
        </div>
      </main>
    </div>
  );
}
