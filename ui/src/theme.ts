/**
 * Tema do painel. As cores ficam em styles/themes.css, escolhidas pelo atributo
 * data-theme da página; aqui ficam a lista, a escolha guardada neste navegador
 * e a troca, que vale na hora.
 */
import { useSyncExternalStore } from "react";

export type ThemeId = "obsidian-amber" | "obsidian-violet" | "graphite-moss" | "midnight-cobalt" | "porcelain-glass";

export interface Theme {
  id: ThemeId;
  name: string;
  /** Fundo e acento, para a amostra de duas cores. */
  bg: string;
  accent: string;
  light?: boolean;
}

export const THEMES: Theme[] = [
  { id: "obsidian-amber", name: "Obsidian & Amber", bg: "#0A0B0D", accent: "#F0B938" },
  { id: "obsidian-violet", name: "Obsidian Violet", bg: "#09090B", accent: "#7C5CF6" },
  { id: "graphite-moss", name: "Graphite & Moss", bg: "#0B0E0D", accent: "#8FA876" },
  { id: "midnight-cobalt", name: "Midnight Cobalt", bg: "#090C12", accent: "#4F8CFF" },
  { id: "porcelain-glass", name: "Porcelain Glass", bg: "#EEF1F5", accent: "#0F766E", light: true },
];

export const DEFAULT_THEME: ThemeId = "midnight-cobalt";
const KEY = "botroom.theme";

function isTheme(id: unknown): id is ThemeId {
  return THEMES.some((t) => t.id === id);
}

function stored(): unknown {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null; // navegador sem armazenamento: o tema vale só nesta visita
  }
}

let current: ThemeId = DEFAULT_THEME;
const listeners = new Set<() => void>();

function apply(id: ThemeId): ThemeId {
  current = id;
  document.documentElement.dataset.theme = id;
  for (const fn of listeners) fn();
  return id;
}

/** Aplica o tema guardado, ou o padrão. Chamado antes do primeiro quadro. */
export function initTheme(): ThemeId {
  const saved = stored();
  return apply(isTheme(saved) ? saved : DEFAULT_THEME);
}

export function currentTheme(): ThemeId {
  return current;
}

/** Troca o tema na hora e guarda a escolha. Nome desconhecido vira o padrão. */
export function setTheme(id: unknown): ThemeId {
  const next = isTheme(id) ? id : DEFAULT_THEME;
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // sem armazenamento, a troca ainda vale para esta visita
  }
  return apply(next);
}

function subscribe(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function useTheme(): ThemeId {
  return useSyncExternalStore(subscribe, currentTheme, currentTheme);
}
