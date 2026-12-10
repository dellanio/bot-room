// Em JavaScript de propósito: lê arquivos do disco com node:fs, e o projeto não traz os tipos do Node.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

const ui = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const offline = resolve(ui, "..", "desktop", "offline");

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
}

/** Endereços que não saem da máquina: o próprio hub, namespaces XML e os sinais que o painel intercepta ("tentar de novo" e as ações da aba Geral). */
const LOCAL = /^https?:\/\/(127\.0\.0\.1|localhost|tauri\.localhost|www\.w3\.org\/|(retry|app)\.botroom\.invalid\/)/;
/** Links que só abrem quando o dono clica (no navegador do sistema); nada é carregado deles. */
const LINKS = ["https://tailscale.com/download", "https://x.com/dellanioz"];

it("nem o painel nem a tela de servidor parado apontam para fora", () => {
  const files = [
    join(ui, "index.html"),
    join(offline, "index.html"),
    join(offline, "offline.css"),
    ...walk(join(ui, "src")).filter((f) => /\.(css|ts|tsx)$/.test(f) && !/\.test\.[jt]sx?$/.test(f) && !f.endsWith("test-utils.tsx")),
  ];
  expect(files.length).toBeGreaterThan(40);
  const outside = files.flatMap((file) =>
    (readFileSync(file, "utf8").match(/https?:\/\/[^\s"'`)<]+/g) ?? []).filter((url) => !LOCAL.test(url) && !LINKS.includes(url)).map((url) => `${file}: ${url}`),
  );
  expect(outside).toEqual([]);
});

it("a tela de servidor parado usa as cores e as fontes do painel", () => {
  const css = readFileSync(join(offline, "offline.css"), "utf8");
  expect(css).toContain("#07080c");
  const fonts = [...css.matchAll(/url\("(fonts\/[^"]+\.woff2)"\)/g)].map((m) => m[1]);
  expect(fonts.length).toBeGreaterThanOrEqual(2);
  for (const font of fonts) expect(existsSync(join(offline, font)), font).toBe(true);
});
