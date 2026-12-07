import { useEffect, useRef, useState } from "react";
import { api, ApiError } from "../api";
import { t } from "../strings";
import type { AllowedRange, NetworkInfo } from "../types";
import { Icon, Spinner } from "./ui";

const SCHEME = "http:";

/**
 * Redes privadas aceitas além do Tailscale e o endereço que vai no convite.
 * Cada mudança é gravada na hora. No assistente (`wizard`), escolher uma rede
 * desta máquina já define o endereço do convite, porque ainda não há outro.
 */
export function NetworkEditor({ wizard = false, onChange }: { wizard?: boolean; onChange?: (info: NetworkInfo) => void }) {
  const [info, setInfo] = useState<NetworkInfo | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [cidr, setCidr] = useState("");
  const [label, setLabel] = useState("");
  const [address, setAddress] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [touched, setTouched] = useState(false);
  const notify = useRef(onChange);
  notify.current = onChange;

  const accept = (next: NetworkInfo) => {
    setInfo(next);
    setAddress(next.invite_url ?? "");
    notify.current?.(next);
  };

  useEffect(() => {
    let alive = true;
    api
      .network()
      .then((n) => alive && accept(n))
      .catch(() => alive && setLoadFailed(true));
    return () => {
      alive = false;
    };
  }, []);

  if (loadFailed) {
    return (
      <p className="callout callout-error" role="alert">
        <Icon name="alert" size={16} /> {t.net.loadFailed}
      </p>
    );
  }
  if (!info) return <Spinner />;

  const save = async (ranges: AllowedRange[], inviteUrl?: string) => {
    setBusy(true);
    setError(null);
    try {
      accept(await api.saveNetwork(ranges, inviteUrl));
      setTouched(true);
      return true;
    } catch (err) {
      setError(err instanceof ApiError && err.message !== err.code ? err.message : t.net.failed);
      return false;
    } finally {
      setBusy(false);
    }
  };

  const add = async (e: React.FormEvent) => {
    e.preventDefault();
    if (cidr.trim() === "") return;
    if (await save([...info.ranges, { cidr: cidr.trim(), label: label.trim() }])) {
      setCidr("");
      setLabel("");
    }
  };

  // o hub fala HTTP puro dentro da rede privada; montado em partes porque o painel não traz endereços fixos de fora
  const urlOf = (ip: string) => `${SCHEME}//${ip.includes(":") ? `[${ip}]` : ip}:${info.port}`;
  const have = new Set([...info.ranges.map((r) => r.cidr), ...info.cli_ranges]);
  const suggestions = info.local_networks.filter((n) => !have.has(n.cidr));
  const anyOther = have.size > 0;
  const addressChoices = info.local_networks
    .filter((n) => have.has(n.cidr))
    .map((n) => urlOf(n.ip))
    .filter((u) => u !== info.invite_url);
  const noAddressYet = info.invite_url === null && !info.invite_url_fixed;

  return (
    <div className="stack">
      <ul className="net-list">
        <li className="net-row">
          <strong>{t.net.always}</strong>
          <span className="muted">{t.net.alwaysHint}</span>
        </li>
        {info.cli_ranges.map((c) => (
          <li key={`cli-${c}`} className="net-row">
            <code>{c}</code>
            <span className="muted">{t.net.cliTag}</span>
          </li>
        ))}
        {info.ranges.map((r) => (
          <li key={r.cidr} className="net-row">
            <span>
              <code>{r.cidr}</code>
              {r.label ? <span className="muted"> {r.label}</span> : null}
            </span>
            {info.can_edit ? (
              <button type="button" className="btn btn-quiet" disabled={busy} aria-label={t.net.remove(r.cidr)} onClick={() => void save(info.ranges.filter((x) => x.cidr !== r.cidr))}>
                <Icon name="x" size={14} />
              </button>
            ) : null}
          </li>
        ))}
      </ul>

      {anyOther ? (
        <p className="callout callout-warn">
          <Icon name="alert" size={16} /> {t.net.warning}
        </p>
      ) : null}

      {info.can_edit ? (
        <>
          {suggestions.length > 0 ? (
            <div className="net-suggest">
              <span className="muted">{t.net.detected}</span>
              {suggestions.map((n) => (
                <button
                  key={n.cidr}
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => void save([...info.ranges, { cidr: n.cidr, label: n.name }], wizard && noAddressYet ? urlOf(n.ip) : undefined)}
                >
                  {t.net.suggest(n.name, n.cidr)}
                </button>
              ))}
            </div>
          ) : null}
          <form className="net-add" onSubmit={add}>
            <label className="field">
              <span>{t.net.rangeLabel}</span>
              <input value={cidr} onChange={(e) => setCidr(e.target.value)} placeholder="192.168.1.0/24" maxLength={50} autoCapitalize="none" autoCorrect="off" spellCheck={false} />
            </label>
            <label className="field">
              <span>{t.net.labelLabel}</span>
              <input value={label} onChange={(e) => setLabel(e.target.value)} maxLength={60} />
            </label>
            <button type="submit" className="btn" disabled={busy || cidr.trim() === ""}>
              {t.net.add}
            </button>
          </form>
        </>
      ) : (
        <p className="muted">{t.net.readOnly}</p>
      )}

      {error ? (
        <p className="callout callout-error" role="alert">
          {error}
        </p>
      ) : null}

      {anyOther || info.invite_url ? (
        <div className="stack">
          <h3>{t.net.inviteTitle}</h3>
          {info.invite_url_fixed ? (
            <p className="muted">
              {t.net.inviteFixed} <code className="address">{info.public_url}</code>
            </p>
          ) : info.can_edit ? (
            <>
              <p className="muted">{info.invite_url ? <code className="address">{info.invite_url}</code> : t.net.inviteAuto(info.public_url)}</p>
              <form
                className="net-add"
                onSubmit={(e) => {
                  e.preventDefault();
                  void save(info.ranges, address.trim());
                }}
              >
                <label className="field">
                  <span>{t.net.inviteTitle}</span>
                  <input value={address} onChange={(e) => setAddress(e.target.value)} placeholder={urlOf("192.168.1.10")} maxLength={200} autoCapitalize="none" autoCorrect="off" spellCheck={false} />
                </label>
                <button type="submit" className="btn" disabled={busy || address.trim() === (info.invite_url ?? "")}>
                  {t.net.inviteSave}
                </button>
                {info.invite_url ? (
                  <button type="button" className="btn btn-quiet" disabled={busy} onClick={() => void save(info.ranges, "")}>
                    {t.net.inviteReset}
                  </button>
                ) : null}
              </form>
              {addressChoices.length > 0 ? (
                <div className="net-suggest">
                  {addressChoices.map((u) => (
                    <button key={u} type="button" className="btn" disabled={busy} onClick={() => void save(info.ranges, u)}>
                      {t.net.inviteUse(u)}
                    </button>
                  ))}
                </div>
              ) : null}
              <p className="muted">{t.net.inviteHint}</p>
            </>
          ) : (
            <code className="address">{info.public_url}</code>
          )}
        </div>
      ) : null}

      {info.firewall_error ? (
        <p className="callout callout-error" role="alert">
          {t.net.fwError} {info.firewall_error}
        </p>
      ) : info.firewall === "managed" && anyOther ? (
        <p className="muted">{t.net.fwManaged}</p>
      ) : info.firewall === "manual" && info.firewall_command && (info.ranges.length > 0 || touched) ? (
        <div className="stack">
          <p className="muted">{t.net.fwManual}</p>
          <code className="net-command">{info.firewall_command}</code>
        </div>
      ) : null}
    </div>
  );
}
