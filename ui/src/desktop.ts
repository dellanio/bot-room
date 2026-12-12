/**
 * Conversa com o painel de desktop. A janela dele não expõe comando nativo
 * nenhum: a página pede uma ação navegando para um endereço de mentira, que o
 * painel intercepta sem sair da tela, e ele responde com um evento na janela.
 * Num navegador comum nada disso existe, e as ações ficam fora de alcance.
 */
import { useEffect, useState } from "react";

declare global {
  interface Window {
    /** Posto pelo painel de desktop em toda página que ele abre. */
    __BOTROOM_DESKTOP?: boolean;
  }
}

const ACTIONS = "https://app.botroom.invalid/";
const EVENT = "botroom-desktop";

export const inDesktop = () => typeof window !== "undefined" && window.__BOTROOM_DESKTOP === true;

/** Separado para os testes trocarem: o jsdom não navega. */
export const bridge = {
  go: (url: string) => window.location.assign(url),
};

export const desktop = {
  askState: () => bridge.go(`${ACTIONS}state`),
  setAutostart: (on: boolean) => bridge.go(`${ACTIONS}autostart/${on ? "on" : "off"}`),
  openDataDir: () => bridge.go(`${ACTIONS}open-data`),
};

/** O painel abre com o sistema? `null` enquanto ele não responde, ou fora dele. */
export function useAutostart(): boolean | null {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    if (!inDesktop()) return;
    const hear = (e: Event) => {
      const detail = (e as CustomEvent<{ autostart?: unknown }>).detail;
      if (typeof detail?.autostart === "boolean") setOn(detail.autostart);
    };
    window.addEventListener(EVENT, hear);
    desktop.askState();
    return () => window.removeEventListener(EVENT, hear);
  }, []);
  return on;
}
