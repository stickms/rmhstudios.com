import type { Point } from './geometry';
import { num } from './operators';

/** A smooth path through what a pointer drew: curves that meet half way between its points. Used for the screen (SVG) too. */
export function strokePath(points: readonly Point[], svg: boolean): string {
  const at = (p: Point) => `${num(p.x)} ${num(p.y)}`;
  const say = (op: string, ...p: Point[]) => (svg ? `${op.toUpperCase()}${p.map(at).join(' ')}` : `${p.map(at).join(' ')} ${op}`);
  const first = points[0];
  if (!first) return '';
  const out = [say('m', first)];
  if (points.length <= 2) return [...out, say('l', points[1] ?? first)].join(' ');
  const between = (a: Point, b: Point, share: number) => ({ x: a.x + (b.x - a.x) * share, y: a.y + (b.y - a.y) * share });
  let from = first;
  for (let i = 1; i < points.length; i++) {
    const turn = points[i]!;
    const to = i === points.length - 1 ? turn : between(turn, points[i + 1]!, 0.5);
    out.push(say('c', between(from, turn, 2 / 3), between(to, turn, 2 / 3), to));
    from = to;
  }
  return out.join(' ');
}
