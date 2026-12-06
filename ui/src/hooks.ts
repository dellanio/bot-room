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
