import { useId, useState } from "react";
import { api, ApiError } from "../api";
import { isValidHandle, suggestHandle } from "../mentions";
import { guessProvider, providerOf } from "../providers";
import { t } from "../strings";
import type { InviteResult, Provider } from "../types";
import { Modal } from "./InviteDialog";
import { InvitePanel } from "./InvitePanel";
import { ProviderPicker } from "./ProviderPicker";
import { Icon } from "./ui";

interface Props {
  /** Sala em que o bot novo entra; sem ela, o servidor usa a sala padrão. */
  roomId: number | null;
  onClose: () => void;
}

/**
 * Convidar um bot: à esquerda quem ele é, à direita o convite. O convite só
 * existe depois de criar o bot, porque é aí que o servidor gera o token.
 */
export function InviteModal({ roomId, onClose }: Props) {
  const [provider, setProvider] = useState<Provider>("other");
  /** A pessoa escolheu o tipo; a partir daí o palpite pelo nome não mexe mais nele. */
  const [picked, setPicked] = useState(false);
  const [name, setName] = useState("");
  const [nameTouched, setNameTouched] = useState(false);
  const [handle, setHandle] = useState("");
  const [handleTouched, setHandleTouched] = useState(false);
  const [description, setDescription] = useState("");
  const [tried, setTried] = useState(false);
  const [taken, setTaken] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<InviteResult | null>(null);
  const hintId = useId();
  const errId = useId();

  const effective = handleTouched ? handle : suggestHandle(name);
  const invalid = !isValidHandle(effective);
  const showInvalid = invalid && (tried || (handleTouched && handle !== ""));
  const created = result !== null;
  const askType = !picked && provider === "other";

  const pickProvider = (p: Provider) => {
    setPicked(true);
    setProvider(p);
    // a sugestão de nome só vale enquanto a pessoa não escreveu o dela
    if (!nameTouched) setName(providerOf(p).defaultBot);
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setTried(true);
    // sem tipo descoberto nem escolhido, a pergunta aparece e o bot ainda não é criado
    if (busy || created || !name.trim() || invalid || askType) return;
    setBusy(true);
    setTaken(false);
    setError(null);
    try {
      setResult(await api.createBot(name.trim(), effective, description.trim(), provider, roomId ? [roomId] : undefined));
    } catch (err) {
      if (err instanceof ApiError && err.status === 409) setTaken(true);
      else setError(err instanceof ApiError && err.status === 0 ? t.errors.offline : err instanceof ApiError && err.message !== err.code ? err.message : t.errors.generic);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal title={created ? t.invite.title(result.bot.name) : t.bots.new} onClose={onClose} dismissable={!created} wide>
      <div className="invite-cols">
        <form className="invite-form" onSubmit={submit} noValidate>
          <ProviderPicker value={provider} onChange={pickProvider} disabled={created} undecided={askType} />
          {tried && askType && !created ? (
            <p className="callout callout-warn" role="alert">
              {t.bots.typeAsk}
            </p>
          ) : null}
          <label className="field">
            <span>{t.bots.name}</span>
            <input
              value={name}
              onChange={(e) => {
                setNameTouched(true);
                setName(e.target.value);
                if (!picked) setProvider(guessProvider(e.target.value, handleTouched ? handle : "") ?? "other");
              }}
              placeholder={t.bots.namePlaceholder}
              maxLength={60}
              disabled={created}
              aria-invalid={(tried && !name.trim()) || undefined}
              required
            />
          </label>
          <div className="field">
            <label className="field">
              <span>{t.bots.handle}</span>
              <span className="input-prefix">
                <span aria-hidden="true">@</span>
                <input
                  value={effective}
                  onChange={(e) => {
                    setHandleTouched(true);
                    setTaken(false);
                    setHandle(e.target.value);
                  }}
                  maxLength={32}
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  disabled={created}
                  aria-invalid={showInvalid || taken}
                  aria-describedby={`${hintId} ${errId}`}
                />
              </span>
            </label>
            <small id={hintId}>{t.bots.handleHint}</small>
            <span id={errId} className="field-error" role="alert">
              {showInvalid ? t.bots.handleInvalid : taken ? t.bots.handleTaken : ""}
            </span>
          </div>
          <label className="field">
            <span>{t.bots.description}</span>
            <input value={description} onChange={(e) => setDescription(e.target.value)} placeholder={t.bots.descriptionPlaceholder} maxLength={300} disabled={created} />
          </label>
          {error ? (
            <p className="callout callout-error" role="alert">
              {error}
            </p>
          ) : null}
          {created ? null : (
            <div className="actions">
              <button type="button" className="btn btn-quiet" onClick={onClose}>
                {t.common.cancel}
              </button>
              <button type="submit" className="btn btn-primary" disabled={busy} aria-busy={busy}>
                <Icon name="key" size={16} /> {t.bots.create}
              </button>
            </div>
          )}
        </form>
        <div className="invite-side">
          {created ? (
            <>
              <InvitePanel invite={result.invite} inviteNoToken={result.invite_no_token} token={result.token} />
              <div className="actions">
                <button type="button" className="btn btn-primary" onClick={onClose}>
                  {t.invite.done}
                </button>
              </div>
            </>
          ) : (
            <div className="invite-pending">
              <Icon name="key" size={22} />
              <p>{t.invite.pending}</p>
            </div>
          )}
        </div>
      </div>
    </Modal>
  );
}
