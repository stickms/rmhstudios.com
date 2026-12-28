/**
 * Where the lines of text are. The detection model marks how likely each pixel is to be text ("differentiable
 * binarization"); this turns those marks into tilted boxes, as PaddleOCR's DBPostProcess does with OpenCV.
 */

/** A line of text: its middle, its length along the text, its height across it, and its tilt in radians. */
export interface TextBox {
  x: number;
  y: number;
  width: number;
  height: number;
  angle: number;
}

type Point = readonly [x: number, y: number];

/** The values the models were published with (`inference.yml`). */
const TEXT = 0.2;
const SURE = 0.4;
/** How far a box grows: the model marks the core of a line, not its full height. */
const GROW = 1.4;
/** A mark smaller than this, in pixels of the map, is a speck. */
const SPECK = 3;

/** The convex hull, by Andrew's method. Sorts `points`. */
function hull(points: Point[]): Point[] {
  points.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (ordered: readonly Point[]) => {
    const out: Point[] = [];
    for (const p of ordered) {
      while (out.length > 1) {
        const [ax, ay] = out[out.length - 2]!;
        const [bx, by] = out[out.length - 1]!;
        if ((bx - ax) * (p[1] - ay) - (by - ay) * (p[0] - ax) > 0) break;
        out.pop();
      }
      out.push(p);
    }
    out.pop();
    return out;
  };
  const whole = [...half(points), ...half([...points].reverse())];
  return whole.length ? whole : points.slice(0, 1);
}

/** The smallest box around `points`: one of its sides lies along a side of their hull. */
function smallestBox(points: Point[]): TextBox {
  const corners = hull(points);
  let best: TextBox | null = null;
  for (let i = 0; i < corners.length; i++) {
    const [ax, ay] = corners[i]!;
    const [bx, by] = corners[(i + 1) % corners.length]!;
    const angle = Math.atan2(by - ay, bx - ax);
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    let [left, right, top, bottom] = [Infinity, -Infinity, Infinity, -Infinity];
    for (const [x, y] of corners) {
      const u = x * cos + y * sin;
      const v = y * cos - x * sin;
      left = Math.min(left, u);
      right = Math.max(right, u);
      top = Math.min(top, v);
      bottom = Math.max(bottom, v);
    }
    const width = right - left;
    const height = bottom - top;
    if (best && width * height >= best.width * best.height) continue;
    const u = (left + right) / 2;
    const v = (top + bottom) / 2;
    best = { x: u * cos - v * sin, y: u * sin + v * cos, width, height, angle };
  }
  return upright(best!);
}

/** The same box with its tilt within 45 degrees of level. */
function upright(box: TextBox): TextBox {
  const turns = Math.round(box.angle / (Math.PI / 2));
  const angle = box.angle - turns * (Math.PI / 2);
  return turns % 2 ? { ...box, width: box.height, height: box.width, angle } : { ...box, angle };
}

/** How sure the model is, on average, inside `box`. */
function certainty(map: ArrayLike<number>, width: number, height: number, box: TextBox): number {
  const cos = Math.cos(box.angle);
  const sin = Math.sin(box.angle);
  const reachX = (Math.abs(cos) * box.width + Math.abs(sin) * box.height) / 2;
  const reachY = (Math.abs(sin) * box.width + Math.abs(cos) * box.height) / 2;
  let sum = 0;
  let count = 0;
  for (let y = Math.max(0, Math.floor(box.y - reachY)); y <= Math.min(height - 1, Math.ceil(box.y + reachY)); y++) {
    for (let x = Math.max(0, Math.floor(box.x - reachX)); x <= Math.min(width - 1, Math.ceil(box.x + reachX)); x++) {
      const dx = x - box.x;
      const dy = y - box.y;
      if (Math.abs(dx * cos + dy * sin) > box.width / 2 || Math.abs(dy * cos - dx * sin) > box.height / 2) continue;
      sum += map[y * width + x]!;
      count++;
    }
  }
  return count ? sum / count : 0;
}

/** The boxes in a map of `width` by `height` likelihoods, in the map's own pixels. */
export function findBoxes(map: ArrayLike<number>, width: number, height: number): TextBox[] {
  const seen = new Uint8Array(width * height);
  const boxes: TextBox[] = [];
  const queue: number[] = [];
  for (let start = 0; start < seen.length; start++) {
    if (seen[start] || !(map[start]! > TEXT)) continue;
    // Each row's first and last pixel are enough for the hull.
    const rows = new Map<number, [first: number, last: number]>();
    seen[start] = 1;
    queue.push(start);
    while (queue.length) {
      const at = queue.pop()!;
      const x = at % width;
      const y = (at - x) / width;
      const row = rows.get(y);
      if (!row) rows.set(y, [x, x]);
      else if (x < row[0]) row[0] = x;
      else if (x > row[1]) row[1] = x;
      for (let ny = Math.max(0, y - 1); ny <= Math.min(height - 1, y + 1); ny++) {
        for (let nx = Math.max(0, x - 1); nx <= Math.min(width - 1, x + 1); nx++) {
          const next = ny * width + nx;
          if (seen[next] || !(map[next]! > TEXT)) continue;
          seen[next] = 1;
          queue.push(next);
        }
      }
    }
    const points: Point[] = [];
    for (const [y, [first, last]] of rows) points.push([first, y], [last, y]);
    if (points.length < 4) continue;
    const box = smallestBox(points);
    if (Math.min(box.width, box.height) < SPECK || certainty(map, width, height, box) < SURE) continue;
    const grow = ((box.width * box.height) / (box.width + box.height)) * GROW;
    boxes.push({ ...box, width: box.width + grow, height: box.height + grow });
  }
  return boxes;
}
