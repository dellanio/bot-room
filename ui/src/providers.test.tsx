import { render } from "@testing-library/react";
import { Avatar } from "./components/ui";
import { PROVIDERS, ProviderIcon, providerOf } from "./providers";

describe("fabricantes", () => {
  it("conhece os dezesseis fabricantes, com Outros por último", () => {
    expect(PROVIDERS.map((p) => p.id)).toEqual([
      "xai", "anthropic", "openai", "google", "meta", "microsoft", "mistral", "deepseek",
      "perplexity", "alibaba", "moonshot", "cohere", "amazon", "dotz", "muse", "other",
    ]);
    expect(PROVIDERS[PROVIDERS.length - 1].name).toBe("Outros");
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
    expect(container.querySelector('[data-provider="xai"] svg')).not.toBeNull();
    rerender(<Avatar name="Le Chat" handle="lechat" url={null} provider="mistral" />);
    const maker = container.querySelector<HTMLElement>('[data-provider="mistral"]');
    expect(maker?.querySelector("svg")).not.toBeNull();
    expect(maker?.style.getPropertyValue("--maker")).toBe(providerOf("mistral").accent);
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} provider="other" />);
    expect(container.textContent).toBe("GB");
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} />);
    expect(container.textContent).toBe("GB");
  });
});
