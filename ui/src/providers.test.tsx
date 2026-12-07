import { render } from "@testing-library/react";
import { Avatar } from "./components/ui";
import { PROVIDERS, ProviderIcon, providerOf } from "./providers";

describe("fabricantes", () => {
  it("traz os oito principais na ordem do dono e o resto em Outros, com Genérico por último", () => {
    expect(PROVIDERS.filter((p) => p.group === "main").map((p) => p.name)).toEqual(["Grok", "Hermes", "Dotz", "Muse", "Google", "Claude Duet", "OpenBot", "agentes.chat"]);
    expect(PROVIDERS).toHaveLength(81);
    expect(new Set(PROVIDERS.map((p) => p.id)).size).toBe(81);
    expect(PROVIDERS[PROVIDERS.length - 1].id).toBe("other");
  });

  it("bot do catálogo sabe o fabricante e usa o logotipo recortado", () => {
    expect(providerOf("claude-duet").maker).toBe("Anthropic");
    expect(providerOf("xai").maker).toBe("xAI");
    const { container } = render(<ProviderIcon provider="claude-duet" size={20} />);
    expect(container.querySelector("img")?.getAttribute("src")).toBe("/bots/claude-duet.png");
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
    expect(container.querySelector('img[data-maker-logo][data-provider="xai"]')?.getAttribute("src")).toBe("/bots/xai.png");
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
