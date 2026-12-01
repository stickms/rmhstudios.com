/** Time left until a moment, a stopwatch's display, and lap splits. All arithmetic is in milliseconds. */

export interface Remaining {
  /** Negative once the moment has passed. */
  totalMs: number;
  done: boolean;
  days: number;
  hours: number;
  minutes: number;
  seconds: number;
}

export function remaining(targetMs: number, nowMs: number): Remaining {
  const totalMs = targetMs - nowMs;
  const abs = Math.abs(totalMs);
  const total = Math.floor(abs / 1000);
  return {
    totalMs,
    done: totalMs <= 0,
    days: Math.floor(total / 86_400),
    hours: Math.floor((total % 86_400) / 3600),
    minutes: Math.floor((total % 3600) / 60),
    seconds: total % 60,
  };
}

/** `1:02:03.4`, `02:03.4` or `3.4` style: hours only when needed, tenths of a second always. */
export function formatStopwatch(ms: number): string {
  const tenths = Math.floor(Math.max(0, ms) / 100) % 10;
  const total = Math.floor(Math.max(0, ms) / 1000);
  const s = total % 60;
  const m = Math.floor(total / 60) % 60;
  const h = Math.floor(total / 3600);
  const two = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${two(m)}:${two(s)}.${tenths}` : `${two(m)}:${two(s)}.${tenths}`;
}

/** `mm:ss` or `h:mm:ss` of whole seconds, rounding up so a timer shows 00:01 until it truly ends. */
export function formatClock(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const s = total % 60;
  const m = Math.floor(total / 60) % 60;
  const h = Math.floor(total / 3600);
  const two = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`;
}

export interface Lap {
  number: number;
  /** Time since the previous lap. */
  split: number;
  /** Time since the start. */
  total: number;
}

/** Turn the stopwatch readings taken at each lap press into splits. */
export function lapsFrom(readings: readonly number[]): Lap[] {
  return readings.map((total, i) => ({ number: i + 1, split: total - (readings[i - 1] ?? 0), total }));
}

/** The index of the fastest and slowest lap, when there are at least three (so the labels mean something). */
export function extremeLaps(laps: readonly Lap[]): { fastest: number; slowest: number } | null {
  if (laps.length < 3) return null;
  let fastest = 0;
  let slowest = 0;
  laps.forEach((l, i) => {
    if (l.split < (laps[fastest] as Lap).split) fastest = i;
    if (l.split > (laps[slowest] as Lap).split) slowest = i;
  });
  return { fastest, slowest };
}

export const toMs = (hours: number, minutes: number, seconds: number): number => ((hours * 60 + minutes) * 60 + seconds) * 1000;
