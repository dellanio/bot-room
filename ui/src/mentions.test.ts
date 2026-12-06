import { applyMention, mentionQuery, splitMentions } from "./mentions";

describe("mentionQuery", () => {
  it("encontra a menção sendo digitada", () => {
    expect(mentionQuery("oi @gr", 6)).toEqual({ start: 3, query: "gr" });
    expect(mentionQuery("@", 1)).toEqual({ start: 0, query: "" });
    expect(mentionQuery("linha\n@mu", 9)).toEqual({ start: 6, query: "mu" });
  });
  it("ignora e-mail e menção já terminada", () => {
    expect(mentionQuery("a@gr", 4)).toBeNull();
    expect(mentionQuery("oi @grok tudo", 13)).toBeNull();
    expect(mentionQuery("sem arroba", 5)).toBeNull();
  });
});

describe("applyMention", () => {
  it("completa o apelido e deixa um espaço", () => {
    expect(applyMention("oi @gr", 6, "grok")).toEqual({ text: "oi @grok ", caret: 9 });
  });
  it("preserva o texto depois do cursor", () => {
    expect(applyMention("oi @gr, tudo bem?", 6, "grok")).toEqual({ text: "oi @grok , tudo bem?", caret: 9 });
  });
});

describe("splitMentions", () => {
  it("separa só os apelidos conhecidos", () => {
    expect(splitMentions("oi @grok e @ninguem, fulano@email.com @todos", ["grok"])).toEqual([
      { text: "oi " },
      { text: "@grok", mention: true },
      { text: " e @ninguem, fulano@email.com " },
      { text: "@todos", mention: true },
    ]);
  });
});
