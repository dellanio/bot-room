/** Mesma regra do servidor: 2 a 32 caracteres de a-z, 0-9, _ e -; "todos" e "all" são reservados. */
export function isValidHandle(h: string): boolean {
  return /^[a-z0-9_-]{2,32}$/.test(h) && h !== "todos" && h !== "all";
}

/** Sugere um apelido a partir do nome: "Grok Bot" → "grok-bot". */
export function suggestHandle(name: string): string {
  return name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32);
}

const HANDLE_CHAR = /[A-Za-z0-9_-]/;
const GLUE_CHAR = /[\p{L}\p{N}_.-]/u;

/** A menção que está sendo digitada logo antes do cursor, se houver. */
export function mentionQuery(text: string, caret: number): { start: number; query: string } | null {
  let i = caret;
  while (i > 0 && HANDLE_CHAR.test(text[i - 1])) i--;
  if (i === 0 || text[i - 1] !== "@") return null;
  const at = i - 1;
  // "@" colado a uma palavra é e-mail, não menção
  if (at > 0 && GLUE_CHAR.test(text[at - 1])) return null;
  return { start: at, query: text.slice(i, caret) };
}

/** Troca a menção em digitação pelo apelido escolhido. */
export function applyMention(text: string, caret: number, handle: string): { text: string; caret: number } {
  const q = mentionQuery(text, caret);
  if (!q) return { text, caret };
  const inserted = `@${handle} `;
  return { text: text.slice(0, q.start) + inserted + text.slice(caret), caret: q.start + inserted.length };
}

export interface TextPart {
  text: string;
  mention?: true;
}

/** Divide o texto em trechos, marcando as menções a apelidos conhecidos (e a @todos). */
export function splitMentions(text: string, handles: string[]): TextPart[] {
  const known = new Set([...handles.map((h) => h.toLowerCase()), "todos", "all"]);
  const parts: TextPart[] = [];
  const re = /@([A-Za-z0-9_-]+)/g;
  let last = 0;
  let plain = "";
  for (let m = re.exec(text); m; m = re.exec(text)) {
    const glued = m.index > 0 && GLUE_CHAR.test(text[m.index - 1]);
    if (glued || !known.has(m[1].toLowerCase())) continue;
    plain += text.slice(last, m.index);
    if (plain) parts.push({ text: plain });
    plain = "";
    parts.push({ text: m[0], mention: true });
    last = m.index + m[0].length;
  }
  plain += text.slice(last);
  if (plain) parts.push({ text: plain });
  return parts;
}
