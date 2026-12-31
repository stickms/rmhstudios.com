import type { Client } from "./harness";

/** What differs from run to run, by name: socket ids, room codes, times and the seed. */
export function tidy(clients: Record<string, Client>, extra: unknown = null): unknown {
  // Node's connection-state recovery adds an offset after what was sent; no event here sends a bare text.
  const sent = (e: unknown[]) => (typeof e[1] === "string" ? [e[0]] : e.slice(0, 2));
  let text = JSON.stringify({
    heard: Object.fromEntries(Object.entries(clients).map(([n, c]) => [n, c.heard.map(sent)])),
    extra,
  });
  for (const [name, c] of Object.entries(clients)) if (c.socket.id) text = text.replaceAll(c.socket.id, `sid-${name}`);
  // Those of sockets that have closed.
  text = text.replace(/"(?:[\w-]{16}|[\w-]{20})"(?!:)/g, '"sid-gone"');
  const codes = new Map<string, string>();
  text = text.replace(/"(code|roomId)":"([A-Z2-9]{6})"/g, (all, key, code) => {
    if (!codes.has(code)) codes.set(code, `CODE${codes.size}`);
    return `"${key}":"${codes.get(code)}"`;
  });
  text = text.replace(/"(ts|startsAt|seed|countdownStartedAt|raceStartedAt)":\d+/g, '"$1":0');
  return JSON.parse(text);
}
