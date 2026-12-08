// Em JavaScript de propósito: lê arquivos do disco com node:fs, e o projeto não traz os tipos do Node.
import { existsSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { CATALOG } from "./catalog";

const dir = resolve(dirname(fileURLToPath(import.meta.url)), "..", "public", "bots");

it("todo tipo com imagem tem o arquivo WebP, e não sobra arquivo sem tipo", () => {
  const withLogo = CATALOG.filter((p) => p.logo).map((p) => `${p.id}.webp`).sort();
  expect(withLogo.filter((f) => !existsSync(join(dir, f)))).toEqual([]);
  expect(readdirSync(dir).sort()).toEqual(withLogo);
});
