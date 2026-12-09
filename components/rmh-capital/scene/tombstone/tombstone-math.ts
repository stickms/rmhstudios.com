/**
 * The deal toy's geometry and the layout of its engraved face, as pure functions (three-free), shared by the 3D scene,
 * its DOM still and the tests.
 *
 * Units. The block is measured in world units (BLOCK). The face is laid out in face units: the face is 100 wide, so
 * a size in face units is also a `cqi` length on the still's card (whose container is the face).
 */

/** The acrylic block, in world units: a portrait slab with every edge chamfered. */
export const BLOCK = { w: 2, h: 2.5, d: 0.44, chamfer: 0.07 } as const;

/** The flat front face inside the chamfers. */
export const FACE = { w: BLOCK.w - 2 * BLOCK.chamfer, h: BLOCK.h - 2 * BLOCK.chamfer } as const;

/** The face's height in face units (the width is 100). */
export const FACE_H = (100 * FACE.h) / FACE.w;

/** How far the block leans toward the pointer at most, in degrees. */
export const TILT_DEG = 10;
/** How far the block's top tips toward the pointer at most, in degrees (less than the turn: it is standing). */
export const TIP_DEG = 6;
/** The block rests turned a little away, so its thickness and the chamfers show. Degrees. */
export const REST_DEG = -9;
/** The quarter turn it settles from when it first comes on screen, in degrees. */
export const ENTRY_DEG = -16;

export const deg = (d: number) => (d * Math.PI) / 180;

/**
 * The outline of a w x h rectangle with its four corners cut at 45 degrees by `c`, centred on the origin,
 * counter-clockwise from the bottom edge (three's Shape winding for a front face facing +z).
 */
export function chamferOutline(w: number, h: number, c: number): [number, number][] {
  const x = w / 2;
  const y = h / 2;
  const k = Math.max(0, Math.min(c, x, y));
  return [
    [-x + k, -y],
    [x - k, -y],
    [x, -y + k],
    [x, y - k],
    [x - k, y],
    [-x + k, y],
    [-x, y - k],
    [-x, -y + k],
  ];
}

/** The tilt for a pointer over the host (-1..1, x right, y up): the face turns toward it. Radians. */
export function tiltFor(pointer: { x: number; y: number }): { x: number; y: number } {
  const cx = Math.max(-1, Math.min(1, pointer.x));
  const cy = Math.max(-1, Math.min(1, pointer.y));
  return { x: -cy * deg(TIP_DEG), y: cx * deg(TILT_DEG) };
}

/**
 * How far the deal's dot has run along the scale strip (0 at $1, 1 at its place) for the share of the entry turn
 * still left (1 just arrived, 0 settled). It lags the turn a little, then eases out.
 */
export function dotTravel(left: number): number {
  const done = 1 - Math.max(0, Math.min(1, left));
  const t = Math.max(0, Math.min(1, (done - 0.15) / 0.8));
  return 1 - (1 - t) ** 3;
}

// ── The face ────────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * Measures a string's advance at a size (face units) and weight. The scene passes the canvas's measureText. `wide` is
 * the site's figure width (112.5%, tracked at -0.03em): the amount and its unit are set in it, as every figure is.
 */
export type Measure = (text: string, size: number, weight: number, wide?: boolean) => number;

/** Type on the face, in face units. The still's CSS uses the same numbers as `cqi`. */
export const TYPE = {
  pad: 8.5,
  mark: 7,
  titleMax: 7.4,
  titleMin: 4.6,
  titleLines: 3,
  titleLeading: 1.12,
  what: 5,
  whatMin: 3.8,
  whatLines: 3,
  whatGap: 6,
  amountMax: 24,
  unit: 7.4,
  line: 4.4,
  lineLeading: 1.35,
  scaleLabel: 3.4,
} as const;

/**
 * Greedy word wrap: the words of `text` into lines no wider than `maxWidth`. A single word wider than the line stays
 * whole on its own line (the caller shrinks the size until that does not happen).
 */
export function wrapLines(text: string, maxWidth: number, measure: (s: string) => number): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  let line = '';
  for (const w of words) {
    const next = line ? `${line} ${w}` : w;
    if (!line || measure(next) <= maxWidth) line = next;
    else {
      lines.push(line);
      line = w;
    }
  }
  if (line) lines.push(line);
  return lines;
}

/**
 * The largest size from `max` down to `min` (in steps of 0.2) at which `text` wraps into at most `lines` lines, none
 * wider than `maxWidth`. At `min` it takes whatever lines it needs.
 */
export function fitWrapped(
  text: string,
  maxWidth: number,
  measure: (s: string, size: number) => number,
  { max, min, lines }: { max: number; min: number; lines: number },
): { size: number; lines: string[] } {
  for (let size = max; size > min; size = Math.round((size - 0.2) * 100) / 100) {
    const out = wrapLines(text, maxWidth, (s) => measure(s, size));
    if (out.length <= lines && out.every((l) => measure(l, size) <= maxWidth)) return { size, lines: out };
  }
  return { size: min, lines: wrapLines(text, maxWidth, (s) => measure(s, min)) };
}

export interface FaceText {
  /** The parties or the deal's title, as the page prints it. */
  title: string;
  /** "$955" */
  amount: string;
  /** "billion", or nothing. */
  unit?: string;
  /** What the transaction was ("All-stock combination to form NvidiAMD"), optional. */
  what?: string;
  /** The firm that acted ("RMH Capital"), optional. */
  firm?: string;
  /** "Lead financial advisor" */
  role: string;
  /** "November 13, 2026" */
  date: string;
  /** Where the deal sits on the firm's $1 to $10 trillion scale (0 to 1), and the two ends' labels. */
  scale?: { position: number; from: string; to: string };
}

export interface FaceRun {
  kind: 'title' | 'amount' | 'unit' | 'what' | 'firm' | 'role' | 'date' | 'scale-label';
  text: string;
  /** Inline-start edge of the run (face units from the face's start edge; the caller mirrors under RTL). */
  x: number;
  /** Alphabetic baseline. */
  y: number;
  size: number;
  weight: number;
  /** Set at the figure width (the amount and its unit). */
  wide?: boolean;
  /** For scale labels at the end: aligned to the end edge instead. */
  alignEnd?: boolean;
}

export interface FaceLayout {
  runs: FaceRun[];
  mark: { x: number; y: number; size: number };
  /** The hairline above the firm's lines. */
  rule: { y: number; x0: number; x1: number };
  scale?: { y: number; x0: number; x1: number; dot: number; ticks: number[] };
  /** How much the top group was shrunk to clear the foot (1 = not at all). */
  shrink: number;
}

/** The weights on the face: the site's four (400 text, 500 labels, 560 figures, 600 small heads). */
export const WEIGHT = {
  title: 600,
  amount: 560,
  unit: 500,
  what: 400,
  firm: 600,
  role: 400,
  date: 400,
  label: 400,
} as const;

/** The figure token on the face: width 112.5% (`--rc-wdth-figure`), lining proportional figures, tracking in em. */
export const FIGURE = { stretch: 'semi-expanded', tracking: -0.03 } as const;

/** Decade ticks on the scale strip: $1 to $10 trillion. */
export const SCALE_DECADES = 13;

/**
 * Lays out the engraved face from the page's own strings: the mark and the title from the top, the amount under the
 * title and what the deal was under that, then from the foot up the scale strip, the date, the role, the firm and a hairline. Sizes shrink so nothing
 * runs past the face's padding.
 */
export function faceLayout(text: FaceText, measure: Measure): FaceLayout {
  // The top group (title, amount, what) shrinks together, in small steps, until it clears the hairline over the
  // foot by FACE_GAP. A long title and a long "what" would otherwise run into the firm's lines.
  let k = 1;
  let out = layoutAt(text, measure, k);
  while (out.topFoot + FACE_GAP > out.layout.rule.y && k > MIN_SHRINK) {
    k = Math.round((k - 0.04) * 100) / 100;
    out = layoutAt(text, measure, k);
  }
  return out.layout;
}

/** The least clear space between the last line of the top group and the hairline, in face units. */
export const FACE_GAP = 5;
/** How far the top group may shrink to clear the foot. */
export const MIN_SHRINK = 0.6;

function layoutAt(text: FaceText, measure: Measure, k: number): { layout: FaceLayout; topFoot: number } {
  const { pad } = TYPE;
  const inner = 100 - 2 * pad;
  const runs: FaceRun[] = [];

  const mark = { x: pad, y: pad, size: TYPE.mark };

  // The title, wrapped and fitted.
  const title = fitWrapped(text.title, inner, (s, size) => measure(s, size, WEIGHT.title), {
    max: Math.round(TYPE.titleMax * k * 10) / 10,
    min: Math.round(TYPE.titleMin * k * 10) / 10,
    lines: TYPE.titleLines,
  });
  let y = pad + TYPE.mark + 7.5 * k;
  title.lines.forEach((line, i) => {
    const baseline = y + title.size * 0.92 + i * title.size * TYPE.titleLeading;
    runs.push({ kind: 'title', text: line, x: pad, y: baseline, size: title.size, weight: WEIGHT.title });
  });
  y += title.size * 0.92 + (title.lines.length - 1) * title.size * TYPE.titleLeading;

  // The amount: as large as fits, with the unit beside it on the same baseline when there is room, else under it.
  const unitSize = TYPE.unit * Math.max(k, 0.8);
  const amountMax = TYPE.amountMax * k;
  const unitW = text.unit ? measure(text.unit, unitSize, WEIGHT.unit, true) : 0;
  const gap = unitSize * 0.35;
  const amountAt1 = Math.max(measure(text.amount, 1, WEIGHT.amount, true), 1e-6);
  const beside = text.unit ? Math.min(amountMax, (inner - unitW - gap) / amountAt1) : 0;
  const alone = Math.min(amountMax, inner / amountAt1);
  const unitBeside = Boolean(text.unit) && beside >= alone * 0.8;
  const amountSize = text.unit && unitBeside ? beside : alone;
  const amountBase = y + amountSize * 0.95 + 2;
  runs.push({
    kind: 'amount',
    text: text.amount,
    x: pad,
    y: amountBase,
    size: amountSize,
    weight: WEIGHT.amount,
    wide: true,
  });
  if (text.unit) {
    if (unitBeside) {
      const ax = pad + measure(text.amount, amountSize, WEIGHT.amount, true) + gap;
      runs.push({
        kind: 'unit',
        text: text.unit,
        x: ax,
        y: amountBase,
        size: unitSize,
        weight: WEIGHT.unit,
        wide: true,
      });
    } else {
      runs.push({
        kind: 'unit',
        text: text.unit,
        x: pad,
        y: amountBase + unitSize * 1.3,
        size: unitSize,
        weight: WEIGHT.unit,
        wide: true,
      });
    }
  }
  const amountFoot = text.unit && !unitBeside ? amountBase + unitSize * 1.3 : amountBase;
  let topFoot = amountFoot + amountSize * 0.05;

  // What the transaction was, under the amount.
  if (text.what) {
    const what = fitWrapped(text.what, inner, (s, size) => measure(s, size, WEIGHT.what), {
      max: Math.round(TYPE.what * k * 10) / 10,
      min: Math.round(TYPE.whatMin * k * 10) / 10,
      lines: TYPE.whatLines,
    });
    what.lines.forEach((line, i) => {
      const baseline = amountFoot + TYPE.whatGap * k + what.size * 0.92 + i * what.size * TYPE.lineLeading;
      runs.push({ kind: 'what', text: line, x: pad, y: baseline, size: what.size, weight: WEIGHT.what });
      topFoot = baseline + what.size * 0.25;
    });
  }

  // From the foot up.
  let foot = FACE_H - pad;
  let scale: FaceLayout['scale'];
  if (text.scale) {
    runs.push({
      kind: 'scale-label',
      text: text.scale.from,
      x: pad,
      y: foot,
      size: TYPE.scaleLabel,
      weight: WEIGHT.label,
    });
    runs.push({
      kind: 'scale-label',
      text: text.scale.to,
      x: 100 - pad,
      y: foot,
      size: TYPE.scaleLabel,
      weight: WEIGHT.label,
      alignEnd: true,
    });
    const lineY = foot - TYPE.scaleLabel - 2.4;
    const ticks = Array.from({ length: SCALE_DECADES + 1 }, (_, k) => pad + (inner * k) / SCALE_DECADES);
    const p = Math.max(0, Math.min(1, text.scale.position));
    scale = { y: lineY, x0: pad, x1: 100 - pad, dot: pad + inner * p, ticks };
    foot = lineY - 6.5;
  }
  const lines: [FaceRun['kind'], string | undefined, number][] = [
    ['date', text.date, WEIGHT.date],
    ['role', text.role, WEIGHT.role],
    ['firm', text.firm, WEIGHT.firm],
  ];
  let base = foot;
  for (const [kind, s, weight] of lines) {
    if (!s) continue;
    // A long role shrinks rather than running past the face.
    const size = Math.min(TYPE.line, (inner / Math.max(measure(s, 1, weight), 1e-6)) * 0.999);
    runs.push({ kind, text: s, x: pad, y: base, size, weight });
    base -= TYPE.line * TYPE.lineLeading;
  }
  const rule = { y: base + TYPE.line * TYPE.lineLeading - TYPE.line - 3.2, x0: pad, x1: 100 - pad };

  return { layout: { runs, mark, rule, scale, shrink: k }, topFoot };
}

// ── Framing ─────────────────────────────────────────────────────────────────────────────────────────────────────

/** The camera: a little above the block, looking slightly down at it, so its foot meets the floor. */
export const CAMERA = { fov: 24, position: [0, 1.5, 8.4] as const, target: [0, -0.1, 0] as const };

/** The host's shape: width over height. */
export const HOST_ASPECT = 4 / 5;

type V3 = [number, number, number];
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = (a: V3): V3 => {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};

/**
 * Where a world point lands on the host, as fractions of its width and height from the top-left (0..1), for the
 * resting camera. The still uses it to put its flat card exactly where the block's face is drawn.
 */
export function project(p: V3, aspect = HOST_ASPECT, camera = CAMERA): { x: number; y: number } {
  const eye = camera.position as unknown as V3;
  const f = norm(sub(camera.target as unknown as V3, eye));
  const r = norm(cross(f, [0, 1, 0]));
  const u = cross(r, f);
  const v = sub(p, eye);
  const z = dot(v, f);
  const t = Math.tan(deg(camera.fov) / 2);
  const ndcY = dot(v, u) / (z * t);
  const ndcX = dot(v, r) / (z * t * aspect);
  return { x: (ndcX + 1) / 2, y: (1 - ndcY) / 2 };
}

/** The face's box on the host at rest, as percentages from each edge (inline start, top, inline end, bottom). */
export function faceInsets(aspect = HOST_ASPECT): { left: number; top: number; right: number; bottom: number } {
  const z = BLOCK.d / 2;
  const tl = project([-BLOCK.w / 2, BLOCK.h / 2, z], aspect);
  const br = project([BLOCK.w / 2, -BLOCK.h / 2, z], aspect);
  const r2 = (n: number) => Math.round(n * 10000) / 100;
  return { left: r2(tl.x), top: r2(tl.y), right: r2(1 - br.x), bottom: r2(1 - br.y) };
}
