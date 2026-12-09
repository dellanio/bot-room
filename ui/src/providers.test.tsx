import { render } from "@testing-library/react";
import { Avatar } from "./components/ui";
import { PROVIDERS, ProviderIcon, guessProvider, providerOf } from "./providers";

describe("fabricantes", () => {
  it("traz os principais na ordem da grade do dono e o resto em Outros, com Genérico por último", () => {
    expect(PROVIDERS.filter((p) => p.group === "main").map((p) => p.id)).toEqual([
      "muse", "xai", "dotz", "claude-duet", "google", "instinct", "openclaw", "hermes", "poke", "moonshot",
      "deepseek", "minimax", "workbuddy", "fo", "pally", "quest", "manus", "perplexity", "agentes-chat", "mistral",
      "devin", "dougbot", "anthropic", "openai",
    ]);
    // todos os da grade usam a imagem recortada, não um desenho
    expect(PROVIDERS.filter((p) => p.group === "main").every((p) => p.logo)).toBe(true);
    expect(PROVIDERS).toHaveLength(91);
    expect(new Set(PROVIDERS.map((p) => p.id)).size).toBe(91);
    expect(PROVIDERS[PROVIDERS.length - 1].id).toBe("other");
  });

  it("bot do catálogo sabe o fabricante e usa o logotipo recortado", () => {
    expect(providerOf("claude-duet").maker).toBe("Anthropic");
    expect(providerOf("xai").maker).toBe("xAI");
    const { container } = render(<ProviderIcon provider="claude-duet" size={20} />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe("/bots/claude-duet.webp");
  });

  it("cada fabricante tem desenho próprio", () => {
    const drawings = PROVIDERS.map((p) => render(<ProviderIcon provider={p.id} />).container.innerHTML);
    expect(new Set(drawings).size).toBe(PROVIDERS.length);
  });

  it("valor desconhecido ou ausente cai em Outros", () => {
    expect(providerOf("acme").id).toBe("other");
    expect(providerOf(undefined).id).toBe("other");
    expect(providerOf("google").name).toBe("Google");
  });

  it("avatar: imagem, depois fabricante, depois iniciais", () => {
    const { container, rerender } = render(<Avatar name="Grok Bot" handle="grok" url="/avatars/a.webp" provider="xai" />);
    expect(container.querySelector("img[data-avatar]")).not.toBeNull();
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} provider="xai" />);
    expect(container.querySelector('img[data-maker-logo][data-provider="xai"]')?.getAttribute("src")).toBe("/bots/xai.webp");
    rerender(<Avatar name="Llama" handle="llama" url={null} provider="meta" />);
    const maker = container.querySelector<HTMLElement>('[data-provider="meta"]');
    expect(maker?.querySelector("svg")).not.toBeNull();
    expect(maker?.style.getPropertyValue("--maker")).toBe(providerOf("meta").accent);
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} provider="other" />);
    expect(container.textContent).toBe("GB");
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} />);
    expect(container.textContent).toBe("GB");
  });

  it("descobre o tipo pelo nome ou pelo apelido, preferindo o nome mais específico", () => {
    expect(guessProvider("Grok Bot", "gb")).toBe("xai");
    expect(guessProvider("Assistente", "claude-code")).toBe("anthropic");
    expect(guessProvider("Claude Duet", "duet")).toBe("claude-duet");
    expect(guessProvider("Copilot Studio", "cs")).toBe("copilot-studio");
    expect(guessProvider("DougBot", "")).toBe("dougbot");
    expect(guessProvider("Doug.Bot", "")).toBe("dougbot");
    expect(providerOf("copilot-studio").group).toBe("other");
    expect(providerOf("cursor").group).toBe("other");
    expect(guessProvider("Copilot", "c")).toBe("microsoft");
    expect(guessProvider("gemini", "g")).toBe("google");
    expect(guessProvider("Codex CLI", "codex")).toBe("openai");
    expect(guessProvider("Kimi", "kimi")).toBe("moonshot");
    expect(guessProvider("DeepSeek R1", "ds")).toBe("deepseek");
    expect(guessProvider("WorkBuddy", "wb")).toBe("workbuddy");
    expect(guessProvider("Fo", "fo")).toBe("fo");
    // pedaço de palavra não conta, nem nome que não está no catálogo
    expect(guessProvider("Fofoqueiro", "fofo")).toBeNull();
    expect(guessProvider("Atlas", "atlas")).toBeNull();
    expect(guessProvider("", "")).toBeNull();
  });

  it("bot sem tipo gravado mostra o ícone descoberto pelo nome; gente nunca", () => {
    const { container, rerender } = render(<Avatar name="Grok Bot" handle="gb" url={null} provider="other" guess />);
    expect(container.querySelector('img[data-maker-logo][data-provider="xai"]')).not.toBeNull();
    rerender(<Avatar name="Atlas" handle="atlas" url={null} provider="other" guess />);
    expect(container.textContent).toBe("AT");
    rerender(<Avatar name="Grok Bot" handle="gb" url={null} provider="other" />);
    expect(container.textContent).toBe("GB");
    // o tipo gravado vale mais que o palpite
    rerender(<Avatar name="Grok Bot" handle="gb" url={null} provider="hermes" guess />);
    expect(container.querySelector('img[data-provider="hermes"]')).not.toBeNull();
  });
});
