/** The games of `web-rs/games/<id>/trace.ts` as `kit::trace` reads them. `traces.ts` says what for. */

export type Trace = (seed: number) => Generator<[act: unknown, state: unknown] | [start: unknown]>;

/** As `kit::trace` hashes a value: numbers as script writes them, keys in order, nothing that is undefined. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value === null || typeof value !== 'object') return JSON.stringify(value);
  const entries = Object.entries(value).filter(([, v]) => v !== undefined);
  entries.sort(([a], [b]) => (a < b ? -1 : 1));
  return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(',')}}`;
}

/** FNV-1a over UTF-8. */
function hash(text: string): number {
  let h = 0x811c9dc5;
  for (const byte of Buffer.from(text)) h = Math.imul(h ^ byte, 0x01000193);
  return h >>> 0;
}

/** One game on one line. */
export function line(trace: Trace, seed: number): string {
  const played = trace(seed);
  let state = (played.next().value as [unknown])[0];
  const start = canonical(state);
  const acts: string[] = [];
  for (const [act, after] of played as Generator<[unknown, unknown]>) {
    if (after) state = after;
    acts.push(`[${canonical(act)},${after ? hash(canonical(after)) : 0}]`);
  }
  return `{"seed":${seed},"start":${start},"acts":[${acts.join(',')}],"end":${canonical(state)}}\n`;
}

/** The games a crate keeps for its own tests. */
export const KEPT = 12;
