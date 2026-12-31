/**
 * THE TREE, in numbers (docs/design/navigation.md): where each place's name stands, where its limb of light leaves the
 * trunk, and how a strand of light runs along it. The shader (light.ts) has the same sums for what moves; these say where
 * the names go and draw the still picture (still.ts). The server draws the same page from the same sums
 * (web-rs/crates/ui/src/shell/tree.rs), and `tree.json` beside it holds the two equal.
 *
 * Everything is a share of the ball: `x` of its half width, `y` of its half height, from its middle, down. So one layout
 * serves a round ball, the tall one of a phone and the wide one of a phone on its side.
 */
import { clamp, lerp as mix } from '@/lib/core/math';

/** The most places a tree has a limb for. */
export const MOST = 16;
/** Limbs without a name: they strike the glass. */
export const WILD = 7;
/** The share of a limb that is trunk. */
export const TRUNK = 0.3;

export type Point = [number, number];
/** A limb: its end, how far up (or down) the trunk it leaves, and how much it leans as it does. */
export type Limb = [x: number, y: number, fork: number, lean: number];

const { abs, sin, cos, min, max, sqrt, floor, ceil, exp } = Math;
export const smooth = (a: number, b: number, x: number): number => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};

// ── The names ───────────────────────────────────────────────────────────────────────────────────────────────────

/** How wide the heading face's letters are at the names' weight and spacing, from the space on: a letter's code less 45, in fiftieths of an em. */
const LETTERS = '66<HIUJ499BG5=5?K<HIIHIEJI66EGEDWLMONJHPO8ELGVORJRLKINKZIKJ:?:CH7FHFHG:HF66D6TFHHH=D;FDQDEB;6;A';

/** Arabic's narrow letters and its wide ones; and the marks of Hindi, which stand on the letter before them. */
const NARROW = /[\u0621-\u0625\u0627\u0629\u062f-\u0632\u0648\u0649]/;
const BROAD = /[\u0633-\u0636]/;
const MARK = /[\u064b-\u0670\u0900-\u0903\u093a-\u094f]/;

/**
 * How wide a word is, in ems, near enough. A letter this face has not got is about 0.58, one of China or Japan 1. A script
 * that joins its letters is set in whatever the reader's machine has: a little too wide here, and lib/planet asks the page.
 */
export function wide(word: string): number {
  let sum = 0;
  let last = '';
  for (const letter of word) {
    const code = letter.codePointAt(0)!;
    if (code >= 0x0590 && code < 0x0e00)
      sum += MARK.test(letter) ? 0.13 : NARROW.test(letter) ? 0.38 : BROAD.test(letter) ? 0.85 : 0.56;
    else sum += code >= 0x2e80 ? 1 : code >= 32 && code < 127 ? (LETTERS.charCodeAt(code - 32) - 45) / 50 : 0.58;
    last = letter;
  }
  // An Arabic word ends in a long stroke.
  return /[\u0626-\u064a]/.test(last) && !NARROW.test(last) ? sum + 0.35 : sum;
}

/** How far from the ball's middle the names reach, up and down. */
export const HALF = 0.81;
/** The type a name is set in, before it is scaled: the largest it gets, so that it is never scaled up. */
export const TYPE = { column: 0.108, crown: 0.176 };

/** A row of the desktop's list: a place with the width of its word, or the room between two groups (0.42) or a group's own name (0.8). */
export interface Row {
  room: number;
  wide?: number;
}
export interface Stand {
  /** The row: its middle and its height, which no hand moves. */
  y: number;
  high: number;
  /** The name: the middle of the word's height, where it begins (a column) or its middle (a crown), and its type. */
  at: Point;
  size: number;
  /** Where its light is. */
  knot: Point;
}

/** The middle of the light in the desktop's ball: at the window's edge, where the trunk runs up and down. */
const CORE: Point = [0.03, 0];
/** How wide half the glass is so far up or down. */
const glass = (y: number) => sqrt(1 - min(0.98, abs(y)) ** 2);
/** Where a name of the column begins: they stand in a bow, as far from the trunk as the light throws there. */
const bow = (y: number) => 0.06 + 0.28 * glass(y);

/** A fisheye held at `hand`: the point under the hand stays, the ends stay, and between them all is drawn toward the ends. */
function lens(y: number, hand: number): number {
  const way = y < hand ? -1 : 1;
  const whole = HALF - way * hand;
  if (whole <= 0) return y;
  const d = abs(y - hand) / whole;
  return hand + (way * whole * 1.55 * d) / (0.55 * d + 1);
}

/** The desktop's names, one under the other. `here` and `held` are counted among the rows. */
export function column(rows: readonly Row[], here: number | null, held: number | null = null): Stand[] {
  const rooms = rows.map(({ room, wide }, i) =>
    here === null || wide === undefined ? room : room + (i === here ? 0.93 : 0.18 * exp(-((i - here) ** 2) / 1.2)),
  );
  const whole = rooms.reduce((sum, room) => sum + room, 0);
  let top = -HALF;
  const ends = rooms.map((room): Point => {
    const from = top;
    top += (room / whole) * 2 * HALF;
    return [from, top];
  });
  const hand = held === null ? null : (ends[held]![0] + ends[held]![1]) / 2;
  return ends.map(([a, b], i) => {
    const [from, to] = hand === null ? [a, b] : [lens(a, hand), lens(b, hand)];
    const y = (from + to) / 2;
    const row = { y: (a + b) / 2, high: b - a };
    const x = bow(row.y);
    const word = rows[i]!.wide;
    if (word === undefined) return { ...row, at: [x, y], size: min(0.034, b - a), knot: [x, y] };
    const big = i === held ? 0.108 : i === here ? 0.1 : 0.082;
    // A name never leaves the glass: a long one is written smaller. The place on screen is set bolder, and so wider.
    const room = ((i === held ? 1 : 0.94) * glass(abs(row.y) + 0.05) - x) / (i === here ? 1.06 : 1);
    const size = min((to - from) * 0.86, big * (0.84 + 0.16 * sqrt(1 - y * y)), room / word);
    return { ...row, at: [x, y], size, knot: [x - 0.057, y + 0.004] };
  });
}

/** The middle of the light in the phone's open ball. */
const HEART: Point = [0, 0.02];

/** The phone's names, in two columns either side of the trunk, each under its light. They are read left, right, left, right. */
export function crown(words: readonly number[], here: number | null): Stand[] {
  const step = 1.58 / (words.length - 0.1);
  return words.map((word, i) => {
    const side = i % 2 ? 1 : -1;
    const y = -0.79 + step * (i + 0.45);
    // How far the glass is from the middle, as high as its light and its name reach.
    const x = 0.27 + 0.235 * glass(abs(y) + 0.07);
    // The name is lower than its light, and has to be inside the glass at its feet.
    const [near, far] = [0.05, 0.95 * sqrt(1 - min(0.98, max(abs(y) + 0.07, y + 0.125)) ** 2)];
    const size = min(i === here ? 0.15 : 0.132, (far - near) / word);
    const half = (word * size) / 2;
    // Nearer the trunk where the glass closes in on it.
    const under = clamp(x, near + half, max(near + half, far - half));
    return { y: y + 0.02, high: step * 1.92, at: [side * under, y + 0.055], size, knot: [side * x, y - 0.03] };
  });
}

/** The ends of the limbs in the small ball: the whole tree, fanned out even. Each is on the side it has in the open one. */
export function seed(many: number): Point[] {
  const up = ceil(many / 2);
  return Array.from({ length: many }, (_, i) => {
    const side = i % 2 ? 1 : -1;
    const down = many - i - 1;
    const a =
      i < up
        ? (ceil(i / 2) * 1.18) / max(1, ceil((up - 1) / 2))
        : ((floor(down / 2) + 0.5) * 1.06) / max(1, ceil((many - up) / 2));
    const far = i < up ? 0.8 - 0.09 * (ceil(i / 2) % 2) : 0.8 - 0.1 * (i % 3 === 0 ? 1 : 0);
    return [side * sin(a) * far, (i < up ? -1 : 1) * cos(a) * far];
  });
}

/** What the stylesheet is given of it (globe-nav.css, site-shell.css). A crown's `--x` is from the start of its half of the ball. */
export function standStyle(shape: 'column' | 'crown', stand: Stand, i: number): Record<`--${string}`, string> {
  const { y, high, at, size } = stand;
  const x = at[0] + (shape === 'column' || i % 2 ? 0 : 1);
  return {
    '--y': y.toFixed(4),
    '--h': high.toFixed(4),
    '--x': x.toFixed(4),
    '--s': (size / TYPE[shape]).toFixed(4),
  };
}

// ── The limbs ───────────────────────────────────────────────────────────────────────────────────────────────────

export type Shape = 'column' | 'crown' | 'seed';
/** How a limb leaves the trunk in each: no lower than `low`, at this share of its height, leaning so much. */
const GROWTH: Record<Shape, { low: number; share: number; lean: number; wild: [number, number] }> = {
  column: { low: 0.05, share: 0.78, lean: 0.02, wild: [0.5, 0.05] },
  crown: { low: 0.11, share: 0.7, lean: 0.12, wild: [0.5, 0.1] },
  seed: { low: 0.1, share: 0.42, lean: 0.12, wild: [0.4, 0.1] },
};
export const coreOf = (shape: Shape): Point => (shape === 'column' ? CORE : shape === 'crown' ? HEART : [0, 0]);

export function limbTo(core: Point, [x, y]: Point, i: number, low: number, share: number, lean: number): Limb {
  const dy = y - core[1];
  const way = dy < 0 ? -1 : 1;
  const fork = way * max(min(abs(dy), low), abs(dy) * (share + 0.05 * sin(i * 2.4)));
  return [x, y, fork, clamp((x - core[0]) * lean, -0.12, 0.12) * (dy < 0 ? 1 : 1.9) * way];
}

/** Which of the page's four inks the limb of a place has: they follow each other from the top of the tree to its foot. */
export const toneOf = (i: number, many: number): number => Math.min(3, Math.floor((i * 4) / many));

/** Where the wild ones strike, by angle: on the glass. */
const WILDS: Record<Shape, readonly number[]> = {
  column: [-1.48, -0.62, -0.2, 0.12, 0.5, 0.9, 1.48],
  crown: [-1.77, -1.53, -1.21, 1.87, 1.62, 1.37, 1.06],
  seed: [-3.01, -0.13, 2.74, 0.4, -1.57, 2.27, 0.88],
};

/** Every limb of a tree: the places', then the wild ones. */
export function limbs(shape: Shape, knots: readonly Point[]): Limb[] {
  const core = coreOf(shape);
  const { low, share, lean, wild } = GROWTH[shape];
  return [
    ...knots.map((knot, i) => limbTo(core, knot, i, low, share, lean)),
    ...WILDS[shape].map((a, i) => limbTo(core, [cos(a) * 0.975, sin(a) * 0.975], i, 0.12, ...wild)),
  ];
}

// ── A strand, as it is at the first moment ──────────────────────────────────────────────────────────────────────

export const hash = (n: number): number => {
  const x = sin(n * 127.1) * 43758.5453;
  return x - floor(x);
};

/** Light does not leave the glass. */
const hold = (x: number, y: number): Point => {
  const k = min(1, 0.982 / (sqrt(x * x + y * y) + 1e-4));
  return [x * k, y * k];
};

/** One point of a limb without its weave, the way it goes there, and how much of its length lies behind. */
export function along([ox, oy]: Point, [kx, ky, fork, lean]: Limb, t: number): { p: Point; way: Point; far: number } {
  const [fx, fy] = [ox + lean, oy + fork];
  if (t < TRUNK) {
    const u = t / TRUNK;
    return { p: [mix(ox, fx, u), mix(oy, fy, u)], way: [lean + (kx - ox) * 0.02, fork], far: abs(fork) * u };
  }
  const u = (t - TRUNK) / (1 - TRUNK);
  const v = 1 - u;
  const [ax, ay, bx, by] = [fx + (kx - fx) * 0.1, fy + (ky - fy) * 0.72, mix(kx, fx, 0.55), ky];
  const curve = (a: number, b: number, c: number, d: number) =>
    v * v * v * a + 3 * v * v * u * b + 3 * v * u * u * c + u * u * u * d;
  const slope = (a: number, b: number, c: number, d: number) => v * v * (b - a) + 2 * v * u * (c - b) + u * u * (d - c);
  return {
    p: [curve(fx, ax, bx, kx), curve(fy, ay, by, ky)],
    way: [slope(fx, ax, bx, kx), slope(fy, ay, by, ky)],
    far: abs(fork) + (abs(kx - fx) + abs(ky - fy)) * u,
  };
}

export interface Strand {
  phase: number;
  freq: number;
  amp: number;
  /** How far it jumps. */
  wild: number;
  fat: number;
}
/** The strands of one limb. A still picture has the first two: the last is restless and jumps. */
export const STRANDS: readonly Strand[] = [
  { phase: 0, freq: 9.5, amp: 0.02, wild: 0, fat: 1 },
  { phase: 2.1, freq: 9.5, amp: 0.024, wild: 0, fat: 0.8 },
  { phase: 4.2, freq: 12.5, amp: 0.028, wild: 0, fat: 0.55 },
  { phase: 1.3, freq: 6, amp: 0.02, wild: 0.11, fat: 0.36 },
];

export function strand(core: Point, limb: Limb, i: number, s: Strand, t: number, weave: number): Point {
  const { p, way, far } = along(core, limb, t);
  const n = sqrt(way[0] ** 2 + way[1] ** 2) + 1e-5;
  const a = s.amp * weave * smooth(0, 0.1, t) * smooth(1, 0.86, t) * mix(1.25, 0.62, smooth(0.1, 0.7, t));
  const off = a * (sin(far * s.freq + s.phase) + 0.42 * sin(far * s.freq * 2.3 + s.phase * 3.1));
  const sway = 0.024 * weave * smooth(TRUNK, 0.6, t) * smooth(1, 0.7, t);
  return hold(
    p[0] - (way[1] / n) * off + sway * sin(far * 7 + i * 2.4),
    p[1] + (way[0] / n) * off + sway * cos(far * 6 + i * 1.7),
  );
}

/** A twig leaves limb `limb` at `from`, to one side, and curls. */
export interface Twig {
  limb: number;
  from: number;
  turn: number;
  long: number;
  curl: number;
}
/** A place's limb has four, a wild one two. */
export const twigsOf = (i: number, wild: boolean): Twig[] =>
  Array.from({ length: wild ? 2 : 4 }, (_, n) => ({
    limb: i,
    from: 0.36 + 0.12 * n + 0.06 * hash(i * 3.3 + n),
    turn: (n % 2 ? 1 : -1) * (0.5 + 0.5 * hash(i + n * 7.7)),
    long: 0.07 + 0.1 * hash(i * 1.7 + n * 3.1),
    curl: (hash(i * 5.1 + n) - 0.5) * 1.6,
  }));

export function twig(core: Point, limb: Limb, { limb: i, from, turn, long, curl }: Twig, s: number): Point {
  const { p, way } = along(core, limb, from);
  const n = sqrt(way[0] ** 2 + way[1] ** 2) + 1e-5;
  const a = turn + curl * s + 0.12 * sin(i + from * 20);
  const [x, y] = [way[0] / n, way[1] / n];
  return hold(p[0] + (x * cos(a) - y * sin(a)) * long * s, p[1] + (x * sin(a) + y * cos(a)) * long * s);
}
