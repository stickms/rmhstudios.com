/**
 * RMHHomes: the floor plan of a rent split (client-safe, pure). A squarified treemap: each room is a rectangle whose
 * area is its share of the rent, packed into a box so the rooms stay close to square. Rects are fractions of the box.
 */
export interface TreeRect {
  index: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The worst aspect ratio of a row of `areas` laid along a side of length `side`. */
function worst(areas: readonly number[], side: number): number {
  const sum = areas.reduce((a, b) => a + b, 0);
  if (sum === 0 || side === 0) return Infinity;
  const max = Math.max(...areas);
  const min = Math.min(...areas);
  const s2 = side * side;
  return Math.max((s2 * max) / (sum * sum), (sum * sum) / (s2 * min));
}

/**
 * Lay `values` (non-negative) into a `width` by `height` box (as fractions, so pass the box's aspect through them).
 * Zero values get an empty rect. The rects tile the box exactly, in the order of the largest first.
 */
export function squarify(values: readonly number[], width = 1, height = 1): TreeRect[] {
  const total = values.reduce((a, b) => a + Math.max(0, b), 0);
  const out: TreeRect[] = values.map((_, index) => ({ index, x: 0, y: 0, w: 0, h: 0 }));
  if (total <= 0 || width <= 0 || height <= 0) return out;
  const order = values
    .map((v, index) => ({ index, area: (Math.max(0, v) / total) * width * height }))
    .filter((v) => v.area > 0)
    .sort((a, b) => b.area - a.area);

  let x = 0;
  let y = 0;
  let w = width;
  let h = height;
  let row: typeof order = [];
  const place = () => {
    const sum = row.reduce((a, b) => a + b.area, 0);
    if (w >= h) {
      const rw = sum / h;
      let cy = y;
      for (const r of row) {
        const rh = r.area / rw;
        out[r.index] = { index: r.index, x, y: cy, w: rw, h: rh };
        cy += rh;
      }
      x += rw;
      w -= rw;
    } else {
      const rh = sum / w;
      let cx = x;
      for (const r of row) {
        const rw = r.area / rh;
        out[r.index] = { index: r.index, x: cx, y, w: rw, h: rh };
        cx += rw;
      }
      y += rh;
      h -= rh;
    }
    row = [];
  };

  for (const item of order) {
    const side = Math.min(w, h);
    const now = row.map((r) => r.area);
    if (row.length === 0 || worst([...now, item.area], side) <= worst(now, side)) row.push(item);
    else {
      place();
      row.push(item);
    }
  }
  if (row.length) place();
  return out.map((r) => ({ ...r, x: r.x / width, y: r.y / height, w: r.w / width, h: r.h / height }));
}
