import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach } from "vitest";
import { setLang } from "./strings";

// os testes conferem os textos em português, o idioma em que o painel nasceu
beforeEach(() => {
  setLang("pt-BR");
});
afterEach(() => cleanup());
