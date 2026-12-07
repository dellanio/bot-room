import { useEffect, useReducer, useRef } from "react";
import type { Message, Notice } from "./types";

export interface LiveState {
  messages: Record<number, Message[]>;
  notices: Notice[];
  connected: boolean;
  /** Contadores: quando mudam, quem depende deles busca os dados de novo. */
  membersVersion: number;
  roomsVersion: number;
  botsVersion: number;
}

export const initialLive: LiveState = {
  messages: {},
  notices: [],
  connected: false,
  membersVersion: 0,
  roomsVersion: 0,
  botsVersion: 0,
};

export type LiveEvent =
  | { type: "message"; room_id: number; message: Message }
  | { type: "history"; room_id: number; messages: Message[] }
  | { type: "older"; room_id: number; messages: Message[] }
  | { type: "message_retracted"; room_id: number; message_id: number }
  | { type: "notice"; room_id: number; code: string; text: string; at: number }
  | { type: "member_status"; member_id: number }
  | { type: "room_updated"; room_id: number }
  | { type: "bots_changed" }
  | { type: "resync" }
  | { type: "connected" }
  | { type: "disconnected" };

function merge(a: Message[], b: Message[]): Message[] {
  const byId = new Map<number, Message>();
  for (const m of a) byId.set(m.id, m);
  for (const m of b) byId.set(m.id, m);
  return [...byId.values()].sort((x, y) => x.id - y.id);
}

export function reduce(state: LiveState, ev: LiveEvent): LiveState {
  switch (ev.type) {
    case "message": {
      const current = state.messages[ev.room_id] ?? [];
      if (current.some((m) => m.id === ev.message.id)) return state;
      return { ...state, messages: { ...state.messages, [ev.room_id]: merge(current, [ev.message]) } };
    }
    case "message_retracted": {
      const current = state.messages[ev.room_id] ?? [];
      if (!current.some((m) => m.id === ev.message_id)) return state;
      const next = current.map((m) => (m.id === ev.message_id ? { ...m, text: "", retracted: true } : m));
      return { ...state, messages: { ...state.messages, [ev.room_id]: next } };
    }
    case "history":
    case "older":
      return {
        ...state,
        messages: { ...state.messages, [ev.room_id]: merge(state.messages[ev.room_id] ?? [], ev.messages) },
      };
    case "notice": {
      const list = state.messages[ev.room_id] ?? [];
      const after = list.length ? list[list.length - 1].id : 0;
      const notice: Notice = { room_id: ev.room_id, code: ev.code, text: ev.text, at: ev.at, after };
      return { ...state, notices: [...state.notices.slice(-49), notice] };
    }
    case "member_status":
      return { ...state, membersVersion: state.membersVersion + 1 };
    case "room_updated":
      return { ...state, roomsVersion: state.roomsVersion + 1, membersVersion: state.membersVersion + 1 };
    case "bots_changed":
      return { ...state, botsVersion: state.botsVersion + 1, membersVersion: state.membersVersion + 1 };
    case "resync":
      return {
        ...state,
        membersVersion: state.membersVersion + 1,
        roomsVersion: state.roomsVersion + 1,
        botsVersion: state.botsVersion + 1,
      };
    case "connected":
      return { ...state, connected: true };
    case "disconnected":
      return { ...state, connected: false };
  }
}

/** Quantas respostas de bot estão encadeadas agora: a profundidade da última mensagem. */
export function chainDepth(messages: Message[]): number {
  return messages.length ? messages[messages.length - 1].depth : 0;
}

/**
 * O servidor recusou um bot por causa do limite de respostas encadeadas e o
 * dono ainda não falou depois disso. Vem do aviso do servidor, não de uma
 * conta na tela: o limite vale por cadeia e pode haver mais de uma na sala.
 */
export function chainBlocked(messages: Message[], notices: Notice[]): boolean {
  let last = -1;
  for (const n of notices) if (n.code === "chain_too_deep" && n.after > last) last = n.after;
  if (last < 0) return false;
  return !messages.some((m) => m.author.kind === "human" && m.id > last);
}

const RETRY_MS = [1000, 2000, 5000, 10000];

/**
 * Liga o painel ao WebSocket do hub, com reconexão. `onReconnect` é chamado
 * quando a conexão volta, para o chamador recarregar o que perdeu.
 */
export function useLive(onReconnect?: () => void): [LiveState, React.Dispatch<LiveEvent>] {
  const [state, dispatch] = useReducer(reduce, initialLive);
  const reconnectRef = useRef(onReconnect);
  reconnectRef.current = onReconnect;

  useEffect(() => {
    let socket: WebSocket | null = null;
    let timer: number | undefined;
    let attempt = 0;
    let closed = false;
    let everConnected = false;

    const connect = () => {
      const proto = location.protocol === "https:" ? "wss:" : "ws:";
      socket = new WebSocket(`${proto}//${location.host}/ws`);
      socket.onopen = () => {
        attempt = 0;
        dispatch({ type: "connected" });
        if (everConnected) {
          dispatch({ type: "resync" });
          reconnectRef.current?.();
        }
        everConnected = true;
      };
      socket.onmessage = (e) => {
        try {
          const ev = JSON.parse(String(e.data)) as LiveEvent;
          if (ev.type === "resync") reconnectRef.current?.();
          dispatch(ev);
        } catch {
          // quadro que não é JSON: ignora
        }
      };
      socket.onclose = () => {
        dispatch({ type: "disconnected" });
        if (closed) return;
        timer = window.setTimeout(connect, RETRY_MS[Math.min(attempt, RETRY_MS.length - 1)]);
        attempt++;
      };
    };
    connect();
    return () => {
      closed = true;
      window.clearTimeout(timer);
      socket?.close();
    };
  }, []);

  return [state, dispatch];
}
