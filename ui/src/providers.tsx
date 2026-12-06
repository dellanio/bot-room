import { useId, type ReactNode } from "react";
import type { Provider } from "./types";

export interface ProviderInfo {
  id: Provider;
  name: string;
  /** Nome sugerido para um bot novo deste fabricante. */
  defaultBot: string;
  accent: string;
}

/** Fabricantes na ordem em que aparecem no trilho e no seletor. */
export const PROVIDERS: ProviderInfo[] = [
  { id: "xai", name: "xAI", defaultBot: "Grok", accent: "#E2E8F0" },
  { id: "anthropic", name: "Anthropic", defaultBot: "Claude", accent: "#D97757" },
  { id: "openai", name: "OpenAI", defaultBot: "Codex", accent: "#10A37F" },
  { id: "google", name: "Google", defaultBot: "Gemini", accent: "#4285F4" },
  { id: "dotz", name: "Dotz", defaultBot: "Dotz", accent: "#1D8BFF" },
  { id: "muse", name: "Muse", defaultBot: "Muse", accent: "#16C76E" },
  { id: "other", name: "Outros", defaultBot: "", accent: "#94A3B8" },
];

const OTHER = PROVIDERS[PROVIDERS.length - 1];

/** Dados do fabricante; valor ausente ou desconhecido vale como "Outros". */
export function providerOf(id: string | undefined | null): ProviderInfo {
  return PROVIDERS.find((p) => p.id === id) ?? OTHER;
}

function Svg({ size, box = 24, children }: { size: number; box?: number; children: ReactNode }) {
  return (
    <svg className="icon" width={size} height={size} viewBox={`0 0 ${box} ${box}`} fill="none" aria-hidden="true">
      {children}
    </svg>
  );
}

/** Ícone do fabricante, como desenhado no protótipo do dono. */
export function ProviderIcon({ provider, size = 24 }: { provider: Provider; size?: number }) {
  const grad = useId();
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
