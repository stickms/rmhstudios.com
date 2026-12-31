/** What the comparisons share: dice, a clock that is only moved by hand, and bytes as text. */

/** mulberry32. */
export function dice(seed: number) {
  let s = seed | 0;
  const next = () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const upTo = (n: number) => Math.floor(next() * n);
  return {
    next,
    upTo,
    pick: <T>(list: readonly T[]): T => list[upTo(list.length)]!,
    odds: (chance: number) => next() < chance,
    /** Milliseconds, in 64ths, so that a time is short to write and exact. */
    ms: (a: number, b: number) => Math.round((a + (b - a) * next()) * 64) / 64,
    bytes: (n: number) => Uint8Array.from({ length: n }, () => upTo(256)),
  };
}
export type Dice = ReturnType<typeof dice>;

export const b64 = (b: Uint8Array | ArrayBuffer) =>
  Buffer.from(b instanceof ArrayBuffer ? new Uint8Array(b) : b).toString('base64');

const real = {
  setTimeout: globalThis.setTimeout,
  clearTimeout: globalThis.clearTimeout,
  setInterval: globalThis.setInterval,
  clearInterval: globalThis.clearInterval,
  setImmediate: globalThis.setImmediate,
  now: performance.now.bind(performance),
  date: Date.now,
};

/** Lets every promise that can go on do so. */
export const settle = () => new Promise<void>((done) => real.setImmediate(done));

interface Due<A> {
  at: number;
  seq: number;
  run: () => void | Promise<void>;
  actor?: A;
  every?: number;
  off?: boolean;
}

/** Timers go before what else happens at that moment, as whoever holds the machines wakes them first. */
const before = <A>(a: Due<A>, b: Due<A>) =>
  a.at !== b.at ? a.at < b.at : !a.actor !== !b.actor ? !!a.actor : a.seq < b.seq;

/** What the wall clock is ahead of the other one. */
export const WALL = 1_760_000_000_000;

/**
 * One clock for all: the timers of the code under test, which belong to whoever acts when they are set, and what the
 * world itself has planned.
 */
export class World<A> {
  now = 1000;
  actor: A | undefined;
  private seq = 0;
  private due: Due<A>[] = [];

  private put(d: Omit<Due<A>, 'seq'>): Due<A> {
    const one = { ...d, seq: this.seq++ };
    this.due.push(one);
    return one;
  }

  /** The world's own: `run` steps an actor itself. */
  plan(after: number, run: () => void | Promise<void>): void {
    this.put({ at: this.now + after, run });
  }

  install(): void {
    const timer =
      (every: boolean) =>
      (fn: () => void, ms = 0) =>
        this.put({ at: this.now + ms, run: fn, actor: this.actor, every: every ? ms : undefined });
    const off = (t: unknown) => {
      if (t && typeof t === 'object') (t as Due<A>).off = true;
    };
    Object.assign(globalThis, {
      setTimeout: timer(false),
      setInterval: timer(true),
      clearTimeout: off,
      clearInterval: off,
    });
    performance.now = () => this.now;
    Date.now = () => Math.floor(this.now + WALL);
  }

  static restore(): void {
    const { setTimeout, clearTimeout, setInterval, clearInterval } = real;
    Object.assign(globalThis, { setTimeout, clearTimeout, setInterval, clearInterval });
    performance.now = real.now;
    Date.now = real.date;
  }

  async runUntil(end: number): Promise<void> {
    for (;;) {
      let first: Due<A> | undefined;
      this.due = this.due.filter((d) => !d.off);
      for (const d of this.due) if (!first || before(d, first)) first = d;
      if (!first || first.at > end) break;
      const due = first;
      this.due.splice(this.due.indexOf(due), 1);
      this.now = Math.max(this.now, due.at);
      this.actor = due.actor;
      if (due.every !== undefined) {
        due.at = this.now + due.every;
        due.seq = this.seq++;
        this.due.push(due);
      }
      await due.run();
      await settle();
    }
    this.now = end;
  }
}

/** A value with something wrong in it, or something else that is still right. */
export function spoil(d: Dice, value: unknown): unknown {
  if (d.odds(0.15) || value === null || typeof value !== 'object')
    return d.pick<unknown>([
      null,
      0,
      -1,
      1.5,
      1e9,
      '',
      'x',
      'x'.repeat(300),
      true,
      false,
      [],
      {},
      '\u0007',
      'ABC234',
      1e300,
    ]);
  if (Array.isArray(value)) {
    if (value.length === 0 || d.odds(0.2)) return [...value, ...value, ...value, 1];
    const at = d.upTo(value.length);
    return value.map((v, i) => (i === at ? spoil(d, v) : v));
  }
  const keys = Object.keys(value);
  if (keys.length === 0 || d.odds(0.1)) return { ...value, extra: { a: [1, 'b'] } };
  const key = d.pick(keys);
  const { [key]: had, ...rest } = value as Record<string, unknown>;
  return d.odds(0.3) ? rest : { ...rest, [key]: spoil(d, had) };
}

const bits = new DataView(new ArrayBuffer(8));

/** The two languages write very small and very large numbers in different ways, so those are given as bits. */
export function tiny(v: unknown): unknown {
  if (typeof v === 'number' && v !== 0 && (Math.abs(v) < 1e-4 || Math.abs(v) >= 9e15)) {
    bits.setFloat64(0, v);
    return ['tiny', bits.getUint32(0), bits.getUint32(4)];
  }
  if (Array.isArray(v)) return v.map(tiny);
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, one]) => [k, tiny(one)]));
  return v;
}
