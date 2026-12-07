/**
 * Textos da interface. `t` aponta para o dicionário do idioma em uso; quem
 * troca o idioma chama `setLang` e redesenha a tela.
 */
import { useSyncExternalStore } from "react";
import { en, type Dict } from "./i18n/en";
import { es } from "./i18n/es";
import { ptBR } from "./i18n/pt-BR";
import { zhCN } from "./i18n/zh-CN";

export type Lang = "en" | "pt-BR" | "es" | "zh-CN";

/** Os idiomas, na ordem da lista, cada um com o nome escrito nele mesmo. */
export const LANGS: { code: Lang; name: string }[] = [
  { code: "en", name: "English" },
  { code: "pt-BR", name: "Português (Brasil)" },
  { code: "es", name: "Español" },
  { code: "zh-CN", name: "简体中文" },
];

export const DEFAULT_LANG: Lang = "en";

const DICTS: Record<Lang, Dict> = { en, "pt-BR": ptBR, es, "zh-CN": zhCN };

export function isLang(code: unknown): code is Lang {
  return typeof code === "string" && Object.hasOwn(DICTS, code);
}

let current: Lang = DEFAULT_LANG;
export let t: Dict = DICTS[current];

export function currentLang(): Lang {
  return current;
}

/** Troca o idioma dos textos. Código desconhecido vira o padrão. */
export function setLang(code: unknown): Lang {
  current = isLang(code) ? code : DEFAULT_LANG;
  t = DICTS[current];
  if (typeof document !== "undefined") document.documentElement.lang = current;
  for (const fn of listeners) fn();
  return current;
}

const listeners = new Set<() => void>();

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** O idioma em uso. Quem chama é redesenhado, com tudo que está dentro, quando ele muda. */
export function useLang(): Lang {
  return useSyncExternalStore(subscribe, currentLang, currentLang);
}
