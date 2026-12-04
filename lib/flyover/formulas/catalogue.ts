/**
 * The formulas in the margins (Sprint 16, 14; REF-F28, E14): twelve pure functions, the placement rule and the
 * sampler the plots are drawn from. Framework-free, so the family and its tests share it as it is.
 *
 * The reference's six forms are common mathematics, used here with our own parameters; the other six are ours and
 * are tied to the flyover itself (the bend the page is laid on, the reading lift, the keycap's press spring, a
 * Lissajous pair, a logistic cobweb and a rose). Each entry is `{ id, text, param, sample }`:
 *
 *  - `text` is set as text with Unicode maths characters (no italics, no images, no MathML), a `\n` starts a second line;
 *  - `param` is the one value the curve is driven by (`rate` is its speed in units per second of the ambient clock);
 *  - `sample(x, p)` is a scalar curve over `domain`, or a pair `[x, y]` for a parametric one (`x` is then the curve's
 *    own parameter over `domain`); `box` is the window the plot shows, in the curve's own units.
 */
import { BEND_SPAN, FOLD_DEG, FORMULA_OFFSET, FORMULA_STEP, PRESS_STIFFNESS, SHARPNESS } from '../constants';

export interface FormulaParam {
  /** The symbol the readout leads with (`φ`, `σ`, `k`…): never a word. */
  name: string;
  min: number;
  max: number;
  /** Units per second of the plot clock. */
  rate: number;
  /** Runs there and back between `min` and `max` instead of wrapping from `max` to `min`. */
  pingpong?: boolean;
}

export interface Formula {
  id: string;
  /** Upright, left to right in every locale; `\n` starts a second line. */
  text: string;
  param: FormulaParam;
  /** The sampled interval of `x` (or of the parametric curve's own parameter). */
  domain: readonly [number, number];
  /** The window the plot shows: x and y extents in the curve's units. */
  box: { x: readonly [number, number]; y: readonly [number, number] };
  /** Points the plot takes (≤ `MAX_POINTS`; a cobweb takes exactly its vertices). */
  points?: number;
  sample(x: number, p: number): number | [number, number];
}

const TAU = Math.PI * 2;
export const MAX_POINTS = 96;
/** The plot tile, CSS px (a 4 × 2 hairline grid over it). */
export const PLOT_W = 96;
export const PLOT_H = 40;
export const GRID_COLS = 4;
export const GRID_ROWS = 2;

/** The bend's curl, degrees, for the sheet's share `u` (0..1) of the span: `FOLD · (e^(S·u) − 1) / (e^S − 1)`. */
export function bendDeg(u: number, sharpness: number = SHARPNESS, fold: number = FOLD_DEG): number {
  const x = u < 0 ? 0 : u > 1 ? 1 : u;
  if (sharpness === 0) return fold * x;
  return (fold * Math.expm1(sharpness * x)) / Math.expm1(sharpness);
}

/** The reading lift's raised cosine: ½(1 + cos(πd/w)) inside |d| < w, 0 outside. */
export function liftAt(d: number, w: number): number {
  return Math.abs(d) >= w ? 0 : 0.5 * (1 + Math.cos((Math.PI * d) / w));
}

/** The cobweb's n-th vertex for the logistic map `x' = r·x·(1 − x)` from x₀: (x₀, 0), (x₀, f), (f, f), (f, f(f))… */
export function cobwebVertex(index: number, r: number, x0 = 0.2): [number, number] {
  let x = x0;
  if (index <= 0) return [x, 0];
  let k = index;
  // Vertex 1 is (x, f(x)); vertex 2 is (f(x), f(x)); each pair after that steps the map once.
  for (;;) {
    const fx = r * x * (1 - x);
    if (k === 1) return [x, fx];
    if (k === 2) return [fx, fx];
    x = fx;
    k -= 2;
  }
}

export const COBWEB_VERTICES = 41;
/** The spring of the keycap's press (`PRESS_STIFFNESS`), rad/s. */
const SPRING_OMEGA = Math.sqrt(PRESS_STIFFNESS);

export const FORMULAS: readonly Formula[] = [
  {
    id: 'damped-cosine',
    text: 'y = e^(−x) cos(ωx + φ)',
    param: { name: 'φ', min: 0, max: TAU, rate: 1.1 },
    domain: [0, 3],
    box: { x: [0, 3], y: [-1, 1] },
    sample: (x, p) => Math.exp(-x) * Math.cos(5 * x + p),
  },
  {
    id: 'sine',
    text: 'y = sin(2πx + φ)',
    param: { name: 'φ', min: 0, max: TAU, rate: 1.6 },
    domain: [0, 1],
    box: { x: [0, 1], y: [-1.1, 1.1] },
    sample: (x, p) => Math.sin(TAU * x + p),
  },
  {
    id: 'gaussian',
    text: 'y = e^(−(x−μ)²/σ²)',
    param: { name: 'μ', min: -2, max: 2, rate: 0.5, pingpong: true },
    domain: [-3, 3],
    box: { x: [-3, 3], y: [-0.1, 1.1] },
    sample: (x, p) => Math.exp(-(((x - p) / 0.9) ** 2)),
  },
  {
    id: 'sigmoid',
    text: 'σ(x) = 1 / (1 + e^(−kx))',
    param: { name: 'k', min: 0.5, max: 4, rate: 0.45, pingpong: true },
    domain: [-4, 4],
    box: { x: [-4, 4], y: [-0.1, 1.1] },
    sample: (x, p) => 1 / (1 + Math.exp(-p * x)),
  },
  {
    id: 'cubic',
    text: 'y = x³ − x · cos φ',
    param: { name: 'φ', min: 0, max: TAU, rate: 0.9 },
    domain: [-1.4, 1.4],
    box: { x: [-1.4, 1.4], y: [-1.6, 1.6] },
    sample: (x, p) => x * x * x - x * Math.cos(p),
  },
  {
    id: 'fourier',
    text: 'y = Σ sin((2k+1)x) / (2k+1)',
    param: { name: 'n', min: 1, max: 9, rate: 0.8, pingpong: true },
    domain: [0, TAU],
    box: { x: [0, TAU], y: [-1.3, 1.3] },
    sample: (x, p) => {
      // The last term fades in, so the parameter is continuous.
      const whole = Math.floor(p);
      let sum = 0;
      for (let k = 0; k < whole; k += 1) sum += Math.sin((2 * k + 1) * x) / (2 * k + 1);
      const rest = p - whole;
      if (rest > 0) sum += (rest * Math.sin((2 * whole + 1) * x)) / (2 * whole + 1);
      return sum;
    },
  },
  {
    id: 'bend',
    text: 'θ(u) = 80° · (e^(Su) − 1)\n/ (e^S − 1)',
    param: { name: 'S', min: 3, max: 8, rate: 0.7, pingpong: true },
    domain: [0, 1],
    box: { x: [0, 1], y: [-2, FOLD_DEG + 2] },
    sample: (x, p) => bendDeg(x, p),
  },
  {
    id: 'reading-lift',
    text: 'r(d) = ½(1 + cos(πd/w))',
    param: { name: 'w', min: 0.5, max: 1.4, rate: 0.3, pingpong: true },
    domain: [-1.5, 1.5],
    box: { x: [-1.5, 1.5], y: [-0.1, 1.1] },
    sample: (x, p) => liftAt(x, p),
  },
  {
    id: 'spring',
    text: 'x(t) = e^(−ζωt) cos(ω_d t)',
    param: { name: 'ζ', min: 0.08, max: 0.8, rate: 0.12, pingpong: true },
    domain: [0, 0.5],
    box: { x: [0, 0.5], y: [-1.1, 1.1] },
    sample: (x, p) => Math.exp(-p * SPRING_OMEGA * x) * Math.cos(SPRING_OMEGA * Math.sqrt(1 - p * p) * x),
  },
  {
    id: 'lissajous',
    text: 'x = sin(3t + φ), y = sin(2t)',
    param: { name: 'φ', min: 0, max: TAU, rate: 0.8 },
    domain: [0, TAU],
    box: { x: [-1.1, 1.1], y: [-1.1, 1.1] },
    sample: (t, p) => [Math.sin(3 * t + p), Math.sin(2 * t)],
  },
  {
    id: 'logistic',
    text: 'x′ = r x (1 − x)',
    param: { name: 'r', min: 2.6, max: 3.9, rate: 0.12, pingpong: true },
    domain: [0, 1],
    box: { x: [0, 1], y: [0, 1] },
    points: COBWEB_VERTICES,
    sample: (t, p) => cobwebVertex(Math.round(t * (COBWEB_VERTICES - 1)), p),
  },
  {
    id: 'rose',
    text: 'r = cos(kθ)',
    param: { name: 'k', min: 1, max: 6, rate: 0.35, pingpong: true },
    domain: [0, 4 * Math.PI],
    box: { x: [-1.1, 1.1], y: [-1.1, 1.1] },
    sample: (t, p) => [Math.cos(p * t) * Math.cos(t), Math.cos(p * t) * Math.sin(t)],
  },
];

// ── The parameter ──────────────────────────────────────────────────────────────────────────────────────────────

/** Document px of scroll that move the plot's clock one second. */
export const SCROLL_PX_PER_S = 150;
/** Each formula starts this far (s) along its own clock from its neighbour, so two plots on the screen never agree. */
export const PHASE_S = 0.37;

/**
 * The plot clock, s. The ambient clock (frozen when ambient is off) and the scroll both move it, so a reader who
 * scrolls with ambient motion off still sees every plot change, and a reader who stops sees them stop: the clock is
 * a continuous function of both, with no jump when ambient starts or stops.
 */
export function plotClock(time: number, scrollY: number): number {
  return time + scrollY / SCROLL_PX_PER_S;
}

/** The parameter's value `clock` seconds along (a formula's `index` offsets its own clock). */
export function paramAt(formula: Formula, clock: number, index = 0): number {
  const { min, max, rate, pingpong } = formula.param;
  const span = max - min;
  const run = (clock + index * PHASE_S) * rate;
  if (!(span > 0) || !Number.isFinite(run)) return min;
  if (pingpong === true) {
    const m = ((run % (2 * span)) + 2 * span) % (2 * span);
    return min + (m <= span ? m : 2 * span - m);
  }
  return min + (((run % span) + span) % span);
}

// ── The sampler ────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * Samples the curve into plot pixels: `out` is filled with x, y pairs in a `w × h` tile (y grows downward, clamped to
 * the tile), and the number of points is returned. Allocation-free when given a buffer of `2 · MAX_POINTS` numbers.
 */
export function samplePlot(
  formula: Formula,
  p: number,
  w: number,
  h: number,
  out: Float32Array | number[] = new Float32Array(2 * MAX_POINTS),
): number {
  const n = Math.max(2, Math.min(MAX_POINTS, Math.floor(formula.points ?? MAX_POINTS)));
  const [d0, d1] = formula.domain;
  const { x: bx, y: by } = formula.box;
  const sx = bx[1] - bx[0] || 1;
  const sy = by[1] - by[0] || 1;
  for (let i = 0; i < n; i += 1) {
    const t = d0 + ((d1 - d0) * i) / (n - 1);
    const v = formula.sample(t, p);
    const vx = typeof v === 'number' ? t : v[0];
    const vy = typeof v === 'number' ? v : v[1];
    const px = ((vx - bx[0]) / sx) * w;
    const py = h - ((vy - by[0]) / sy) * h;
    out[2 * i] = Number.isFinite(px) ? Math.min(w, Math.max(0, px)) : w / 2;
    out[2 * i + 1] = Number.isFinite(py) ? Math.min(h, Math.max(0, py)) : h / 2;
  }
  return n;
}

// ── Placement ──────────────────────────────────────────────────────────────────────────────────────────────────

export interface FormulaSlot {
  /** Counted down the column from the first: the formula is `FORMULAS[index % 12]`. */
  index: number;
  /** Document px: the top of the mark. */
  y: number;
  side: 'start' | 'end';
}

/** The first formula sits this far under the strip's top, document px. */
export const FIRST_OFFSET = 360;
/** At most this many formulas (and plots) are live at once. */
export const MAX_FORMULAS = 8;
/** A phone shows one formula per this many px, in the edge band (Q8). */
export const PHONE_STEP = 2 * FORMULA_STEP;
/** Formulas are made from this far above the viewport to this far below, in viewport heights. */
const ABOVE = 0.9;
const BELOW = 1.6;

/**
 * Px between formulas down the column: every `FORMULA_STEP` at tier 3; every other slot at tier 2 (the plan's "half the
 * formulas"); and at tier 1, on any device, the phone's 1400 (the spec's "one formula per 1400 px, tier 1"). A phone
 * keeps its 1400 at every tier, because its lane is the edge band. Tier 0 has none (the family's `minTier` is 1).
 */
export function stepFor(phone: boolean, tier: number): number {
  if (phone) return PHONE_STEP;
  return tier >= 3 ? FORMULA_STEP : PHONE_STEP;
}

/**
 * The formulas the window needs: one every `step` px from `stripTop + FIRST_OFFSET`, alternating sides (the first on
 * the start side), within the window around the viewport and inside the column, the `MAX_FORMULAS` nearest the reading
 * row when more would be live. Indices are absolute, so a formula keeps its side and its curve as the window slides.
 */
export function placements(
  stripTop: number,
  stripBottom: number,
  scrollY: number,
  vpH: number,
  focusY: number,
  step: number,
  markH = 64,
): FormulaSlot[] {
  if (!(step > 0) || !(stripBottom > stripTop)) return [];
  const from = Math.max(stripTop, scrollY - ABOVE * vpH);
  const to = Math.min(stripBottom, scrollY + BELOW * vpH);
  const first = Math.max(0, Math.ceil((from - stripTop - FIRST_OFFSET - markH) / step));
  const out: FormulaSlot[] = [];
  for (let i = first; ; i += 1) {
    const y = stripTop + FIRST_OFFSET + i * step;
    if (y > to) break;
    if (y + markH < from || y + markH > stripBottom) continue;
    out.push({ index: i, y, side: i % 2 === 0 ? 'start' : 'end' });
  }
  if (out.length > MAX_FORMULAS) {
    out.sort((a, b) => Math.abs(a.y - focusY) - Math.abs(b.y - focusY));
    out.length = MAX_FORMULAS;
    out.sort((a, b) => a.index - b.index);
  }
  return out;
}

/** The distance a formula keeps from the strip's edge, document px (E14: 110 px out). */
export const OFFSET_PX = FORMULA_OFFSET;

// ── The inspector's two readouts (FR-3) ────────────────────────────────────────────────────────────────────────

export interface Inspection {
  /** The sheet's share of the bend span the probe sits at, 0..1. */
  u: number;
  /** The bend's curl there, degrees. */
  deg: number;
  /** `S · u`, the exponent. */
  arg: number;
  /** `e^arg`. */
  exp: number;
}

/**
 * The bend at the lower edge of the row after the reading row: its distance below the reading row, over the span the
 * curl runs across (`BEND_SPAN` viewport heights), is `u`. The angle is the bend's own curve (`bendDeg`), so what the
 * readout says is what the formula beside it plots.
 */
export function inspect(distance: number, vpH: number, sharpness: number, fold: number): Inspection {
  const span = BEND_SPAN * vpH;
  const u = span > 0 ? Math.min(1, Math.max(0, distance / span)) : 0;
  const arg = sharpness * u;
  return { u, deg: bendDeg(u, sharpness, fold), arg, exp: Math.exp(arg) };
}

// ── Numbers ────────────────────────────────────────────────────────────────────────────────────────────────────

const formatters = new Map<string, Intl.NumberFormat>();
/** `n` with exactly `digits` decimals in the page's locale (its digits and its decimal mark). */
export function formatFixed(n: number, digits: number, lang: string | undefined): string {
  const key = `${lang ?? ''}|${digits}`;
  let f = formatters.get(key);
  if (!f) {
    try {
      f = new Intl.NumberFormat(lang === '' ? undefined : lang, {
        minimumFractionDigits: digits,
        maximumFractionDigits: digits,
      });
    } catch {
      f = new Intl.NumberFormat(undefined, { minimumFractionDigits: digits, maximumFractionDigits: digits });
    }
    formatters.set(key, f);
  }
  return f.format(Number.isFinite(n) ? n : 0);
}

/** `{{name}}` filled in (the labels carry templates; i18next leaves a variable it was not given as it is). */
export function fillTemplate(template: string, values: Record<string, string>): string {
  return template.replace(/\{\{\s*(\w+)\s*\}\}/g, (whole, name: string) => values[name] ?? whole);
}
