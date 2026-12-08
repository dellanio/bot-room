import { createContext, useContext } from "react";
import type { LiveEvent, LiveState } from "./live";
import type { Member } from "./types";

export interface AppCtx {
  live: LiveState;
  dispatch: React.Dispatch<LiveEvent>;
  me: Member;
  /** A sessão caiu: volta para a tela de entrada. */
  onAuthLost: () => void;
  /** O dono mudou algo em si mesmo (a foto): a tela passa a usar os dados novos. */
  onMeChanged?: (me: Member) => void;
}

export const AppContext = createContext<AppCtx | null>(null);

export function useApp(): AppCtx {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp fora do AppContext");
  return ctx;
}
