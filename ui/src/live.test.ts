import { chainBlocked, chainDepth, initialLive, reduce } from "./live";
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
  it("esvazia e marca a mensagem que o autor retirou", () => {
    let s = reduce(initialLive, { type: "history", room_id: 1, messages: [msg(1, 1, "fica"), msg(2, 1, "sai")] });
    s = reduce(s, { type: "message_retracted", room_id: 1, message_id: 2 });
    expect(s.messages[1].map((m) => [m.text, m.retracted ?? false])).toEqual([["fica", false], ["", true]]);
    // retirada de mensagem que o painel não carregou não muda nada
    expect(reduce(s, { type: "message_retracted", room_id: 1, message_id: 9 })).toBe(s);
  });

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

describe("cadeia de respostas", () => {
  const by = (id: number, kind: "human" | "bot", depth: number): Message => ({
    ...msg(id, 1),
    author: { id: kind === "human" ? 1 : 5, handle: "x", name: "X", kind, avatar_url: null },
    depth,
  });
  const notice = (code: string, after: number) => ({ room_id: 1, code, text: "", at: 1, after });

  it("chainDepth é a profundidade da última mensagem", () => {
    expect(chainDepth([])).toBe(0);
    expect(chainDepth([by(1, "human", 0), by(2, "bot", 1), by(3, "bot", 2)])).toBe(2);
    expect(chainDepth([by(1, "bot", 2), by(2, "human", 0)])).toBe(0);
  });

  it("chainBlocked vale até o dono falar", () => {
    const upTo3 = [by(1, "human", 0), by(2, "bot", 1), by(3, "bot", 2)];
    expect(chainBlocked(upTo3, [notice("chain_too_deep", 3)])).toBe(true);
    expect(chainBlocked([...upTo3, by(4, "human", 0)], [notice("chain_too_deep", 3)])).toBe(false);
    expect(chainBlocked([...upTo3, by(4, "bot", 1)], [notice("chain_too_deep", 3)])).toBe(true);
    expect(chainBlocked(upTo3, [notice("rate_limited_room", 3)])).toBe(false);
    expect(chainBlocked(upTo3, [])).toBe(false);
  });
});
