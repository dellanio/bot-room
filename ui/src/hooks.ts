import { api } from "./api";
import { useCallback, useEffect, useState } from "react";

/** Arrumação da tela: quatro colunas, inspetor em gaveta, ou tudo em gavetas. */
export type Layout = "wide" | "mid" | "narrow";

const WIDE = "(min-width: 1280px)";
const MID = "(min-width: 1024px)";

function read(): Layout {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return "wide";
  if (window.matchMedia(WIDE).matches) return "wide";
  return window.matchMedia(MID).matches ? "mid" : "narrow";
}

export function useLayout(): Layout {
  const [layout, setLayout] = useState<Layout>(read);
  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const queries = [window.matchMedia(WIDE), window.matchMedia(MID)];
    const update = () => setLayout(read());
    queries.forEach((q) => q.addEventListener("change", update));
    update();
    return () => queries.forEach((q) => q.removeEventListener("change", update));
  }, []);
  return layout;
}

/** Liga/desliga lembrado no navegador ("on" | "off"). */
export function useStored(key: string, initial: boolean): [boolean, (v: boolean) => void] {
  const [value, setValue] = useState<boolean>(() => {
    const raw = localStorage.getItem(key);
    return raw === null ? initial : raw === "on";
  });
  const set = useCallback(
    (v: boolean) => {
      localStorage.setItem(key, v ? "on" : "off");
      setValue(v);
    },
    [key],
  );
  return [value, set];
}

const ADDRESS_KEY = "botroom.address";

/**
 * Endereço pelo qual os bots alcançam o servidor (o nome na rede Tailscale, quando há).
 * Enquanto o diagnóstico não responde, vale o endereço da própria página.
 */
export function useServerUrl(): string {
  const [url, setUrl] = useState(() => sessionStorage.getItem(ADDRESS_KEY) ?? location.origin);
  useEffect(() => {
    if (sessionStorage.getItem(ADDRESS_KEY)) return;
    let alive = true;
    api
      .diag()
      .then((d) => {
        const found = d.server?.public_url;
        if (!found) return;
        sessionStorage.setItem(ADDRESS_KEY, found);
        if (alive) setUrl(found);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, []);
  return url;
}

/** Copia um texto; em http fora de localhost não há `navigator.clipboard`, então cai no modo antigo. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.cssText = "position:fixed;opacity:0;pointer-events:none";
    document.body.append(area);
    area.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    area.remove();
    return ok;
  }
}
