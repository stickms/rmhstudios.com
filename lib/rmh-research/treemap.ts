/**
 * Squarified treemap (Bruls, Huizing and van Wijk, 2000): the layout behind the fields map. Each value becomes a
 * rectangle whose area is its share of the box, laid out in rows along the shorter side so the plots stay as close
 * to square as the numbers allow. Pure and dependency-free; the page draws the rectangles.
 */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The worst aspect ratio in a row of `areas` laid along a side of length `side`. */
function worst(areas: readonly number[], side: number): number {
  const sum = areas.reduce((a, b) => a + b, 0);
  const s2 = side * side;
  let w = 0;
  for (const a of areas) w = Math.max(w, (s2 * a) / (sum * sum), (sum * sum) / (s2 * a));
  return w;
}

/**
 * One rectangle per value, in the input order, tiling `box` exactly. A value of zero (or less) still gets a sliver
 * a thousandth of the total, so nothing disappears from the map.
 */
export function squarify(values: readonly number[], box: Rect): Rect[] {
  const n = values.length;
  const out: Rect[] = Array.from({ length: n }, () => ({ x: box.x, y: box.y, w: 0, h: 0 }));
  if (n === 0 || box.w <= 0 || box.h <= 0) return out;
  const raw = values.map((v) => (v > 0 ? v : 0));
  const floor = (raw.reduce((a, b) => a + b, 0) || 1) / 1000;
  const vals = raw.map((v) => Math.max(v, floor));
  const total = vals.reduce((a, b) => a + b, 0);
  const scale = (box.w * box.h) / total;
  const order = vals.map((_, i) => i).sort((a, b) => (vals[b] as number) - (vals[a] as number) || a - b);
  let { x, y, w, h } = box;
  let i = 0;
  while (i < n) {
    const side = Math.min(w, h);
    const row = [order[i] as number];
    const areas = [(vals[order[i] as number] as number) * scale];
    let score = worst(areas, side);
    let j = i + 1;
    while (j < n) {
      const a = (vals[order[j] as number] as number) * scale;
      const next = worst([...areas, a], side);
      if (next > score) break;
      areas.push(a);
      row.push(order[j] as number);
      score = next;
      j++;
    }
    const sum = areas.reduce((p, q) => p + q, 0);
    if (w >= h) {
      const rw = sum / h;
      let cy = y;
      row.forEach((idx, k) => {
        const ch = (areas[k] as number) / rw;
        out[idx] = { x, y: cy, w: rw, h: ch };
        cy += ch;
      });
      x += rw;
      w -= rw;
    } else {
      const rh = sum / w;
      let cx = x;
      row.forEach((idx, k) => {
        const cw = (areas[k] as number) / rh;
        out[idx] = { x: cx, y, w: cw, h: rh };
        cx += cw;
      });
      y += rh;
      h -= rh;
    }
    i = j;
  }
  return out;
}

/** A nested layout: groups tile the box by their total, then each group's items tile the group's box less `inset`. */
export function nestedTreemap(groups: readonly { values: readonly number[] }[], box: Rect, inset: { top: number; side: number }): { group: Rect; items: Rect[] }[] {
  const outer = squarify(groups.map((g) => g.values.reduce((a, b) => a + b, 0)), box);
  return groups.map((g, k) => {
    const r = outer[k] as Rect;
    const inner: Rect = { x: r.x + inset.side, y: r.y + inset.top, w: Math.max(0, r.w - 2 * inset.side), h: Math.max(0, r.h - inset.top - inset.side) };
    return { group: r, items: squarify(g.values, inner) };
  });
}
