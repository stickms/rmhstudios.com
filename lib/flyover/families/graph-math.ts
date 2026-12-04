/**
 * What the node graphs and the map share (Sprint 16, 15; REF-F34, F35, E20, E21): a spring a node is pulled on, a
 * seeded packing that places dots the same way every visit, the local map between plane pixels and viewport pixels a
 * drag needs, the exponential plot's numbers, and the one list of nodes both families publish for the game (22).
 *
 * Pure and framework-free (no DOM, no clock): the families draw, this module decides. Everything here moves in plane
 * pixels (the drawing plane's own), and a node's position is its rest place plus a displacement the spring owns.
 */
import { DRAG_SLOP, GRAPH_DAMPING, GRAPH_KICK, GRAPH_STIFFNESS } from '../constants';
import type { DocRect, FamilyContext, HitRegion, MarginRequest, MarginSlot } from '../types';

// ── Seeds ───────────────────────────────────────────────────────────────────────────────────────────────────────────

/** A 32-bit FNV-1a hash of a string: the seed of everything that must look the same on every visit. */
export function hash32(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i += 1) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/** mulberry32: a small seeded generator, 0 ≤ n < 1. */
export function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

// ── The spring ──────────────────────────────────────────────────────────────────────────────────────────────────────

/** A node's displacement from its rest place, px, and its velocity, px/s. */
export interface Spring {
  x: number;
  y: number;
  vx: number;
  vy: number;
}
export const newSpring = (): Spring => ({ x: 0, y: 0, vx: 0, vy: 0 });

/** Integration step, s: small enough that stiffness 150 is stable and accurate at any frame rate. */
const SUBSTEP = 1 / 240;
/** One kick's unit speed, px/s: `GRAPH_KICK` of them is a hover's impulse. */
export const KICK_SPEED = 80;
/** At rest below this displacement (px) and speed (px/s). */
const REST_EPS = 0.04;
/** A pulled node never leaves this far from its rest place, as a multiple of the graph's radius. */
export const MAX_PULL = 1.1;

/** Advances the spring `dt` s toward a target displacement (a node follows its parent's: the hub's pull moves its dots). */
export function springStep(
  s: Spring,
  tx: number,
  ty: number,
  dt: number,
  stiffness: number = GRAPH_STIFFNESS,
  damping: number = GRAPH_DAMPING,
): void {
  let left = Math.max(0, dt);
  while (left > 1e-9) {
    const h = Math.min(SUBSTEP, left);
    left -= h;
    s.vx += (-stiffness * (s.x - tx) - damping * s.vx) * h;
    s.vy += (-stiffness * (s.y - ty) - damping * s.vy) * h;
    s.x += s.vx * h;
    s.y += s.vy * h;
  }
}

export function springSettled(s: Spring, tx = 0, ty = 0): boolean {
  return (
    Math.abs(s.x - tx) < REST_EPS &&
    Math.abs(s.y - ty) < REST_EPS &&
    Math.abs(s.vx) < REST_EPS * 4 &&
    Math.abs(s.vy) < REST_EPS * 4
  );
}

/** Puts a settled spring exactly at rest, so a still picture is exactly the rest picture. */
export function springRest(s: Spring, tx = 0, ty = 0): void {
  s.x = tx;
  s.y = ty;
  s.vx = 0;
  s.vy = 0;
}

/** A hover's kick: an impulse along the unit vector (ux, uy). */
export function kickSpring(s: Spring, ux: number, uy: number, kick: number = GRAPH_KICK): void {
  const len = Math.hypot(ux, uy) || 1;
  s.vx += (ux / len) * kick * KICK_SPEED;
  s.vy += (uy / len) * kick * KICK_SPEED;
}

/** The farthest a kick of `kick` carries a node from rest, px (the first peak of the underdamped spring). */
export function kickReach(kick: number = GRAPH_KICK): number {
  const w0 = Math.sqrt(GRAPH_STIFFNESS);
  const zeta = GRAPH_DAMPING / (2 * w0);
  const wd = w0 * Math.sqrt(1 - zeta * zeta);
  const tPeak = Math.atan(wd / (zeta * w0)) / wd;
  return ((kick * KICK_SPEED) / wd) * Math.exp(-zeta * w0 * tPeak) * Math.sin(wd * tPeak);
}

/** Holds a pulled displacement inside `MAX_PULL` radii. */
export function clampPull(x: number, y: number, radius: number): { x: number; y: number } {
  const max = Math.max(8, radius * MAX_PULL);
  const len = Math.hypot(x, y);
  if (len <= max) return { x, y };
  return { x: (x / len) * max, y: (y / len) * max };
}

// ── The seeded packing ──────────────────────────────────────────────────────────────────────────────────────────────

export interface Pt {
  x: number;
  y: number;
}

/**
 * `n` points inside a disc of radius `outer` around (0, 0), spread by best-candidate sampling: each point takes, from
 * `CANDIDATES` seeded tries, the one farthest from every point placed so far, so the packing is even and, for one seed,
 * the same on every visit. `avoid` keeps a region clear (the hub, its label); a point is never placed inside it unless
 * no candidate is outside.
 */
const CANDIDATES = 24;
export function packDots(n: number, seed: number, outer: number, avoid?: (p: Pt) => boolean): Pt[] {
  const rand = seeded(seed);
  const out: Pt[] = [];
  for (let i = 0; i < n; i += 1) {
    let best: Pt | null = null;
    let bestScore = -1;
    for (let c = 0; c < CANDIDATES; c += 1) {
      const angle = rand() * Math.PI * 2;
      const radius = Math.sqrt(0.08 + rand() * 0.92) * outer;
      const p = { x: Math.cos(angle) * radius, y: Math.sin(angle) * radius };
      const blocked = avoid?.(p) === true;
      let nearest = Math.hypot(p.x, p.y);
      for (const q of out) nearest = Math.min(nearest, Math.hypot(p.x - q.x, p.y - q.y));
      const score = blocked ? nearest - outer * 4 : nearest;
      if (score > bestScore) {
        bestScore = score;
        best = p;
      }
    }
    out.push(best ?? { x: 0, y: 0 });
  }
  return out;
}

// ── Who wrote a row ─────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * Where a post row prints its author: the plane contract's own markers, the `data-slot="author-name"` the feed row puts
 * on its name (`components/feed/FeedRow.tsx`) and a surface's `data-fly-label`. Never a class or tag guess: a row
 * without a marker is not a person's post.
 */
export const AUTHOR_SELECTOR = "[data-slot='author-name'], [data-fly-label]";

/** The author's display name of a row, as the row prints it (the text the callouts show), or null for a card. */
export function authorOf(el: {
  querySelector(selector: string): { textContent: string | null } | null;
}): string | null {
  const text = (el.querySelector(AUTHOR_SELECTOR)?.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 80);
  return text === '' ? null : text;
}

// ── Authors in a band ───────────────────────────────────────────────────────────────────────────────────────────────

export interface AuthorRow {
  id: number;
  /** Index into the frame's bands. */
  band: number;
  /** `meta.label`, the author's name for a post. */
  label: string | undefined;
  /** True for a row that is a person's post (an author name slot), not an article card. */
  authored: boolean;
  y: number;
}
export interface Author {
  name: string;
  /** The author's first row in the band: where a click takes the reader. */
  rowId: number;
}
/** Most dots one station graph carries. */
export const MAX_AUTHORS = 12;
/** Most station graphs in the window. */
export const MAX_GRAPHS = 3;

/** The distinct authors of a band in the order they first appear, up to `cap`, each with the row it first posted. */
export function distinctAuthors(rows: readonly AuthorRow[], band: number, cap: number = MAX_AUTHORS): Author[] {
  const seen = new Set<string>();
  const out: Author[] = [];
  const own = rows.filter((r) => r.band === band && r.authored && r.label !== undefined && r.label !== '');
  own.sort((a, b) => a.y - b.y);
  for (const r of own) {
    const name = r.label as string;
    if (seen.has(name)) continue;
    seen.add(name);
    out.push({ name, rowId: r.id });
    if (out.length >= cap) break;
  }
  return out;
}

/** The bands whose start is in the window, at most `MAX_GRAPHS`, nearest to the middle of the viewport first. */
export function stationsInWindow<T extends { start: number }>(
  bands: readonly T[],
  lo: number,
  hi: number,
  focus: number,
  cap: number = MAX_GRAPHS,
): T[] {
  return bands
    .filter((b) => b.start >= lo && b.start <= hi)
    .sort((a, b) => Math.abs(a.start - focus) - Math.abs(b.start - focus))
    .slice(0, cap)
    .sort((a, b) => a.start - b.start);
}

// ── Click versus drag ───────────────────────────────────────────────────────────────────────────────────────────────

/** True when a gesture that moved (dx, dy) px is a drag; the hit module swallows the click of exactly these. */
export function isDrag(dx: number, dy: number): boolean {
  return Math.hypot(dx, dy) > DRAG_SLOP;
}

// ── Plane pixels and viewport pixels ────────────────────────────────────────────────────────────────────────────────

export type ProjectFn = (x: number, y: number, lift: number) => { x: number; y: number };
/** dv = J·dl: how a step in plane px moves on the screen, at one point. */
export interface Jacobian {
  a: number;
  b: number;
  c: number;
  d: number;
}

export function localJacobian(project: ProjectFn, x: number, y: number, lift: number): Jacobian {
  const o = project(x, y, lift);
  const px = project(x + 1, y, lift);
  const py = project(x, y + 1, lift);
  return { a: px.x - o.x, c: px.y - o.y, b: py.x - o.x, d: py.y - o.y };
}

/** The plane step that moves the screen by (dvx, dvy): the inverse of the jacobian; a degenerate one gives no step. */
export function solveLocal(j: Jacobian, dvx: number, dvy: number): Pt {
  const det = j.a * j.d - j.b * j.c;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-9) return { x: 0, y: 0 };
  return { x: (j.d * dvx - j.b * dvy) / det, y: (-j.c * dvx + j.a * dvy) / det };
}

/**
 * Where, in a lifted plane's own pixels, the point lies that appears at the foot of a stem: the ground point under
 * (x, y) seen on the screen, expressed in the lifted plane. A stem drawn from (x, y) to this ends on the ground.
 */
export function stemOffset(project: ProjectFn, x: number, y: number, lift: number): Pt {
  const top = project(x, y, lift);
  const foot = project(x, y, 0);
  return solveLocal(localJacobian(project, x, y, lift), foot.x - top.x, foot.y - top.y);
}

// ── A node as a hit region ──────────────────────────────────────────────────────────────────────────────────────────

export interface PullSpec {
  id: string;
  /** The node's centre on the screen now, viewport px, or null when it is not drawn. */
  screen(near?: Pt): Pt | null;
  /** The jacobian at the node (plane px → viewport px), or null when none can be taken. */
  jacobian(): Jacobian | null;
  spring: Spring;
  /** Hit radius, px (larger for a coarse pointer). */
  radius(): number;
  /** The graph's own radius, which bounds a pull. */
  reach(): number;
  onHover(inside: boolean): void;
  /** A click that was not a drag. */
  onClick(): void;
  /** The node moved or was let go: ask for physics frames. */
  wake(): void;
  setDragging(dragging: boolean): void;
}

/** A draggable node: pulled by the pointer, let go to spring back, clicked to be followed. A drag swallows its click. */
export function pullRegion(spec: PullSpec): HitRegion {
  let start: { x: number; y: number; sx: number; sy: number; j: Jacobian | null } | null = null;
  let far = false;
  return {
    id: spec.id,
    cursor: 'pointer',
    contains(vx, vy) {
      const p = spec.screen({ x: vx, y: vy });
      return p !== null && Math.hypot(vx - p.x, vy - p.y) <= spec.radius();
    },
    onDown(e) {
      start = { x: e.clientX, y: e.clientY, sx: spec.spring.x, sy: spec.spring.y, j: spec.jacobian() };
      far = false;
      spec.spring.vx = 0;
      spec.spring.vy = 0;
      spec.setDragging(true);
      return true;
    },
    onMove(e) {
      if (!start) return;
      const dx = e.clientX - start.x;
      const dy = e.clientY - start.y;
      if (isDrag(dx, dy)) far = true;
      if (!far) return;
      const step = start.j ? solveLocal(start.j, dx, dy) : { x: dx, y: dy };
      const to = clampPull(start.sx + step.x, start.sy + step.y, spec.reach());
      spec.spring.x = to.x;
      spec.spring.y = to.y;
      spec.spring.vx = 0;
      spec.spring.vy = 0;
      spec.wake();
    },
    onUp() {
      const was = start;
      start = null;
      spec.setDragging(false);
      spec.wake();
      if (was && !far) spec.onClick();
      far = false;
    },
    onHover(inside) {
      spec.onHover(inside);
    },
  };
}

/**
 * Where a drawn element is on the screen: the projection's estimate until the pointer is near it, then the element's own
 * box (the projection and the matrix the browser draws with differ by a few px, which is more than a 3 px dot).
 */
export function refine(estimate: Pt, near: Pt | undefined, el: { getBoundingClientRect?(): DOMRect } | null): Pt {
  if (!near || !el || typeof el.getBoundingClientRect !== 'function') return estimate;
  if (Math.hypot(near.x - estimate.x, near.y - estimate.y) > 48) return estimate;
  const r = el.getBoundingClientRect();
  return r.width > 0 || r.height > 0 ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : estimate;
}

// ── Margins ─────────────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * Every ask on the margin column's side (`end`) first, then on the sidebar's (`start`). On a desktop the sidebar is a
 * column from top to bottom, so the margin column's free space (below its lists, above its dock) and the far field
 * beyond it are where a drawing fits; the start side is the last resort.
 */
export function onBothSides(asks: readonly MarginRequest[]): MarginRequest[] {
  return [...asks.map((a) => ({ ...a, side: 'end' as const })), ...asks.map((a) => ({ ...a, side: 'start' as const }))];
}

/**
 * The first of `asks` the margins grant whose room `clear` accepts (its projection keeps out of chrome, P-7), with the ask
 * that won it. Every slot tried and refused is given back, so a search leaves nothing reserved but its answer.
 */
export function seat(
  c: FamilyContext,
  asks: readonly MarginRequest[],
  clear: (rect: DocRect, ask: MarginRequest) => boolean,
): { slot: MarginSlot; ask: MarginRequest } | null {
  for (const ask of asks) {
    const slot = c.margins.reserve(ask);
    if (!slot) continue;
    if (clear(slot.rect, ask)) return { slot, ask };
    slot.release();
  }
  return null;
}

/** A drawing whose room meets chrome looks again once the page has scrolled this far (px) or chrome was re-sampled. */
export const RESEAT_PX = 48;
/** Where and against which sample of chrome a drawing last looked for room. */
export interface SeatMemo {
  scrollY: number;
  chrome: number;
}
export function mayReseat(memo: SeatMemo | null, scrollY: number, chrome: number): boolean {
  return memo === null || memo.chrome !== chrome || Math.abs(scrollY - memo.scrollY) >= RESEAT_PX;
}

/**
 * The document rect whose flat projection covers what a plane over `rect` shows when it is lifted by `lift`: the rect
 * grown upward to the row where its lifted top edge appears (a bisection on the projection, which is increasing in y
 * on the visible sheet). Chrome is checked against this, so a floating drawing never reaches up under a list.
 */
export function liftedCover(project: ProjectFn, rect: DocRect, lift: number): DocRect {
  if (lift <= 0) return rect;
  const cx = rect.x + rect.w / 2;
  const target = project(cx, rect.y, lift).y;
  if (Number.isFinite(target) && project(cx, rect.y, 0).y <= target) return rect;
  let lo = rect.y - 4 * lift - 200;
  let hi = rect.y;
  if (!Number.isFinite(target) || project(cx, lo, 0).y >= target) return { ...rect, y: lo, h: rect.y + rect.h - lo };
  for (let i = 0; i < 32 && hi - lo > 0.5; i += 1) {
    const mid = (lo + hi) / 2;
    if (project(cx, mid, 0).y < target) lo = mid;
    else hi = mid;
  }
  const top = Math.floor(lo);
  return { x: rect.x, y: top, w: rect.w, h: rect.y + rect.h - top };
}

// ── Trails ──────────────────────────────────────────────────────────────────────────────────────────────────────────

/** Trail speed: hub-lengths a second. */
export const TRAIL_SPEED = 0.22;
/** Trails a station graph carries. */
export const TRAILS = 4;

/** A trail dot's place along its hairline, from the node (t = 0) to the hub (t = 1). */
export function trailAt(from: Pt, to: Pt, time: number, phase: number): Pt {
  const t = (((time * TRAIL_SPEED + phase) % 1) + 1) % 1;
  return { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t };
}

/** Which of `count` nodes carry the trails: `TRAILS` of them, spread and seeded, each with its own phase. */
export function trailPlan(count: number, seed: number): Array<{ node: number; phase: number }> {
  if (count <= 0) return [];
  const rand = seeded(seed ^ 0x7ea11);
  const n = Math.min(TRAILS, count);
  const out: Array<{ node: number; phase: number }> = [];
  for (let i = 0; i < n; i += 1) out.push({ node: Math.floor((i * count) / n), phase: rand() });
  return out;
}

// ── The exponential plot ────────────────────────────────────────────────────────────────────────────────────────────

/** The plot's x range: `y = bˣ` on [0, PLOT_X_MAX], and the rows it numbers. */
export const PLOT_X_MAX = 3;
export const PLOT_NODES = 11;
export const PLOT_BASES: ReadonlyArray<{ id: '2' | 'e' | '3'; base: number }> = [
  { id: '2', base: 2 },
  { id: 'e', base: Math.E },
  { id: '3', base: 3 },
];

/** A curve in plot px (origin top-left, y down), scaled so the steepest curve ends at the plot's top. */
export function plotCurve(base: number, w: number, h: number, steps = 36): Pt[] {
  const top = 3 ** PLOT_X_MAX;
  const out: Pt[] = [];
  for (let i = 0; i <= steps; i += 1) {
    const x = (PLOT_X_MAX * i) / steps;
    out.push({ x: (x / PLOT_X_MAX) * w, y: h - (base ** x / top) * h });
  }
  return out;
}

/** The nodes `01`–`11` on `eˣ`, evenly spaced along x, in plot px. */
export function plotNodes(w: number, h: number, n: number = PLOT_NODES): Pt[] {
  const top = 3 ** PLOT_X_MAX;
  const out: Pt[] = [];
  for (let i = 0; i < n; i += 1) {
    const x = (PLOT_X_MAX * (i + 0.5)) / n;
    out.push({ x: (x / PLOT_X_MAX) * w, y: h - (Math.E ** x / top) * h });
  }
  return out;
}

/** A path through points, one decimal. */
export function pathOf(points: readonly Pt[]): string {
  return points
    .map((p, i) => `${i === 0 ? 'M' : 'L'}${Math.round(p.x * 10) / 10} ${Math.round(p.y * 10) / 10}`)
    .join('');
}

/** "01"…"11" in the page's numerals: a zero in front of a single digit, both through the locale's formatter. */
export function numeral(i: number, format: (n: number) => string): string {
  return i < 10 ? `${format(0)}${format(i)}` : format(i);
}

/** The first `n` rows in document order, each tied to the node of its position. */
export function tieRows<T extends { y: number }>(
  rows: readonly T[],
  n: number = PLOT_NODES,
): Array<{ node: number; row: T }> {
  return [...rows]
    .sort((a, b) => a.y - b.y)
    .slice(0, n)
    .map((row, node) => ({ node, row }));
}

// ── The nodes the game reads ────────────────────────────────────────────────────────────────────────────────────────

/** One node's resting place on the page, document px (22 eats these). */
export interface SharedNode {
  id: string;
  x: number;
  y: number;
  r: number;
  kind: 'hub' | 'author' | 'item';
}
export interface NodesShare {
  version: number;
  nodes: SharedNode[];
}

const published = new Map<string, SharedNode[]>();
let version = 0;

/** Publishes one family's nodes; the share holds both families' (`ctx.share('nodes', …)`). */
export function publishNodes(c: FamilyContext, owner: string, nodes: readonly SharedNode[]): void {
  if (nodes.length === 0) published.delete(owner);
  else published.set(owner, [...nodes]);
  version += 1;
  const all: SharedNode[] = [];
  for (const list of published.values()) all.push(...list);
  const share: NodesShare = { version, nodes: all };
  c.share('nodes', all.length === 0 ? undefined : share);
}

/** Forgets one family's nodes (unmount) without touching the other's. */
export function forgetNodes(c: FamilyContext, owner: string): void {
  publishNodes(c, owner, []);
}

// ── Thumbnails ──────────────────────────────────────────────────────────────────────────────────────────────────────

/** True when a picture may be drawn: never under the browser's data saver. */
export function thumbnailsAllowed(nav: { connection?: { saveData?: boolean } } | undefined): boolean {
  return nav?.connection?.saveData !== true;
}

// ── Drawing helpers ─────────────────────────────────────────────────────────────────────────────────────────────────

export const SVG_NS = 'http://www.w3.org/2000/svg';
let patternSeq = 0;
export const nextPatternId = (prefix: string): string => `${prefix}-${(patternSeq += 1)}`;

/** An SVG element with attributes. */
export function svgEl(doc: Document, tag: string, attrs: Record<string, string | number> = {}): SVGElement {
  const el = doc.createElementNS(SVG_NS, tag) as SVGElement;
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

export const r1 = (n: number): number => Math.round(n * 10) / 10;
