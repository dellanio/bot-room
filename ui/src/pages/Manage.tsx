import { Link, NavLink } from "react-router-dom";
import { TopBar } from "../components/TopBar";
import { Icon } from "../components/ui";
import { t } from "../strings";
import { Audit } from "./Audit";
import { Bots } from "./Bots";
import { Server } from "./Server";

export type ManageTab = "bots" | "audit" | "server";

/** Gerência, aberta pela engrenagem do trilho: bots, registro de atividade e servidor. */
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
            <NavLink to="/bots">{t.nav.bots}</NavLink>
            <NavLink to="/config">{t.manage.audit}</NavLink>
            <NavLink to="/servidor">{t.manage.server}</NavLink>
          </nav>
          {tab === "bots" ? <Bots /> : tab === "audit" ? <Audit /> : <Server />}
        </div>
      </main>
    </div>
  );
}
