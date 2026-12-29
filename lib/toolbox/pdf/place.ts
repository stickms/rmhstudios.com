/** Where things put on a page are, and how a drag or a key changes that. */
import { LEADING, type Item, type TextItem } from './edits';
import { boundsOf, cornersOf, inside, type Point, type Rect } from './geometry';
import type { Frame } from './lines';

/** The turn a page is shown at, clockwise. */
export type Turn = 0 | 90 | 180 | 270;

/** From a place on the page as it is shown to one on the page as the file has it, both from the top left. */
export function fromShown(p: Point, turn: Turn, { width, height }: Pick<Frame, 'width' | 'height'>): Point {
  if (turn === 90) return { x: p.y, y: height - p.x };
  if (turn === 180) return { x: width - p.x, y: height - p.y };
  if (turn === 270) return { x: width - p.y, y: p.x };
  return p;
}
/** The angle of something that is level on the page as it is shown. */
export const levelOn = (turn: Turn): number => (turn === 0 ? 0 : (-turn * Math.PI) / 180);

/** How wide a text's lines are, in points along them. */
export type WidthOf = (item: TextItem) => number;

/** Above its line and below it, text takes up about this much, in ems. */
const ABOVE = 0.92;
const BELOW = 0.26;

/** The corners of the box around something, from its own top left. */
export function outlineOf(item: Item, widthOf: WidthOf): Point[] {
  if (item.kind === 'ink') {
    const box = boundsOf(item.strokes.flat());
    const pad = item.width / 2;
    return cornersOf({ x: box.x - pad, y: box.y - pad, width: box.width + 2 * pad, height: box.height + 2 * pad });
  }
  if (item.kind !== 'text') return cornersOf(item, item.angle);
  const width = Math.max(widthOf(item), item.size * 0.3);
  const lines = item.text.split('\n').length;
  const [cos, sin] = [Math.cos(item.angle), Math.sin(item.angle)];
  const at = (x: number, y: number): Point => ({ x: item.x + x * cos - y * sin, y: item.y + x * sin + y * cos });
  const from = item.rtl ? -width : 0;
  const [top, bottom] = [-ABOVE * item.size, (BELOW + (lines - 1) * LEADING) * item.size];
  return [at(from, top), at(from + width, top), at(from + width, bottom), at(from, bottom)];
}

const SMALLEST = 4;

/** `item` with the bottom right corner of its box pulled to `to`. Text, pictures and drawings with a shape keep theirs. */
export function resized(item: Item, to: Point, widthOf: WidthOf): Item {
  const [corner, , far] = outlineOf(item, widthOf) as [Point, Point, Point, Point];
  const angle = item.kind === 'ink' ? 0 : item.angle;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const local = (p: Point) => ({ x: (p.x - corner.x) * cos + (p.y - corner.y) * sin, y: (p.y - corner.y) * cos - (p.x - corner.x) * sin });
  const old = local(far);
  const next = local(to);
  if (item.kind === 'erase' || (item.kind === 'ink' && item.shape === 'box')) {
    const width = Math.max(SMALLEST, next.x);
    const height = Math.max(SMALLEST, next.y);
    if (item.kind === 'erase') return placedFrom(item, corner, width, height);
    return stretched(item, corner, width / (old.x || 1), height / (old.y || 1));
  }
  const least = SMALLEST / Math.max(old.x, old.y, 1);
  const k = Math.max(least, (next.x * old.x + next.y * old.y) / (old.x ** 2 + old.y ** 2 || 1));
  if (item.kind === 'ink') return stretched(item, corner, k, k);
  if (item.kind === 'picture') return placedFrom(item, corner, item.width * k, item.height * k);
  const size = Math.round(Math.max(3, Math.min(400, item.size * k)) * 10) / 10;
  // The top left corner stays where it is, so the line under the letters moves down as they grow.
  const grow = size / item.size;
  const start = local(item);
  const [x, y] = [start.x * grow, start.y * grow];
  return { ...item, size, x: corner.x + x * cos - y * sin, y: corner.y + x * sin + y * cos };
}

function placedFrom<T extends Rect & { angle: number }>(item: T, corner: Point, width: number, height: number): T {
  const [cos, sin] = [Math.cos(item.angle), Math.sin(item.angle)];
  const middle = { x: corner.x + (width * cos - height * sin) / 2, y: corner.y + (width * sin + height * cos) / 2 };
  return { ...item, x: middle.x - width / 2, y: middle.y - height / 2, width, height };
}

const stretched = <T extends Item & { kind: 'ink' }>(item: T, from: Point, kx: number, ky: number): T => ({
  ...item,
  strokes: item.strokes.map((s) => s.map((p) => ({ x: from.x + (p.x - from.x) * kx, y: from.y + (p.y - from.y) * ky }))),
});

/** How far a point is from the four-cornered shape around something. 0 inside. */
export function distanceTo(p: Point, corners: readonly Point[]): number {
  if (inside(p, corners)) return 0;
  return Math.min(
    ...corners.map((a, i) => {
      const b = corners[(i + 1) % corners.length]!;
      const [dx, dy] = [b.x - a.x, b.y - a.y];
      const t = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / (dx * dx + dy * dy || 1)));
      return Math.hypot(p.x - a.x - t * dx, p.y - a.y - t * dy);
    }),
  );
}

/** The one of `shapes` under `p`, or the nearest within `reach`. The last drawn is on top. */
export function nearest<T>(p: Point, shapes: readonly T[], cornersFor: (shape: T) => readonly Point[], reach: number): T | null {
  let best: T | null = null;
  let least = reach;
  for (const shape of shapes) {
    const far = distanceTo(p, cornersFor(shape));
    if (far <= least) [best, least] = [shape, far];
  }
  return best;
}
