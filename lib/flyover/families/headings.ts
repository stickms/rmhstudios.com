/**
 * Headings stand up (Sprint 16, feature 10; REF-F21, E7). A section's name (a band's start, the page title, an article's
 * `h2`) is set again as one large word that stands on the sheet at the section's first line, floating above it, drawn
 * in ink: its face is solid `--site-text`, its depth is six stroked copies stepping back behind it in `--site-text-muted`
 * (a wireframe extrusion, in the margin style), and its footprint on the sheet is a hatched band (07's hatching) where a
 * shadow would be. Nothing is lit.
 *
 * The real heading stays where it is, flat, readable, selectable and translated: the standing word is a decorative copy
 * in the `margin` layer (`aria-hidden`, `user-select: none`, `dir="auto"`), so the page's semantics do not change.
 *
 * A word is a plane stood up by the engine (`pose.stand` π/2 × the camera's rise, `pose.lift` the float), and the rest of
 * its motion is local to the plane, in CSS 3D on the word's body: the arrival spin (a spring from −90° to 0), the pointer
 * lean (up to 8° toward the pointer) and, per letter, the sheet-click wave. The engine's `yaw` turns a plane about its
 * own normal, which for a standing word is a roll, so it is not used.
 *
 * Never over what is being read (V-21): when the word's projected box would meet the text box of the row at the reading
 * line or the row before it, the word lies down (its stand eases to 0 over 160 ms, and it fades as it lies, because a
 * flat word would lie over the previous section's last rows) and stands again once it clears. On a phone a word stands
 * only in the far field.
 *
 * Cost: at most six words, seven layers each (four at tier 1); the spring, the lean and the wave run only while moving, and a settled
 * frame compares a handful of numbers.
 */
import { TITLE_FLOAT, TITLE_LIFT } from '../constants';
import type {
  Band,
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  Plane,
  Projection,
  QualityTier,
} from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { fitText, textWidth } from './mark-text';
import { footprintHull, footprintOffset } from './slabs';

// ── The numbers this family owns ────────────────────────────────────────────────────────────────────────────────────
/** At most this many standing words in the window. */
export const MAX_WORDS = 6;
/** Stroked depth layers behind the face, and each one's step back, px (REF-F21). */
export const EXTRUDE_LAYERS = 6;
export const EXTRUDE_STEP = 2;
/** The extrusion's whole depth, px: the same at every tier. */
const EXTRUDE_DEPTH = EXTRUDE_LAYERS * EXTRUDE_STEP;
/**
 * Depth layers at tier 1 (phones, saveData, small memory): half as many, twice as far apart, so the extrusion is as deep
 * and each word is four composited copies instead of seven (every copy is a 3D layer the compositor draws each frame).
 */
export const EXTRUDE_LAYERS_LOW = 3;

/** How many depth layers a word has at a tier. */
export function layersFor(tier: QualityTier): number {
  return tier <= 1 ? EXTRUDE_LAYERS_LOW : EXTRUDE_LAYERS;
}
/** The arrival spring (REF-F21: the reference's settle). */
export const SPRING_STIFFNESS = 170;
export const SPRING_DAMPING = 18;
/** The yaw toward the pointer: its bound, degrees, how close the pointer must be (viewport heights) and the ease, ms. */
export const LEAN_MAX_DEG = 8;
export const LEAN_REACH = 0.4;
export const LEAN_EASE_MS = 160;
/** The sheet-click wave: the letters' lift amplitude, px, and its length, ms. */
export const WAVE_AMP = 10;
export const WAVE_MS = 600;
/** The wave's width in letters. */
export const WAVE_WIDTH = 3;
/** Standing up or lying down takes this long, ms (V-21). */
export const STAND_MS = 160;
/** The longest a word is, in graphemes, before an ellipsis. */
export const GRAPHEME_MAX = 40;
/** A word is split into letters for the wave up to this many graphemes; longer, it waves as one piece. */
export const SPLIT_MAX = 20;
/** The word is at most this share of the strip's width. */
export const WORD_SHARE = 0.8;
/** Type size, px: what a word is set at when it fits, desktop and phone; and the least it is set at. */
export const WORD_SIZE = 56;
export const WORD_SIZE_PHONE = 48;
export const WORD_SIZE_MIN = 18;
/** Two standing words closer than this, document px, would overlap: the later one gives way (two word heights). */
export const STACK_GAP = 2 * WORD_SIZE;
/** The row of the word is this many ems high. */
const LINE = 1.25;
/**
 * A phone's word stands only in the far field (Q8). The specification says "beyond 1 H above the focus row", measured in
 * the document; on a phone that is above the top of the screen (the sheet has curled into the wall by then), so no word
 * would ever be seen. It is measured on the screen instead: the word's base must be this many viewport heights above the
 * reading row's line.
 */
export const PHONE_FAR = 0.2;
/** Words exist from this far above the viewport to this far below it, in viewport heights; kept to a little beyond. */
const ABOVE = 0.5;
const BELOW = 1;
const KEEP_ABOVE = 0.7;
const KEEP_BELOW = 1.2;
/** The room the reading row's box gets around it when testing the word against it, px. */
const READ_SLACK = 20;
/** The spring counts as settled below this much energy (normalised: the initial displacement is 1). */
export const SPRING_REST = 1e-5;

const SVG_NS = 'http://www.w3.org/2000/svg';
const HALF_PI = Math.PI / 2;
const DEG = Math.PI / 180;

// ── Text ────────────────────────────────────────────────────────────────────────────────────────────────────────────

type Segmenter = { segment(input: string): Iterable<{ segment: string }> };
let segmenter: Segmenter | null | undefined;

/** The grapheme clusters of a string (Intl.Segmenter; code points where it is missing). */
export function graphemes(text: string): string[] {
  if (segmenter === undefined) {
    const ctor = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: 'grapheme' }) => Segmenter })
      .Segmenter;
    try {
      segmenter = ctor ? new ctor(undefined, { granularity: 'grapheme' }) : null;
    } catch {
      segmenter = null;
    }
  }
  if (!segmenter) return Array.from(text);
  return Array.from(segmenter.segment(text), (s) => s.segment);
}

/** Arabic, Syriac, Thaana and the Indic scripts join or reorder letters: split, they would be set wrongly. */
const SHAPED =
  /[\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Oriya}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Sinhala}\p{Script=Lao}\p{Script=Myanmar}\p{Script=Khmer}]/u;

/** True when a string must stay in one piece. */
export function noSplit(text: string): boolean {
  return SHAPED.test(text);
}

/** A heading's text as the word shows it: collapsed, trimmed, at most `GRAPHEME_MAX` graphemes, an ellipsis past that. */
export function wordText(raw: string): string {
  const text = raw.replace(/\s+/g, ' ').trim();
  if (text === '') return '';
  const parts = graphemes(text);
  if (parts.length <= GRAPHEME_MAX) return text;
  return `${parts
    .slice(0, GRAPHEME_MAX - 1)
    .join('')
    .trimEnd()}…`;
}

/** The pieces the wave moves: graphemes, or the whole word in one where splitting would break shaping or is long. */
export function piecesOf(text: string): string[] {
  if (text === '') return [];
  if (noSplit(text)) return [text];
  const parts = graphemes(text);
  return parts.length <= SPLIT_MAX ? parts : [text];
}

// ── Motion (pure) ───────────────────────────────────────────────────────────────────────────────────────────────────

export interface Spring {
  /** Normalised displacement (1 = a quarter turn behind) and velocity. */
  x: number;
  v: number;
}

/** The spring's energy in units where the starting displacement has energy 1. */
export function springEnergy(s: Spring): number {
  return s.x * s.x + (s.v * s.v) / SPRING_STIFFNESS;
}

/** One step of the arrival spring (semi-implicit Euler in small substeps); snaps to rest below `SPRING_REST`. */
export function springStep(s: Spring, dt: number): Spring {
  const n = Math.max(1, Math.ceil(dt / (1 / 240)));
  const h = dt / n;
  let { x, v } = s;
  for (let i = 0; i < n; i += 1) {
    v += (-SPRING_STIFFNESS * x - SPRING_DAMPING * v) * h;
    x += v * h;
  }
  const next = { x, v };
  return springEnergy(next) < SPRING_REST ? { x: 0, v: 0 } : next;
}

/** The yaw toward the pointer, rad: zero beyond `LEAN_REACH` viewport heights, else up to the bound toward its side. */
export function leanTarget(
  pointer: { x: number; y: number } | null,
  center: { x: number; y: number },
  vpW: number,
  vpH: number,
): number {
  if (!pointer || vpW <= 0 || vpH <= 0) return 0;
  if (Math.abs(pointer.y - center.y) > LEAN_REACH * vpH) return 0;
  const k = Math.max(-1, Math.min(1, (pointer.x - center.x) / (vpW / 2)));
  return k * LEAN_MAX_DEG * DEG;
}

/** One exponential ease step toward a target (the lean's `LEAN_EASE_MS`). */
export function easeTo(value: number, target: number, dt: number, ms: number = LEAN_EASE_MS): number {
  const tau = ms / 1000 / 3;
  const next = value + (target - value) * (1 - Math.exp(-dt / tau));
  return Math.abs(target - next) < 1e-4 ? target : next;
}

/**
 * The wave's lift for letter `i` of `n`, px: a one-period sine travelling out from the clicked letter, `WAVE_WIDTH` letters
 * wide, its front reaching the far end as the wave ends; `u` is the wave's progress, 0 to 1. Zero outside it.
 */
export function waveLift(i: number, origin: number, n: number, u: number): number {
  if (u <= 0 || u >= 1) return 0;
  const front = u * (n + WAVE_WIDTH);
  const q = (front - Math.abs(i - origin)) / WAVE_WIDTH;
  if (q <= 0 || q >= 1) return 0;
  return WAVE_AMP * (1 - u) * Math.sin(2 * Math.PI * q);
}

// ── Which words stand (pure) ────────────────────────────────────────────────────────────────────────────────────────

export interface Candidate {
  key: string;
  text: string;
  /** Document px: where the word stands (the section's first line). */
  y: number;
  kind: 'band' | 'title' | 'heading';
}

/**
 * Every standing candidate the engine's planes and bands offer: each band (its label, already translated), the page title
 * when it has a box, and an article's `h2` (stations are bands already, so they are not taken twice). `textOf` reads a
 * plane's own text.
 */
export function candidatesOf(
  bands: readonly Band[],
  planes: readonly Plane[],
  textOf: (p: Plane) => string,
): Candidate[] {
  const out: Candidate[] = [];
  for (const b of bands) {
    const text = wordText(b.label);
    if (text !== '') out.push({ key: `b:${b.id}`, text, y: b.start, kind: 'band' });
  }
  for (const p of planes) {
    if (p.kind !== 'title' && p.kind !== 'heading') continue;
    const text = wordText(textOf(p));
    if (text === '') continue;
    if (out.some((c) => c.text === text && Math.abs(c.y - p.rect.y) <= 40)) continue;
    out.push({ key: `p:${p.id}`, text, y: p.rect.y, kind: p.kind === 'title' ? 'title' : 'heading' });
  }
  // Two words whose lines are closer than `STACK_GAP` would stand one over the other (24: the question-of-the-day
  // archive's heading, a month of two rows and the next month all within a hundred px): the first down the page keeps the
  // spot and a later one gives way. The margin's band labels still name every band.
  const byY = [...out].sort((a, b) => a.y - b.y);
  const crowded = new Set<Candidate>();
  let lastY = Number.NEGATIVE_INFINITY;
  for (const c of byY) {
    if (c.y - lastY < STACK_GAP) crowded.add(c);
    else lastY = c.y;
  }
  return crowded.size === 0 ? out : out.filter((c) => !crowded.has(c));
}

/**
 * The words that stand: those inside the window (a little wider for a word already standing, so one at the edge does
 * not flicker), the `MAX_WORDS` nearest the focus row. On a phone a word is taken only in the far field's reach.
 */
export function pickWords(
  cands: readonly Candidate[],
  vp: { scrollY: number; h: number },
  focusY: number,
  kept: ReadonlySet<string>,
): Candidate[] {
  const inside = cands.filter((c) => {
    const lo = vp.scrollY - (kept.has(c.key) ? KEEP_ABOVE : ABOVE) * vp.h;
    const hi = vp.scrollY + (kept.has(c.key) ? KEEP_BELOW : BELOW) * vp.h;
    return c.y >= lo && c.y <= hi;
  });
  inside.sort((a, b) => Math.abs(a.y - focusY) - Math.abs(b.y - focusY) || a.y - b.y);
  return inside.slice(0, MAX_WORDS);
}

/** A phone's word stands only in the far field: its base (viewport px) at least `PHONE_FAR` viewport heights above the focus line. */
export function farEnough(baseY: number, focusViewportY: number, vpH: number): boolean {
  return focusViewportY - baseY >= PHONE_FAR * vpH;
}

export interface Box {
  l: number;
  t: number;
  r: number;
  b: number;
}
export function overlaps(a: Box, b: Box, slack = 0): boolean {
  return a.l < b.r + slack && a.r > b.l - slack && a.t < b.b + slack && a.b > b.t - slack;
}

/** The planes at the reading line: the one that holds `focusY` and the one before it (the nearest above it). */
export function readingPlanes(planes: readonly Plane[], focusY: number): Plane[] {
  const flat = (p: Plane): boolean => p.kind !== 'station' && p.kind !== 'title' && p.kind !== 'heading';
  let at: Plane | null = null;
  let bestGap = Number.POSITIVE_INFINITY;
  for (const p of planes) {
    if (!flat(p) || p.rect.h <= 0) continue;
    const gap =
      focusY < p.rect.y ? p.rect.y - focusY : focusY >= p.rect.y + p.rect.h ? focusY - (p.rect.y + p.rect.h) : 0;
    if (gap < bestGap) {
      bestGap = gap;
      at = p;
    }
  }
  if (!at) return [];
  let before: Plane | null = null;
  for (const p of planes) {
    if (!flat(p) || p === at || p.rect.h <= 0) continue;
    if (p.rect.y + p.rect.h <= at.rect.y + 1 && (!before || p.rect.y > before.rect.y)) before = p;
  }
  return before ? [at, before] : [at];
}

/** The size a word is set at so its estimated width fits `maxW`, and the text, ellipsised when even the least size is too wide. */
export function fitWord(text: string, maxW: number, phone: boolean): { size: number; text: string } {
  const base = phone ? WORD_SIZE_PHONE : WORD_SIZE;
  // Semibold sans runs a little wider than the shared estimate.
  const perEm = Math.max(textWidth(text, 1) * 1.06, 0.01);
  const size = Math.max(WORD_SIZE_MIN, Math.min(base, Math.floor(maxW / perEm)));
  const fitted = fitText(text, maxW, size * 1.06);
  return { size, text: fitted === '' ? text : fitted };
}

// ── The copy (pure description, drawn by `applyCopy`) ───────────────────────────────────────────────────────────────

export interface CopyNode {
  tag: 'div' | 'span';
  attrs: Record<string, string>;
  text?: string;
  children?: CopyNode[];
}

/**
 * What the word's plane holds: the body, in it the face and `EXTRUDE_LAYERS` depth layers, each a row of the same
 * pieces. The plane's own attributes are the root's. Nothing in it is interactive, focusable or named.
 */
export function copyTree(pieces: readonly string[], layers: number = EXTRUDE_LAYERS): CopyNode {
  const step = EXTRUDE_DEPTH / Math.max(1, layers);
  const row = (cls: string, depth: number): CopyNode => ({
    tag: 'div',
    attrs: {
      class: cls,
      ...(depth > 0 ? { style: `transform:translateZ(-${+(depth * step).toFixed(2)}px)` } : {}),
    },
    children: pieces.map((text) => ({ tag: 'span', attrs: { class: 'fly-hd-ch', dir: 'auto' }, text })),
  });
  const rows: CopyNode[] = [row('fly-hd-layer fly-hd-face', 0)];
  for (let k = 1; k <= layers; k += 1) rows.push(row('fly-hd-layer fly-hd-depth', k));
  return {
    tag: 'div',
    attrs: { class: 'fly-plane fly-hd', 'aria-hidden': 'true', dir: 'auto' },
    children: [{ tag: 'div', attrs: { class: 'fly-hd-body' }, children: rows }],
  };
}

const escapeHtml = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const escapeAttr = (s: string): string => escapeHtml(s).replace(/"/g, '&quot;');

/** The copy as markup (what the render test reads). */
export function copyMarkup(node: CopyNode): string {
  const attrs = Object.entries(node.attrs)
    .map(([k, v]) => ` ${k}="${escapeAttr(v)}"`)
    .join('');
  const inner = (node.children ?? []).map(copyMarkup).join('') + (node.text === undefined ? '' : escapeHtml(node.text));
  return `<${node.tag}${attrs}>${inner}</${node.tag}>`;
}

/** The part of a document the builder needs. */
interface Doc {
  createElement(tag: string): HTMLElement;
}

function build(doc: Doc, node: CopyNode): HTMLElement {
  const el = doc.createElement(node.tag);
  for (const [k, v] of Object.entries(node.attrs)) el.setAttribute(k, v);
  if (node.text !== undefined) el.textContent = node.text;
  for (const child of node.children ?? []) el.appendChild(build(doc, child));
  return el;
}

/** Draws the copy into the plane's element: its root's attributes onto it, its children inside. */
export function applyCopy(el: HTMLElement, node: CopyNode): void {
  const doc = el.ownerDocument as unknown as Doc;
  for (const [k, v] of Object.entries(node.attrs)) el.setAttribute(k, v);
  el.replaceChildren(...(node.children ?? []).map((c) => build(doc, c)));
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Word {
  key: string;
  cand: Candidate;
  plane: DrawingPlane;
  foot: DrawingPlane | null;
  el: HTMLElement;
  body: HTMLElement;
  /** Letters, per layer: `letters[layer][i]`. */
  letters: HTMLElement[][];
  pieces: string[];
  /** Depth layers it was built with (`layersFor` its tier). */
  layers: number;
  rect: DocRect;
  size: number;
  /** 0 lying .. 1 standing, eased. */
  stand: number;
  spring: Spring;
  lean: number;
  wave: { t0: number; origin: number } | null;
  waveOn: boolean;
  /** What was last written, to skip a write that changes nothing. */
  poseKey: string;
  bodyKey: string;
  opacityKey: string;
  footKey: string;
  /** Where the word's standing box is on the screen, viewport px, and its centre. */
  box: Box;
  centre: { x: number; y: number };
  hidden: boolean;
}

let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
const words = new Map<string, Word>();
let pointer: { x: number; y: number } | null = null;
let clickAt: { x: number; y: number } | null = null;
let offs: Array<() => void> = [];
let hatchSeq = 0;

/**
 * How far the word stands up relative to the sheet beneath it: `π/2 − φ`, so that it is upright in the world wherever the
 * sheet is (the engine's `stand` is measured from the sheet, and where the far sheet has curled up toward the wall a
 * further quarter turn would lay the word over backward, edge-on to the camera). Flat, `φ` is 0 and this is `π/2`.
 */
export function uprightStand(slope: number): number {
  return Math.min(HALF_PI, Math.max(0, HALF_PI - slope));
}

/** The word's standing box on the screen, from its corners at the stand `s` (rad) it would have, and its centre. */
function projectBox(f: FrameContext, w: Word, s: number): void {
  const { x, w: ww, y, h } = w.rect;
  const yBase = y + h;
  const depth = EXTRUDE_DEPTH;
  const cs = Math.cos(s);
  const sn = Math.sin(s);
  let l = Number.POSITIVE_INFINITY;
  let t = Number.POSITIVE_INFINITY;
  let r = Number.NEGATIVE_INFINITY;
  let b = Number.NEGATIVE_INFINITY;
  const take = (p: Projection): void => {
    l = Math.min(l, p.x);
    r = Math.max(r, p.x);
    t = Math.min(t, p.y);
    b = Math.max(b, p.y);
  };
  for (const px of [x, x + ww]) {
    take(f.geometry.project(px, yBase, TITLE_FLOAT, f.cam, f.vp));
    take(f.geometry.project(px, yBase - h * cs, TITLE_FLOAT + h * sn, f.cam, f.vp));
    take(f.geometry.project(px, yBase - depth * sn - h * cs, TITLE_FLOAT - depth * cs + h * sn, f.cam, f.vp));
  }
  w.box = { l, t, r, b };
  const c = f.geometry.project(x + ww / 2, yBase - (h / 2) * cs, TITLE_FLOAT + (h / 2) * sn, f.cam, f.vp);
  w.centre = { x: c.x, y: c.y };
}

/** True when the word, stood up, would meet the reading line's rows. */
function blockedByReading(f: FrameContext, w: Word, reading: readonly Plane[]): boolean {
  if (!Number.isFinite(w.box.l + w.box.t + w.box.r + w.box.b)) return false;
  for (const p of reading) {
    let l = Number.POSITIVE_INFINITY;
    let t = Number.POSITIVE_INFINITY;
    let r = Number.NEGATIVE_INFINITY;
    let b = Number.NEGATIVE_INFINITY;
    for (const [x, y] of [
      [p.rect.x, p.rect.y],
      [p.rect.x + p.rect.w, p.rect.y],
      [p.rect.x, p.rect.y + p.rect.h],
      [p.rect.x + p.rect.w, p.rect.y + p.rect.h],
    ] as const) {
      const q = f.geometry.project(x, y, 0, f.cam, f.vp);
      l = Math.min(l, q.x);
      r = Math.max(r, q.x);
      t = Math.min(t, q.y);
      b = Math.max(b, q.y);
    }
    if (overlaps(w.box, { l, t, r, b }, READ_SLACK)) return true;
  }
  return false;
}

/** A plane's own text: the title's `h1`, an `h2`'s text; a smaller heading (`h3`, `h4`) does not stand (26 owns more). */
function textOfPlane(p: Plane): string {
  const el = p.el;
  if (p.kind === 'heading' && el.tagName !== 'H2') return '';
  const h1 = p.kind === 'title' && el.tagName !== 'H1' ? el.querySelector('h1') : null;
  return (h1 ?? el).textContent ?? '';
}

/** The motion a word carries over when it is built again (a tier change rebuilds its layers mid-flight). */
type Carry = Pick<Word, 'stand' | 'spring' | 'lean'>;

function makeWord(c: FamilyContext, f: FrameContext, cand: Candidate, carry: Carry | null = null): Word | null {
  const strip = f.strip;
  const stripW = strip.right - strip.left;
  if (stripW <= 0) return null;
  const maxW = stripW * WORD_SHARE;
  const fit = fitWord(cand.text, maxW, f.vp.phone);
  const pieces = piecesOf(fit.text);
  if (pieces.length === 0) return null;
  const w = Math.min(maxW, Math.max(fit.size, Math.ceil(textWidth(fit.text, fit.size) * 1.06)));
  const h = Math.round(fit.size * LINE);
  const rect: DocRect = { x: Math.round((strip.left + strip.right) / 2 - w / 2), y: cand.y - h, w: Math.round(w), h };
  const plane = c.plane({ layer: 'margin', kind: 'div', rect, pose: { stand: 0, lift: 0 } });
  const el = plane.el as HTMLElement;
  const layers = layersFor(f.tier);
  applyCopy(el, copyTree(pieces, layers));
  el.style.fontSize = `${fit.size}px`;
  el.style.lineHeight = `${h}px`;
  el.style.opacity = '0';
  const body = el.firstElementChild as HTMLElement;
  const letters = Array.from(body.children, (row) => Array.from(row.children) as HTMLElement[]);
  const word: Word = {
    key: cand.key,
    cand,
    plane,
    foot: null,
    el,
    body,
    letters,
    pieces,
    layers,
    rect,
    size: fit.size,
    stand: carry?.stand ?? 0,
    spring: carry ? { ...carry.spring } : { x: 1, v: 0 },
    lean: carry?.lean ?? 0,
    wave: null,
    waveOn: false,
    poseKey: '',
    bodyKey: '',
    opacityKey: '0',
    footKey: '',
    box: { l: 0, t: 0, r: 0, b: 0 },
    centre: { x: 0, y: 0 },
    hidden: false,
  };
  makeFoot(c, word, f.vp.rtl);
  return word;
}

/** The hatched footprint: the wall's base and where the key light throws it, 07's hatching, lying in the `under` layer. */
function makeFoot(c: FamilyContext, w: Word, rtl: boolean): void {
  const off = footprintOffset(TITLE_LIFT, rtl);
  const depth = EXTRUDE_DEPTH;
  const hull = footprintHull(w.rect.w, depth, off.x, off.y);
  const xs = hull.map((p) => p[0]);
  const ys = hull.map((p) => p[1]);
  const x0 = Math.floor(Math.min(...xs));
  const y0 = Math.floor(Math.min(...ys));
  const rect: DocRect = {
    x: w.rect.x + x0,
    y: w.rect.y + w.rect.h - depth + y0,
    w: Math.ceil(Math.max(...xs)) - x0,
    h: Math.ceil(Math.max(...ys)) - y0,
  };
  const foot = c.plane({ layer: 'under', kind: 'svg', rect });
  const svg = foot.el as unknown as SVGSVGElement;
  svg.setAttribute('class', 'fly-plane fly-hd-foot');
  svg.style.opacity = '0';
  const doc = svg.ownerDocument;
  const id = `fly-hd-hatch-${++hatchSeq}`;
  const defs = doc.createElementNS(SVG_NS, 'defs');
  const pattern = doc.createElementNS(SVG_NS, 'pattern');
  pattern.setAttribute('id', id);
  pattern.setAttribute('patternUnits', 'userSpaceOnUse');
  pattern.setAttribute('width', '6');
  pattern.setAttribute('height', '6');
  pattern.setAttribute('patternTransform', `rotate(${rtl ? -45 : 45})`);
  const line = doc.createElementNS(SVG_NS, 'line');
  line.setAttribute('class', 'fly-hatch-line');
  line.setAttribute('x1', '0.5');
  line.setAttribute('y1', '0');
  line.setAttribute('x2', '0.5');
  line.setAttribute('y2', '6');
  pattern.appendChild(line);
  defs.appendChild(pattern);
  svg.appendChild(defs);
  const poly = doc.createElementNS(SVG_NS, 'polygon');
  poly.setAttribute('class', 'fly-hd-foot-area');
  poly.setAttribute('points', hull.map((p) => `${p[0] - x0},${p[1] - y0}`).join(' '));
  poly.setAttribute('fill', `url(#${id})`);
  svg.appendChild(poly);
  w.foot = foot;
}

function drop(w: Word): void {
  w.foot?.remove();
  w.plane.remove();
}

function setWaveLifts(w: Word, u: number, origin: number): void {
  const n = w.pieces.length;
  for (let i = 0; i < n; i += 1) {
    const lift = waveLift(i, origin, n, u);
    const value = lift === 0 ? '' : `translateY(${(-lift).toFixed(2)}px)`;
    for (const row of w.letters) {
      const ch = row[i];
      if (ch && ch.style.transform !== value) ch.style.transform = value;
    }
  }
}

function clearWave(w: Word): void {
  for (const row of w.letters) for (const ch of row) if (ch.style.transform !== '') ch.style.transform = '';
  w.waveOn = false;
}

/** A click on the floor sets the nearest standing word's letters moving, from the letter nearest the click. */
function startWave(f: FrameContext, at: { x: number; y: number }): void {
  let best: Word | null = null;
  let bestD = Number.POSITIVE_INFINITY;
  for (const w of words.values()) {
    if (w.stand < 0.5 || w.hidden) continue;
    const d = Math.hypot(at.x - w.centre.x, at.y - w.centre.y);
    if (d < bestD) {
      bestD = d;
      best = w;
    }
  }
  if (!best) return;
  const span = best.box.r - best.box.l;
  const k = span > 0 ? Math.max(0, Math.min(1, (at.x - best.box.l) / span)) : 0.5;
  const n = best.pieces.length;
  const rtl = f.vp.rtl && n > 1;
  const idx = Math.min(n - 1, Math.floor((rtl ? 1 - k : k) * n));
  best.wave = { t0: f.now, origin: idx };
}

function step(f: FrameContext, w: Word, reading: readonly Plane[]): boolean {
  let moving = false;
  const rise = f.cam.rise;
  const full = uprightStand(f.geometry.ribbonAt(w.cand.y, f.cam, f.vp).angle);
  projectBox(f, w, full * rise);
  const far = !f.vp.phone || farEnough(w.box.b, f.cam.focusY - f.vp.scrollY, f.vp.h);
  const blocked =
    !far ||
    blockedByReading(f, w, reading) ||
    (guard?.blocked(w.key, f, { x: w.rect.x, y: w.rect.y, w: w.rect.w, h: w.rect.h }) ?? false);
  const target = blocked ? 0 : 1;
  if (w.stand !== target) {
    const dir = target > w.stand ? 1 : -1;
    w.stand = Math.min(1, Math.max(0, w.stand + (dir * f.dt) / (STAND_MS / 1000)));
    if (f.dt <= 0) w.stand = target;
    if (w.stand !== target) moving = true;
  }

  // The arrival: the spin starts once the scene has risen, and settles by the spring.
  if (rise >= 0.5 && (w.spring.x !== 0 || w.spring.v !== 0)) {
    w.spring = springStep(w.spring, f.dt);
    if (w.spring.x !== 0 || w.spring.v !== 0) moving = true;
  }

  // The lean toward the pointer (a fine pointer only; a touch has no hover).
  const leanTo = f.vp.coarse ? 0 : leanTarget(pointer, w.centre, f.vp.w, f.vp.h);
  if (w.lean !== leanTo) {
    w.lean = easeTo(w.lean, leanTo, f.dt);
    if (w.lean !== leanTo) moving = true;
  }

  // The wave.
  if (w.wave) {
    const u = (f.now - w.wave.t0) / WAVE_MS;
    if (u >= 1) {
      w.wave = null;
      clearWave(w);
    } else {
      setWaveLifts(w, u, w.wave.origin);
      w.waveOn = true;
      moving = true;
    }
  }

  // Writes.
  const s = w.stand * rise;
  const stand = full * s;
  const lift = TITLE_FLOAT * s;
  const poseKey = `${stand.toFixed(4)}|${lift.toFixed(2)}`;
  if (poseKey !== w.poseKey) {
    w.poseKey = poseKey;
    w.plane.setPose({ stand, lift });
    moving = true;
  }
  const spinDeg = -90 * w.spring.x;
  const yawDeg = w.lean / DEG;
  const bodyKey = `${spinDeg.toFixed(2)}|${yawDeg.toFixed(2)}`;
  if (bodyKey !== w.bodyKey) {
    w.bodyKey = bodyKey;
    const deg = spinDeg + yawDeg;
    w.body.style.transform = deg === 0 ? '' : `rotateY(${deg.toFixed(2)}deg)`;
  }
  // A word lying down fades (it would lie over the last rows of the section before); one still spinning in is edge-on.
  const visible =
    Math.min(1, Math.max(0, (w.stand - 0.2) / 0.6)) * Math.min(1, rise * 2) * Math.max(0, 1 - w.spring.x * 0.9);
  const opacityKey = visible.toFixed(3);
  if (opacityKey !== w.opacityKey) {
    w.opacityKey = opacityKey;
    w.el.style.opacity = visible === 1 ? '' : opacityKey;
    if (w.foot) (w.foot.el as unknown as HTMLElement).style.opacity = visible === 1 ? '' : opacityKey;
  }
  w.hidden = visible <= 0;
  return moving;
}

function sync(c: FamilyContext, f: FrameContext): boolean {
  const cands = candidatesOf(f.bands, f.planes, textOfPlane);
  const picked = pickWords(cands, f.vp, f.cam.focusY, new Set(words.keys()));
  const want = new Set(picked.map((p) => p.key));
  const layers = layersFor(f.tier);
  const carried = new Map<string, Carry>();
  for (const [key, w] of words) {
    const stillThere = picked.find((p) => p.key === key);
    if (!stillThere || stillThere.text !== w.cand.text || Math.abs(stillThere.y - w.cand.y) > 0.5) {
      drop(w);
      words.delete(key);
      guard?.forget(key);
    } else if (w.layers !== layers) {
      // The tier moved: the same word is built again with its new depth, keeping where it is in its motion.
      carried.set(key, { stand: w.stand, spring: w.spring, lean: w.lean });
      drop(w);
      words.delete(key);
    }
  }
  for (const cand of picked) {
    if (words.has(cand.key) || !want.has(cand.key)) continue;
    const made = makeWord(c, f, cand, carried.get(cand.key) ?? null);
    if (made) words.set(cand.key, made);
  }
  const reading = readingPlanes(f.planes, f.cam.focusY);
  if (clickAt) {
    const at = clickAt;
    clickAt = null;
    startWave(f, at);
  }
  let moving = false;
  for (const w of words.values()) if (step(f, w, reading)) moving = true;
  return moving;
}

export const family: DrawingFamily = {
  id: 'headings',
  minTier: 1,
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    offs = [
      c.on('pointer', (e) => {
        const p = e as PointerEvent;
        pointer = p.pointerType === 'touch' ? null : { x: p.clientX, y: p.clientY };
      }),
      c.on('sheet-click', (e) => {
        clickAt = { x: e.clientX, y: e.clientY };
        c.request('physics');
      }),
    ];
  },
  layout(f) {
    guard?.sample(f.vp.h);
  },
  frame(f) {
    const c = ctx;
    if (!c) return false;
    return sync(c, f);
  },
  unmount() {
    for (const off of offs) off();
    offs = [];
    for (const w of words.values()) drop(w);
    words.clear();
    pointer = null;
    clickAt = null;
    guard = null;
    ctx = null;
  },
};

/** Test hook: the words the family holds. */
export function __words(): ReadonlyMap<
  string,
  Pick<Word, 'key' | 'stand' | 'spring' | 'lean' | 'pieces' | 'rect' | 'layers'>
> {
  return words;
}
