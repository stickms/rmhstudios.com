/**
 * RMHHomes: the stair profile of a price (client-safe, pure). The listing's price over time as a staircase: it holds
 * its level until a change, then steps. The first level is the price before the earliest change.
 */
export interface StairChange {
  changedAt: string;
  oldPrice: number;
  newPrice: number;
}

export interface StairStep {
  at: number;
  price: number;
}

export interface Stair {
  steps: StairStep[];
  min: number;
  max: number;
  start: number;
  end: number;
}

/** The steps, oldest first, from `startedAt` (when it was listed) to `now`. Null when the price never changed. */
export function buildStair(changes: readonly StairChange[], startedAt: number, now: number): Stair | null {
  if (changes.length === 0) return null;
  const sorted = [...changes].sort((a, b) => Date.parse(a.changedAt) - Date.parse(b.changedAt));
  const first = sorted[0] as StairChange;
  const steps: StairStep[] = [{ at: Math.min(startedAt, Date.parse(first.changedAt)), price: first.oldPrice }];
  for (const c of sorted) steps.push({ at: Date.parse(c.changedAt), price: c.newPrice });
  const prices = steps.map((s) => s.price);
  return {
    steps,
    min: Math.min(...prices),
    max: Math.max(...prices),
    start: (steps[0] as StairStep).at,
    end: Math.max(now, (steps[steps.length - 1] as StairStep).at),
  };
}

/** The SVG path of the staircase in a `w` by `h` box (price up is up). A flat price draws mid-height. */
export function stairPath(stair: Stair, w: number, h: number, pad = 6): string {
  const span = Math.max(1, stair.end - stair.start);
  const range = stair.max - stair.min;
  const x = (at: number) => pad + ((at - stair.start) / span) * (w - pad * 2);
  const y = (p: number) => (range === 0 ? h / 2 : pad + (1 - (p - stair.min) / range) * (h - pad * 2));
  let d = '';
  stair.steps.forEach((s, i) => {
    const px = x(s.at);
    const py = y(s.price);
    if (i === 0) d += `M${px.toFixed(1)} ${py.toFixed(1)}`;
    else d += `V${py.toFixed(1)}`.replace('V', `H${px.toFixed(1)}V`);
  });
  d += `H${(w - pad).toFixed(1)}`;
  return d;
}
