/**
 * The authors' slopegraph: each author is one line from their h-index (left
 * axis) to their r-index (right axis). Several dozen authors share six or so
 * values, so both ends are spread: the right-hand labels by `nudgeLabels` (a
 * pass that keeps a minimum gap and pulls each label as little as it can from
 * its true height), the left-hand starts by `fanStarts` within each value's
 * band. Pure functions; the page draws them.
 */

/**
 * Place labels at (or as near as possible to) their wanted heights, in order,
 * at least `gap` apart, inside `[min, max]`. Input order is kept; the result
 * is the position per input.
 */
export function nudgeLabels(wanted: readonly number[], gapWanted: number, min: number, max: number): number[] {
  const n = wanted.length;
  if (n === 0) return [];
  // More labels than the room holds: close the gap rather than leave the bounds.
  const gap = n > 1 ? Math.min(gapWanted, (max - min) / (n - 1)) : gapWanted;
  const order = wanted.map((w, i) => ({ w, i })).sort((a, b) => a.w - b.w || a.i - b.i);
  const pos = order.map((o) => o.w);
  // Forward pass: push down anything too close to the one above.
  for (let k = 0; k < n; k++) {
    const lo = k === 0 ? min : (pos[k - 1] as number) + gap;
    if ((pos[k] as number) < lo) pos[k] = lo;
  }
  // If the stack overran the bottom, pull it back up from the end.
  for (let k = n - 1; k >= 0; k--) {
    const hi = k === n - 1 ? max : (pos[k + 1] as number) - gap;
    if ((pos[k] as number) > hi) pos[k] = hi;
  }
  // Centre each run of touching labels on the mean of what its members wanted.
  let k = 0;
  while (k < n) {
    let j = k;
    while (j + 1 < n && (pos[j + 1] as number) - (pos[j] as number) <= gap + 0.001) j++;
    if (j > k) {
      const wantedMean = order.slice(k, j + 1).reduce((s, o) => s + o.w, 0) / (j - k + 1);
      const span = (j - k) * gap;
      let top = wantedMean - span / 2;
      top = Math.max(min, Math.min(max - span, top));
      for (let m = k; m <= j; m++) pos[m] = top + (m - k) * gap;
    }
    k = j + 1;
  }
  const out = new Array<number>(n).fill(0);
  order.forEach((o, rank) => {
    out[o.i] = pos[rank] as number;
  });
  return out;
}

/**
 * Spread values that share a number around that number's height: `step` apart,
 * centred. The result is the height per input, in input order.
 */
export function fanStarts(values: readonly number[], heightOf: (value: number) => number, step: number): number[] {
  const groups = new Map<number, number[]>();
  values.forEach((v, i) => groups.set(v, [...(groups.get(v) ?? []), i]));
  const out = new Array<number>(values.length).fill(0);
  for (const [value, indices] of groups) {
    const base = heightOf(value);
    indices.forEach((idx, k) => {
      out[idx] = base + (k - (indices.length - 1) / 2) * step;
    });
  }
  return out;
}

/** The dash style of an author's line: solid when r beats h, dashed when it trails, dotted when equal. */
export function slopeStyle(h: number, r: number): 'up' | 'down' | 'level' {
  return r > h ? 'up' : r < h ? 'down' : 'level';
}
