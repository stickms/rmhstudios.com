/**
 * Cutting a page raster into horizontal strips for the vision model. Pure: it works on a per-row ink count (how
 * many dark pixels each pixel row has), so it runs anywhere and tests without a canvas. A cut falls in the middle of
 * a blank band, between two systems of music, so no staff line is sliced; a page with no usable gap is cut evenly.
 */
import { MAX_STRIPS } from './import-schema';

export interface StripRange {
  y0: number;
  y1: number;
}

/** A row is blank when it has at most this fraction of its width inked (scanner noise, paper grain). */
const BLANK_FRACTION = 0.004;

/** Target strip height as a fraction of page height for the first pass; the pass widens until it fits `MAX_STRIPS`. */
export function cutStrips(
  ink: readonly number[],
  width: number,
  opts: { target?: number; max?: number; minStrip?: number } = {},
): StripRange[] {
  const h = ink.length;
  const max = Math.min(opts.max ?? MAX_STRIPS, MAX_STRIPS);
  if (h === 0) return [];
  const blank = ink.map((n) => n <= width * BLANK_FRACTION);

  // Content bounds: drop the blank margins so strips do not carry empty paper.
  let top = 0;
  while (top < h && blank[top]) top++;
  let bottom = h;
  while (bottom > top && blank[bottom - 1]) bottom--;
  if (top >= bottom) return [{ y0: 0, y1: h }];

  // The blank bands inside the content, as centre rows with their length.
  const gaps: { at: number; len: number }[] = [];
  for (let y = top; y < bottom;) {
    if (!blank[y]) {
      y++;
      continue;
    }
    let e = y;
    while (e < bottom && blank[e]) e++;
    gaps.push({ at: Math.round((y + e) / 2), len: e - y });
    y = e;
  }

  const content = bottom - top;
  // Strips are never shorter than `minStrip` rows (a short image is one strip, not four slivers).
  let target = Math.max(opts.minStrip ?? 200, Math.round(content * (opts.target ?? 0.25)));
  // Widen the target until the strips fit the cap (a page is never sent as more than `max` strips).
  for (;;) {
    const cuts = pickCuts(gaps, top, bottom, target);
    if (cuts.length + 1 <= max) return toRanges(cuts, top, bottom);
    target = Math.round(target * 1.4);
  }
}

/** Greedy: walk down the page, and when a strip would pass the target cut at the widest gap near it. */
function pickCuts(gaps: { at: number; len: number }[], top: number, bottom: number, target: number): number[] {
  const cuts: number[] = [];
  let start = top;
  while (bottom - start > target * 1.4) {
    const lo = start + target * 0.6;
    const hi = start + target * 1.4;
    const near = gaps.filter((g) => g.at > lo && g.at < hi);
    const best = near.sort((a, b) => b.len - a.len)[0];
    const cut = best ? best.at : Math.round(start + target);
    cuts.push(cut);
    start = cut;
  }
  return cuts;
}

function toRanges(cuts: number[], top: number, bottom: number): StripRange[] {
  const edges = [top, ...cuts, bottom];
  return edges.slice(0, -1).map((y0, i) => ({ y0, y1: edges[i + 1]! }));
}
