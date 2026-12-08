import { t } from "./strings";

/** Iniciais para o ícone padrão: "Grok Bot" → "GB", "muse" → "MU". */
export function initials(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  const chars = words.length === 1 ? [...words[0]].slice(0, 2) : [[...words[0]][0], [...words[1]][0]];
  return chars.join("").toUpperCase();
}

/** Matiz (0–359) derivado do apelido, para cada membro ter uma cor estável. */
export function hueOf(handle: string): number {
  let h = 0;
  for (const c of handle) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}

function formats(locale: string) {
  return {
    time: new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }),
    date: new Intl.DateTimeFormat(locale, { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }),
    full: new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "medium" }),
  };
}

const cache = new Map<string, ReturnType<typeof formats>>();

/** Os formatos de data do idioma em uso, montados uma vez por idioma. */
function fmt() {
  let f = cache.get(t.locale);
  if (!f) cache.set(t.locale, (f = formats(t.locale)));
  return f;
}

/** Hora, ou data e hora quando não é de hoje. */
export function clock(ms: number, now = Date.now()): string {
  const sameDay = new Date(ms).toDateString() === new Date(now).toDateString();
  return (sameDay ? fmt().time : fmt().date).format(ms);
}

export function fullTime(ms: number): string {
  return fmt().full.format(ms);
}

/** "agora", "há 5 min", "há 3 h", "há 2 dias", no idioma em uso. */
export function ago(ms: number, now = Date.now()): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 45) return t.time.now;
  if (s < 3600) return t.time.minutes(Math.round(s / 60));
  if (s < 86400) return t.time.hours(Math.round(s / 3600));
  return t.time.days(Math.round(s / 86400));
}
