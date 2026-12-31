/**
 * The tree as it stands at the first moment, as one SVG: what is seen before the light is there (light.ts goes on from this
 * picture), and all there is where the light cannot be. The server sends the same (web-rs/crates/ui/src/shell/still.rs).
 *
 * A line that glows is one path drawn a few times, wide and faint, then thin and hot. Its widths are set by the stylesheet
 * (`--w`, globe-nav.css), in shares of the thread, and a ball that is taller than wide does not stretch them: `vector-effect`,
 * on the path itself, since what a `use` repeats is not reached by a stylesheet's rule everywhere. A light is a line of no
 * length with round ends, for the same reason. The glass and the fire in the middle are the stylesheet's.
 */
import {
  MOST,
  STRANDS,
  coreOf,
  limbs,
  strand,
  toneOf,
  twig,
  twigsOf,
  type Limb,
  type Point,
  type Shape,
  type Strand,
} from './tree';

/** Whole numbers, from the ball's middle to its edge in 500: finer than a pixel of most, and half the bytes of the page. */
const n = (x: number) => Math.floor(x * 500 + 0.5);
/** Two numbers of a path need no space between them where the second has a sign. */
const join = (numbers: readonly number[]) => numbers.join(' ').replaceAll(' -', '-');

/** A smooth curve through some points, each from the one before. */
function curve(points: readonly Point[]): string {
  let last = [n(points[0]![0]), n(points[0]![1])];
  let out = `M${join(last)}`;
  for (let i = 0; i + 1 < points.length; i++) {
    const [a, b, c, d] = [
      points[Math.max(0, i - 1)]!,
      points[i]!,
      points[i + 1]!,
      points[Math.min(points.length - 1, i + 2)]!,
    ];
    const to = [
      b[0] + (c[0] - a[0]) / 6,
      b[1] + (c[1] - a[1]) / 6,
      c[0] - (d[0] - b[0]) / 6,
      c[1] - (d[1] - b[1]) / 6,
      c[0],
      c[1],
    ].map(n);
    out += `c${join(to.map((v, k) => v - last[k % 2]!))}`;
    last = to.slice(4);
  }
  return out;
}
const dot = ([x, y]: Point) => `M${join([n(x), n(y)])}h0`;

/** A stroke: its ink, how wide (in threads), how much of it. */
type Stroke = readonly [ink: string, wide: number, share: number];
/** Paths by ink, each group drawn with every one of its strokes. */
class Lines {
  private kept = new Map<string, string[]>();
  add(key: string, path: string): void {
    const paths = this.kept.get(key);
    if (paths) paths.push(path);
    else this.kept.set(key, [path]);
  }
  draw(name: string, flat: boolean, strokes: (key: string) => readonly Stroke[]): string {
    return [...this.kept]
      .map(([key, paths], i) => {
        const id = `${name}${i}`;
        return strokes(key)
          .map(([ink, wide, share], k) => {
            const look = `stroke="var(--p-${ink})" stroke-opacity="${share}" style="--w:${wide}"`;
            return k
              ? `<use href="#${id}" ${look}/>`
              : `<g ${look}><path id="${id}"${flat ? ' vector-effect="non-scaling-stroke"' : ''} d="${paths.join('')}"/></g>`;
          })
          .join('');
      })
      .join('');
  }
}

/**
 * Every light but those of the names is a wild one's: smaller, and fainter. The great tree (../great/layout.ts) brings its own
 * limbs, and its boughs as lines.
 */
export function still(
  shape: Shape | 'great',
  knots: readonly Point[],
  here: number | null,
  own?: {
    limbs: readonly (Limb | undefined)[];
    boughs: readonly { of: number; line: readonly Point[] }[];
  },
): string {
  const core: Point = shape === 'great' ? [0, 0] : coreOf(shape);
  const small = shape === 'seed';
  const all = shape === 'great' ? own!.limbs : limbs(shape, knots);
  const many = knots.length;
  const weave = small ? 0.55 : 1;
  const steps = small ? 4 : 7;
  const [glow, threads, twigs, tips, lights, wilds] = [
    new Lines(),
    new Lines(),
    new Lines(),
    new Lines(),
    new Lines(),
    new Lines(),
  ];
  all.forEach((limb, i) => {
    if (!limb) return;
    const wild = i >= many;
    const id = wild && !own ? MOST + i - many : i;
    const tone = wild ? ((i - many) % 2 ? 0 : 1) : toneOf(i, many);
    // The one of the page on screen is a group of its own, brighter.
    const key = `${wild ? 'w' : i === here && !small ? 'h' : 'g'}${tone + 1}`;
    const line = (s: Strand, count: number) =>
      curve(Array.from({ length: count + 1 }, (_, k) => strand(core, limb, id, s, (k / count) * 0.985, weave)));
    glow.add(key, line({ ...STRANDS[0]!, amp: 0 }, 4));
    for (const s of STRANDS.slice(0, small ? 1 : 2)) threads.add(key, line(s, steps));
    if (!small && !wild)
      for (const t of twigsOf(id, wild)) {
        const [a, b, c] = [0, 0.5, 1].map((s) => twig(core, limb, t, s)) as [Point, Point, Point];
        twigs.add(key, curve([a, b, c]));
        tips.add(key, dot(c));
      }
    (wild ? wilds : lights).add(key, dot([limb[0], limb[1]]));
  });
  for (const { of, line } of own?.boughs ?? []) {
    const key = `g${toneOf(of, many) + 1}`;
    twigs.add(key, curve(line));
    tips.add(key, dot(line.at(-1)!));
  }
  const ink = (key: string) => `g${key[1]}`;
  const power = (key: string) => (key[0] === 'w' ? 0.5 : key[0] === 'h' ? 1.35 : 1);
  const share = (key: string, v: number) => Math.round(Math.min(1, v * power(key)) * 100) / 100;
  const parts = [
    glow.draw(`${shape}-a`, !small, (k) => [
      [ink(k), 34, share(k, 0.07)],
      [ink(k), 20, share(k, 0.13)],
      [ink(k), 10, share(k, 0.25)],
    ]),
    twigs.draw(`${shape}-b`, !small, (k) => [[ink(k), 1, share(k, 0.5)]]),
    tips.draw(`${shape}-c`, !small, (k) => [
      [ink(k), 4.4, share(k, 0.35)],
      ['hot', 1.8, share(k, 0.7)],
    ]),
    threads.draw(`${shape}-d`, !small, (k) => [
      [ink(k), 6, share(k, 0.2)],
      [ink(k), 3.2, share(k, 0.45)],
      ['hot', small ? 2.2 : 1.9, share(k, small ? 1 : 0.8)],
    ]),
    // A flower: its light, its skin with the night inside it, its white heart.
    lights.draw(`${shape}-e`, !small, (k) => [
      [ink(k), small ? 27 : 24, share(k, 0.14)],
      [ink(k), small ? 20 : 17, share(k, 0.28)],
      [ink(k), small ? 14.5 : 12.8, share(k, 0.75)],
      ['deep', small ? 11.5 : 10.8, share(k, 0.5)],
      ['hot', small ? 7 : 5.2, 1],
    ]),
    wilds.draw(`${shape}-f`, !small, (k) => [
      [ink(k), 9, share(k, 0.5)],
      ['hot', 2.6, share(k, 1)],
    ]),
  ];
  const flat = shape === 'seed' ? '' : ' preserveAspectRatio="none"';
  return `<svg data-shape="${shape}" viewBox="-500 -500 1000 1000"${flat}>${parts.join('')}</svg>`;
}
