/**
 * The r-core, drawn in tiles. One column per paper, longest first; a column is one tile per unit of resonance, and a
 * citation carried in from another field is a double-height tile (it counts twice), so weight shows in the shape, not
 * only in the colour. The cut (r, or h for raw citations) is a square of that many columns by that many units from the
 * baseline: the tiles inside it are the core. Pure; the page draws the tiles.
 */
export interface WaffleColumn {
  /** Resonant citations, carried or not (`live`); a carried one counts for two units. */
  live: number;
  /** How many of the live citations came from another field. */
  carried: number;
}

export interface WaffleTile {
  col: number;
  /** Units from the baseline to the tile's lower edge. */
  y: number;
  /** One unit, or two for a carried citation. */
  h: 1 | 2;
  carried: boolean;
  inside: boolean;
}

export interface Waffle {
  cols: number;
  /** The tallest column, in units. */
  rows: number;
  tiles: WaffleTile[];
  cut: number;
}

/** The resonance waffle of a body of work: `columns` sorted by score (live plus carried), highest first. */
export function resonanceWaffle(columns: readonly WaffleColumn[], r: number): Waffle {
  const tiles: WaffleTile[] = [];
  let rows = 0;
  columns.forEach((c, col) => {
    const carried = Math.min(c.carried, c.live);
    const singles = c.live - carried;
    let y = 0;
    for (let k = 0; k < singles; k++) tiles.push({ col, y: y++, h: 1, carried: false, inside: col < r && y - 1 < r });
    for (let k = 0; k < carried; k++) {
      tiles.push({ col, y, h: 2, carried: true, inside: col < r && y < r });
      y += 2;
    }
    rows = Math.max(rows, y);
  });
  return { cols: columns.length, rows, tiles, cut: r };
}

/** The raw-citation waffle: one tile per citation, `counts` highest first, the cut `h`. */
export function citationWaffle(counts: readonly number[], h: number): Waffle {
  const tiles: WaffleTile[] = [];
  let rows = 0;
  counts.forEach((n, col) => {
    for (let y = 0; y < n; y++) tiles.push({ col, y, h: 1, carried: false, inside: col < h && y < h });
    rows = Math.max(rows, n);
  });
  return { cols: counts.length, rows, tiles, cut: h };
}

/**
 * What it would take to raise r by one: how many more papers would need a resonance of at least `r + 1`.
 * `scores` are the paper scores in any order.
 */
export function papersToRaise(scores: readonly number[], r: number): { next: number; need: number } {
  const next = r + 1;
  const have = scores.filter((s) => s >= next).length;
  return { next, need: Math.max(1, next - have) };
}
