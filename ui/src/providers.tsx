import { useId, type ReactNode } from "react";
import { CATALOG } from "./catalog";
import type { Provider } from "./types";

export interface ProviderInfo {
  id: Provider;
  /** Nome do bot ou do fabricante, como aparece no seletor. */
  name: string;
  /** Empresa por trás do bot; igual ao nome quando não há outra. */
  maker: string;
  /** Nome sugerido para um bot novo deste tipo. */
  defaultBot: string;
  accent: string;
  /** Aba do seletor em que aparece. */
  group: "main" | "other";
  /** Tem imagem recortada em /bots/<id>.webp; sem ela, vale o desenho. */
  logo: boolean;
}

/** Catálogo na ordem do seletor: os principais, depois o resto, "Outros" por último. */
export const PROVIDERS: readonly ProviderInfo[] = CATALOG;

const OTHER = PROVIDERS[PROVIDERS.length - 1];

/** Dados do fabricante; valor ausente ou desconhecido vale como "Outros". */
export function providerOf(id: string | undefined | null): ProviderInfo {
  return PROVIDERS.find((p) => p.id === id) ?? OTHER;
}

/** Outros nomes pelos quais um tipo é conhecido, além dos que já estão no catálogo. */
const ALIASES: Partial<Record<Provider, string[]>> = {
  xai: ["grok", "xai"],
  anthropic: ["claude code", "claude", "anthropic"],
  openai: ["codex", "chatgpt", "gpt", "openai"],
  google: ["gemini", "google", "bard"],
  meta: ["llama", "meta ai"],
  microsoft: ["copilot", "microsoft"],
  mistral: ["mistral", "le chat", "lechat"],
  alibaba: ["qwen", "tongyi", "alibaba"],
  moonshot: ["kimi", "moonshot"],
  hermes: ["hermes agent", "hermes"],
  cohere: ["cohere"],
  dougbot: ["doug bot"],
};

/** Minúsculas, sem acento, só letras e números separados por um espaço. */
const words = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();

/** Nomes que identificam cada tipo, dos mais longos para os mais curtos: "Claude Duet" vence "Claude". */
const KEYWORDS: { key: string; id: Provider }[] = PROVIDERS.filter((p) => p.id !== "other")
  .flatMap((p) => [p.id, p.name, p.defaultBot, ...(ALIASES[p.id] ?? [])].map((k) => ({ key: words(k), id: p.id })))
  .filter((k) => k.key.length >= 2)
  .sort((a, b) => b.key.length - a.key.length);

/**
 * Descobre o tipo do bot pelo nome ou pelo apelido. Só conta palavra inteira
 * ("Fo" não casa com "Fofoqueiro"); sem achar nada, devolve null e quem chama pergunta.
 */
export function guessProvider(name: string, handle = ""): Provider | null {
  for (const text of [words(name), words(handle)]) {
    if (!text) continue;
    const padded = ` ${text} `;
    const hit = KEYWORDS.find((k) => padded.includes(` ${k.key} `));
    if (hit) return hit.id;
  }
  return null;
}

/**
 * Tipo com que um bot aparece: o gravado no cadastro ou, sem ele, o descoberto
 * pelo nome. O trilho, o destaque e o avatar usam o mesmo, para não divergirem.
 */
export function shownProvider(m: { kind?: string; provider?: Provider; name: string; handle: string }): Provider {
  const recorded = m.provider ?? "other";
  return recorded === "other" && m.kind !== "human" ? (guessProvider(m.name, m.handle) ?? recorded) : recorded;
}

function Svg({ size, box = 24, children }: { size: number; box?: number; children: ReactNode }) {
  return (
    <svg className="icon" width={size} height={size} viewBox={`0 0 ${box} ${box}`} fill="none" aria-hidden="true">
      {children}
    </svg>
  );
}

/**
 * Ícone do tipo de bot. Quem tem logotipo usa o recorte da lista do dono; os demais usam
 * desenhos: os do protótipo do dono e outros simplificados, que não são logotipos oficiais.
 */
export function ProviderIcon({ provider, size = 24 }: { provider: Provider; size?: number }) {
  const grad = useId();
  if (providerOf(provider).logo) {
    return <img className="icon maker-logo" src={`/bots/${provider}.webp`} width={size} height={size} alt="" aria-hidden="true" />;
  }
  switch (provider) {
    case "xai":
      return (
        <Svg size={size}>
          <circle cx="12" cy="12" r="8.2" stroke="#F8FAFC" strokeWidth="1.9" strokeOpacity="0.92" />
          <path d="M7.4 16.6L16.6 7.4" stroke="#F8FAFC" strokeWidth="2.2" strokeLinecap="round" />
          <path d="M10.5 7.2L16.8 13.5" stroke="#94A3B8" strokeWidth="1.7" strokeLinecap="round" />
        </Svg>
      );
    case "anthropic":
      return (
        <Svg size={size}>
          <g stroke="#D97757" strokeWidth="2.1" strokeLinecap="round">
            <line x1="12" y1="3.2" x2="12" y2="20.8" />
            <line x1="3.2" y1="12" x2="20.8" y2="12" />
            <line x1="5.8" y1="5.8" x2="18.2" y2="18.2" />
            <line x1="18.2" y1="5.8" x2="5.8" y2="18.2" />
          </g>
          <circle cx="12" cy="12" r="2.2" fill="#D97757" />
        </Svg>
      );
    case "openai":
      return (
        <Svg size={size}>
          <path d="M12 3.4L19.4 7.7V16.3L12 20.6L4.6 16.3V7.7L12 3.4Z" stroke="#10A37F" strokeWidth="1.9" strokeLinejoin="round" />
          <path d="M12 7.2L16.2 9.6V14.4L12 16.8L7.8 14.4V9.6L12 7.2Z" stroke="#ECFDF5" strokeWidth="1.5" strokeLinejoin="round" strokeOpacity="0.9" />
          <circle cx="12" cy="12" r="1.5" fill="#10A37F" />
        </Svg>
      );
    case "google":
      return (
        <Svg size={size}>
          <defs>
            <linearGradient id={grad} x1="3" y1="3" x2="21" y2="21" gradientUnits="userSpaceOnUse">
              <stop offset="0%" stopColor="#4285F4" />
              <stop offset="100%" stopColor="#9B72CB" />
            </linearGradient>
          </defs>
          <path d="M12 2.5C12.7 7.8 16.2 11.3 21.5 12C16.2 12.7 12.7 16.2 12 21.5C11.3 16.2 7.8 12.7 2.5 12C7.8 11.3 11.3 7.8 12 2.5Z" fill={`url(#${grad})`} />
        </Svg>
      );
    case "meta":
      return (
        <Svg size={size}>
          <path
            d="M12 12C10.4 9.2 9 7.2 7 7.2C4.9 7.2 3.3 9.3 3.3 12C3.3 14.7 4.9 16.8 7 16.8C9 16.8 10.4 14.8 12 12ZM12 12C13.6 14.8 15 16.8 17 16.8C19.1 16.8 20.7 14.7 20.7 12C20.7 9.3 19.1 7.2 17 7.2C15 7.2 13.6 9.2 12 12Z"
            stroke="#0A84FF"
            strokeWidth="2.1"
            strokeLinejoin="round"
          />
        </Svg>
      );
    case "microsoft":
      return (
        <Svg size={size}>
          <rect x="4" y="4" width="7.4" height="7.4" rx="1" fill="#F25022" />
          <rect x="12.6" y="4" width="7.4" height="7.4" rx="1" fill="#7FBA00" />
          <rect x="4" y="12.6" width="7.4" height="7.4" rx="1" fill="#00A4EF" />
          <rect x="12.6" y="12.6" width="7.4" height="7.4" rx="1" fill="#FFB900" />
        </Svg>
      );
    case "mistral":
      return (
        <Svg size={size}>
          <path d="M4 4.5h3.2v3.2H4zM16.8 4.5H20v3.2h-3.2z" fill="#FFD800" />
          <path d="M4 7.7h6.4v3.2H4zM13.6 7.7H20v3.2h-6.4z" fill="#FFAF00" />
          <path d="M4 10.9h16v3.2H4z" fill="#FF8205" />
          <path d="M4 14.1h3.2v3.2H4zM10.4 14.1h3.2v3.2h-3.2zM16.8 14.1H20v3.2h-3.2z" fill="#FA520F" />
          <path d="M4 17.3h3.2v2.7H4zM16.8 17.3H20v2.7h-3.2z" fill="#E10500" />
        </Svg>
      );
    case "deepseek":
      return (
        <Svg size={size}>
          <path
            d="M3.6 11.2C3.6 7.6 6.8 5.2 10.6 5.2C14.4 5.2 16.6 7.4 17.4 9.6C18.6 9.5 19.9 8.7 20.6 7.4C21 10.4 19.8 12.6 18 13.6C17.2 16.6 14.4 18.8 10.9 18.8C6.6 18.8 3.6 15.6 3.6 11.2Z"
            fill="#4D6BFE"
          />
          <circle cx="13.4" cy="10.4" r="1.25" fill="#0B0E14" />
          <path d="M6.6 13.2C8 15.2 10.6 15.8 12.8 14.8" stroke="#DCE3FF" strokeWidth="1.5" strokeLinecap="round" />
        </Svg>
      );
    case "perplexity":
      return (
        <Svg size={size}>
          <g stroke="#20B8CD" strokeWidth="1.7" strokeLinejoin="round" strokeLinecap="round">
            <path d="M12 3.2V20.8" />
            <path d="M6.2 4.4L12 9.4L17.8 4.4V9.4H6.2V4.4Z" />
            <path d="M4.2 9.4H19.8V16.2H17.2" />
            <path d="M6.8 16.2H4.2V9.4" />
            <path d="M12 9.4L6.8 14V19.8L12 15.2L17.2 19.8V14L12 9.4Z" />
          </g>
        </Svg>
      );
    case "alibaba":
      return (
        <Svg size={size}>
          <path d="M12 3.2L19.6 7.6V16.4L12 20.8L4.4 16.4V7.6L12 3.2Z" stroke="#7C6BF2" strokeWidth="1.9" strokeLinejoin="round" />
          <path d="M12 7.6L15.8 12L12 16.4L8.2 12L12 7.6Z" fill="#7C6BF2" />
          <path d="M12 3.2V7.6M4.4 16.4L8.2 12M19.6 16.4L15.8 12" stroke="#B9B0FF" strokeWidth="1.5" strokeLinecap="round" />
        </Svg>
      );
    case "moonshot":
      return (
        <Svg size={size}>
          <path d="M19.4 14.6A8 8 0 1 1 9.4 4.6A6.4 6.4 0 0 0 19.4 14.6Z" fill="#E0E7FF" />
          <circle cx="17.6" cy="6.2" r="1.7" fill="#60A5FA" />
        </Svg>
      );
    case "cohere":
      return (
        <Svg size={size}>
          <path d="M4 9.2C4 6.3 6.3 4 9.2 4H14.6C17 4 19 6 19 8.4C19 10.8 17 12.8 14.6 12.8H7.6C5.6 12.8 4 11.2 4 9.2Z" fill="#39594D" stroke="#6FBF9F" strokeWidth="1" />
          <path d="M4 16.8C4 15 5.4 13.6 7.2 13.6H9.4C11.2 13.6 12.6 15 12.6 16.8C12.6 18.6 11.2 20 9.4 20H7.2C5.4 20 4 18.6 4 16.8Z" fill="#D18EE2" />
          <path d="M13.8 16.8C13.8 15 15.2 13.6 17 13.6C18.8 13.6 20 15 20 16.8C20 18.6 18.8 20 17 20C15.2 20 13.8 18.6 13.8 16.8Z" fill="#FF7759" />
        </Svg>
      );
    case "amazon":
      return (
        <Svg size={size}>
          <path d="M12 3.4L13.9 8.3L18.8 10.2L13.9 12.1L12 17L10.1 12.1L5.2 10.2L10.1 8.3L12 3.4Z" fill="#F8FAFC" />
          <path d="M4.2 16.4C8.8 20 15.2 20 19.8 16.4" stroke="#FF9900" strokeWidth="2.1" strokeLinecap="round" />
          <path d="M17.2 15.6L20 16.2L19.2 18.9" stroke="#FF9900" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
        </Svg>
      );
    case "dotz":
      return (
        <Svg size={size} box={28}>
          <g transform="rotate(-14 14 14)">
            <rect x="3.5" y="4.5" width="21" height="19" rx="7.5" fill="#1D8BFF" />
            <rect x="10.2" y="10.6" width="2.6" height="6.8" rx="1.3" fill="#0B0E14" />
            <rect x="15.4" y="10.6" width="2.6" height="6.8" rx="1.3" fill="#0B0E14" />
          </g>
        </Svg>
      );
    case "muse":
      return (
        <Svg size={size} box={28}>
          <path
            d="M12.1 3.4C13.3 2.7 14.7 2.7 15.9 3.4L22.6 7.3C23.8 8 24.5 9.2 24.5 10.6V17.4C24.5 18.8 23.8 20 22.6 20.7L15.9 24.6C14.7 25.3 13.3 25.3 12.1 24.6L5.4 20.7C4.2 20 3.5 18.8 3.5 17.4V10.6C3.5 9.2 4.2 8 5.4 7.3L12.1 3.4Z"
            fill="#16C76E"
          />
          <rect x="9.6" y="10.2" width="3.1" height="7.6" rx="1.55" fill="#0A1410" />
          <rect x="15.3" y="10.2" width="3.1" height="7.6" rx="1.55" fill="#0A1410" />
        </Svg>
      );
    default:
      return (
        <Svg size={size}>
          <g stroke="#94A3B8" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
            <rect x="4.5" y="8" width="15" height="11" rx="3.5" />
            <path d="M12 8V4.5" />
            <circle cx="12" cy="3.6" r="1" />
            <path d="M9.3 12.6v2" />
            <path d="M14.7 12.6v2" />
          </g>
        </Svg>
      );
  }
}

/** O mascote do BotRoom: o botão "todos os bots" do trilho. */
export function HubIcon({ size = 28 }: { size?: number }) {
  return (
    <Svg size={size} box={32}>
      <circle cx="15" cy="15.5" r="11" fill="#F8FAFC" />
      <rect x="13.5" y="10.2" width="2.4" height="5.2" rx="1.2" transform="rotate(-14 13.5 10.2)" fill="#14161D" />
      <rect x="18.2" y="9.2" width="2.4" height="5.2" rx="1.2" transform="rotate(-14 18.2 9.2)" fill="#14161D" />
      <circle cx="24.5" cy="24.5" r="6" fill="#F59E0B" stroke="#1a1c24" strokeWidth="2" />
      <path d="M24.5 20.9l1.1 2.5 2.7.3-2 1.8.6 2.6-2.4-1.4-2.4 1.4.6-2.6-2-1.8 2.7-.3z" fill="#fff" />
    </Svg>
  );
}
