import { initialLive, reduce } from "./live";
import type { Message } from "./types";

const msg = (id: number, room_id: number, text = "oi"): Message => ({
  id,
  room_id,
  author: { id: 1, handle: "dono", name: "Dono", kind: "human", avatar_url: null },
  text,
  audience: "all",
  reply_to: null,
  depth: 0,
  created_at: 1,
});

describe("reduce", () => {
  it("põe a mensagem nova no fim da sala certa", () => {
    let s = reduce(initialLive, { type: "history", room_id: 1, messages: [msg(1, 1), msg(2, 1)] });
    s = reduce(s, { type: "message", room_id: 1, message: msg(3, 1, "nova") });
    s = reduce(s, { type: "message", room_id: 2, message: msg(4, 2) });
    expect(s.messages[1].map((m) => m.id)).toEqual([1, 2, 3]);
    expect(s.messages[2].map((m) => m.id)).toEqual([4]);
  });

  it("não duplica mensagem com id repetido", () => {
    let s = reduce(initialLive, { type: "message", room_id: 1, message: msg(1, 1) });
    s = reduce(s, { type: "message", room_id: 1, message: msg(1, 1) });
    expect(s.messages[1]).toHaveLength(1);
  });

  it("histórico recarregado mantém mensagens ao vivo mais novas", () => {
    let s = reduce(initialLive, { type: "message", room_id: 1, message: msg(5, 1) });
    s = reduce(s, { type: "history", room_id: 1, messages: [msg(3, 1), msg(4, 1)] });
    expect(s.messages[1].map((m) => m.id)).toEqual([3, 4, 5]);
  });

  it("mensagens mais antigas entram no começo", () => {
    let s = reduce(initialLive, { type: "history", room_id: 1, messages: [msg(10, 1)] });
    s = reduce(s, { type: "older", room_id: 1, messages: [msg(8, 1), msg(9, 1)] });
    expect(s.messages[1].map((m) => m.id)).toEqual([8, 9, 10]);
  });

  it("avisos e mudanças de estado pedem recarga só do que mudou", () => {
    let s = reduce(initialLive, { type: "member_status", member_id: 7 });
    expect(s.membersVersion).toBe(1);
    expect(s.roomsVersion).toBe(0);
    s = reduce(s, { type: "room_updated", room_id: 1 });
    expect(s.roomsVersion).toBe(1);
    s = reduce(s, { type: "notice", room_id: 1, code: "chain_too_deep", text: "Cadeia interrompida", at: 5 });
    expect(s.notices).toEqual([{ room_id: 1, code: "chain_too_deep", text: "Cadeia interrompida", at: 5, after: 0 }]);
  });

  it("controla o estado da conexão", () => {
    let s = reduce(initialLive, { type: "connected" });
    expect(s.connected).toBe(true);
    s = reduce(s, { type: "disconnected" });
    expect(s.connected).toBe(false);
  });
});
