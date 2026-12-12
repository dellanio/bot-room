// Em JavaScript de propósito: lê arquivos do disco com node:fs, e o projeto não traz os tipos do Node.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

const styles = resolve(dirname(fileURLToPath(import.meta.url)), "styles");
const themes = readFileSync(join(styles, "themes.css"), "utf8");

/** Os valores pedidos pelo dono para cada tema. */
const SPEC = {
  "obsidian-amber": { "--bg-app": "#0A0B0D", "--bg-panel": "rgba(20, 22, 26, 0.44)", "--text-primary": "#F3F4F6", "--accent": "#F0B938", "--accent-hover": "#F5C75B", "--accent-fg": "#0A0B0D", "--host-bubble-bg": "#F0B938", "--host-bubble-fg": "#0A0B0D", "--status-online": "#34D399" },
  "obsidian-violet": { "--bg-app": "#09090B", "--bg-panel": "rgba(18, 18, 22, 0.44)", "--text-primary": "#F4F4F5", "--accent": "#7C5CF6", "--accent-hover": "#9378FA", "--accent-fg": "#FFFFFF", "--host-bubble-bg": "#6D4AE8", "--host-bubble-fg": "#FFFFFF", "--status-online": "#34D399" },
  "graphite-moss": { "--bg-app": "#0B0E0D", "--bg-panel": "rgba(20, 25, 23, 0.58)", "--text-primary": "#E8E6DF", "--accent": "#8FA876", "--accent-hover": "#A1B989", "--accent-fg": "#0B0E0D", "--host-bubble-bg": "#E8E6DF", "--host-bubble-fg": "#0B0E0D", "--status-online": "#6EE7B7" },
  "midnight-cobalt": { "--bg-app": "#090C12", "--bg-panel": "rgba(18, 24, 36, 0.4)", "--text-primary": "#F1F5F9", "--accent": "#4F8CFF", "--accent-hover": "#6BA0FF", "--accent-fg": "#FFFFFF", "--host-bubble-bg": "#3B82F6", "--host-bubble-fg": "#FFFFFF", "--status-online": "#4ADE80" },
  "porcelain-glass": { "--bg-app": "#EEF1F5", "--bg-panel": "rgba(255, 255, 255, 0.5)", "--text-primary": "#111827", "--accent": "#0F766E", "--accent-hover": "#0D9488", "--accent-fg": "#FFFFFF", "--host-bubble-bg": "#0F766E", "--host-bubble-fg": "#FFFFFF", "--status-online": "#10B981" },
};

function block(id) {
  const start = themes.indexOf(`[data-theme="${id}"]`);
  expect(start, id).toBeGreaterThanOrEqual(0);
  return themes.slice(start, themes.indexOf("}", start));
}

it("cada tema traz as cores pedidas", () => {
  for (const [id, tokens] of Object.entries(SPEC)) {
    const css = block(id);
    for (const [name, value] of Object.entries(tokens)) {
      expect(css, `${id} ${name}`).toMatch(new RegExp(`${name}:\\s*${value.replace(/[()]/g, "\\$&")};`, "i"));
    }
  }
});

it("sem escolha, o painel usa o Midnight Cobalt", () => {
  expect(themes).toMatch(/:root,\s*\[data-theme="midnight-cobalt"\]/);
});

it("a grade de tipos de bot segura os rádios escondidos dentro da própria rolagem", () => {
  // o rádio escondido é absoluto: sem um ancestral posicionado ele escapa da grade
  // que rola e estica a rolagem do diálogo inteiro
  const dialogs = readFileSync(join(styles, "dialogs.css"), "utf8");
  expect(dialogs).toMatch(/\.maker-option \{[^}]*position: relative;/);
});

it("só o tema claro declara esquema de cores claro", () => {
  expect(block("porcelain-glass")).toMatch(/color-scheme:\s*light/);
  for (const id of ["obsidian-amber", "obsidian-violet", "graphite-moss", "midnight-cobalt"]) expect(block(id)).not.toMatch(/color-scheme:\s*light/);
});

it("as telas não trazem mais o azul antigo nem branco fixo em fundos e bordas", () => {
  const files = readdirSync(styles).filter((f) => f.endsWith(".css") && f !== "themes.css" && f !== "tokens.css");
  const stray = files.flatMap((f) =>
    readFileSync(join(styles, f), "utf8")
      .split("\n")
      .map((line, i) => ({ line, where: `${f}:${i + 1}` }))
      // o brilho de cima das superfícies (inset 0 1px 0) é branco em todos os temas
      .filter(({ line }) => /rgba\((56, 189, 248|125, 211, 252|99, 102, 241)/.test(line) || /rgba\(255, 255, 255/.test(line.replace(/inset 0 1px 0 rgba\(255, 255, 255, [\d.]+\)/g, "")))
      .map(({ where }) => where),
  );
  expect(stray).toEqual([]);
});

it("um tema escolhido vence o padrão e os valores de tokens.css, que usam :root", () => {
  // mesma força de seletor = vale o último; o claro precisa ser mais específico
  // e o mesmo vale para os escuros diante do bloco padrão, que também usa :root
  for (const id of ["obsidian-amber", "obsidian-violet", "graphite-moss", "porcelain-glass"]) expect(themes, id).toContain(`:root[data-theme="${id}"] {`);
});

it("menção dentro da bolha do dono usa a tinta da bolha, não o acento sobre o acento", () => {
  const room = readFileSync(join(styles, "room.css"), "utf8");
  expect(room).toMatch(/\.msg-self \.msg-text mark\s*\{[^}]*color:\s*inherit/);
});

it("o Midnight Cobalt é vidro: painéis e conversa deixam o brilho do fundo passar, com desfoque forte", () => {
  const css = block("midnight-cobalt");
  // nada opaco nas superfícies grandes: uma cor em hexadecimal taparia os orbes
  for (const name of ["--bg-panel", "--bg-elevated", "--surface", "--tabbar", "--bar"]) expect(css, name).toMatch(new RegExp(`${name}:\\s*rgba\\(`));
  // o que é só deste tema fica num bloco que os outros não herdam
  const start = themes.indexOf(':root:not([data-theme]), :root[data-theme="midnight-cobalt"] {');
  expect(start).toBeGreaterThan(0);
  const own = themes.slice(start, themes.indexOf("}", start));
  expect(own).toMatch(/--theme-blur:\s*blur\(24px\)/);
  const tokens = readFileSync(join(styles, "tokens.css"), "utf8");
  expect(tokens).toContain("--blur: var(--theme-blur, blur(14px) saturate(140%));");
  // o botão principal volta a ter o degradê ciano → azul
  expect(own).toMatch(/--primary-bg:\s*linear-gradient/);
  expect(css).not.toContain("--primary-bg");
  // e a luz ambiente que o vidro deixa passar
  expect(own).toMatch(/--aurora:\s*radial-gradient/);
  expect(readFileSync(join(styles, "base.css"), "utf8")).toContain("background: var(--aurora, none);");
  expect(readFileSync(join(styles, "controls.css"), "utf8")).toContain("background: var(--primary-bg, var(--accent));");
});

it("todo tema é vidro, menos o Graphite & Moss: superfícies translúcidas, desfoque forte e luz ambiente própria", () => {
  for (const id of ["obsidian-amber", "obsidian-violet", "porcelain-glass"]) {
    const css = block(id);
    // nada opaco nas superfícies grandes: uma cor em hexadecimal taparia os orbes
    for (const name of ["--bg-panel", "--bg-elevated", "--surface", "--tabbar", "--bar"]) expect(css, `${id} ${name}`).toMatch(new RegExp(`${name}:\\s*rgba\\(`));
    // véu fino: com mais de meio de opacidade o painel volta a parecer chapado
    const alpha = Number(/--bg-panel:\s*rgba\([^)]*,\s*([\d.]+)\)/.exec(css)?.[1]);
    expect(alpha, id).toBeLessThanOrEqual(0.5);
    expect(css, id).toMatch(/--theme-blur:\s*blur\(24px\)/);
    expect(css, id).toMatch(/--aurora:\s*radial-gradient/);
    // quem pede menos transparência continua com as superfícies opacas
    expect(css, id).toMatch(/--solid:\s*#[0-9A-F]{6};/i);
    // o degradê no botão principal é só do Midnight Cobalt
    expect(css, id).not.toMatch(/--primary-bg:\s*linear-gradient/);
  }
  expect(block("obsidian-violet")).toMatch(/--primary-bg:\s*#6D4AE8;/);
  // o Graphite & Moss fica como está: a névoa de floresta faz o papel do vidro
  const moss = block("graphite-moss");
  expect(moss).not.toContain("--theme-blur");
  expect(moss).not.toContain("--aurora");
});

it("o Graphite & Moss tem a névoa de floresta atrás dos painéis, que some junto com o brilho ambiente", () => {
  const base = readFileSync(join(styles, "base.css"), "utf8");
  expect(base).toMatch(/:root\[data-theme="graphite-moss"\] \.orbs::before\s*\{[^}]*filter:\s*blur/);
  // o brilho desligado e o pedido de menos transparência escondem .orbs inteiro, e a névoa vai junto
  expect(base).toMatch(/html\[data-glow="off"\] \.orbs \{ display: none; \}/);
});

it("na aba Geral os botões de uma linha ficam lado a lado, não empilhados", () => {
  const manage = readFileSync(join(styles, "manage.css"), "utf8");
  // ".setting > div" é grade e vence ".setting-actions" sozinho: a regra dos botões precisa do mesmo peso
  expect(manage).toMatch(/\.setting > \.setting-actions\s*\{[^}]*display:\s*flex;[^}]*\}/);
  expect(manage).not.toMatch(/^\.setting-actions\s*\{/m);
  // no celular os botões descem para baixo do texto em vez de espremê-lo
  expect(manage).toMatch(/@media \(max-width: 34rem\) \{\s*\.setting > \.setting-actions\s*\{[^}]*grid-column:\s*1 \/ -1;/);
});
