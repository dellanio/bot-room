import { render } from "@testing-library/react";
import { Avatar } from "./components/ui";
import { PROVIDERS, providerOf } from "./providers";

describe("fabricantes", () => {
  it("conhece os sete fabricantes, com Outros por último", () => {
    expect(PROVIDERS.map((p) => p.id)).toEqual(["xai", "anthropic", "openai", "google", "dotz", "muse", "other"]);
    expect(PROVIDERS[6].name).toBe("Outros");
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
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} provider="other" />);
    expect(container.textContent).toBe("GB");
    rerender(<Avatar name="Grok Bot" handle="grok" url={null} />);
    expect(container.textContent).toBe("GB");
  });
});
