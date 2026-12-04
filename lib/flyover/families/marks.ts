/**
 * Engineering marks (Sprint 16, feature 13, FR-1; REF-F27, E13). The posts near the reader are annotated like the parts
 * of a drawing: at the start edge of a slab the three axes (`x(t)` at the near corner, `y(t)` at the far one, `z(t)` up
 * from the near one, each a short tick and a name), at its end edge an angle (a 30° sector of 14 px with the slab's
 * current tilt in degrees), and under it a dimension line with end ticks and its width in px at the middle.
 *
 * Where things are drawn is what keeps them off the text (P-7). The axes and the angle lie in the margin lanes beside
 * the strip, on a slot of their own that the lane grants or denies (a slab whose lane is full, or a phone's gutter, is
 * simply left without them); the dimension line lies on the sheet in the `under` layer, below every posed face, so it can
 * only be seen where no row stands in front of it. Notation is upright mono (`t-meta` through the stylesheet): `x(t)`,
 * `y(t)`, `z(t)`, `θ`, `Δx` are not words and are not translated. Ink is the stylesheet's (`--site-border` marks,
 * `--site-text-muted` names), so it follows the edition with nothing to re-read.
 *
 * At most `MAX_MARKED` slabs within one viewport height of the reading row carry marks. They are made when the set
 * changes or the picture is re-measured and fade in over `MARK_FADE_MS`; they come up with the camera's rise. Settled,
 * a frame compares a few numbers and rewrites the one text that follows the slab's tilt.
 */
import { RAISE_DEG } from '../constants';
import type { DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginSlot, Plane } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { textWidth } from './mark-text';
import { isSlabPlane } from './slabs';

// ── The numbers this family owns ────────────────────────────────────────────────────────────────────────────────────
/** At most this many slabs carry marks. */
export const MAX_MARKED = 8;
/** A slab carries marks within this many viewport heights of the reading row (the specification's ±1 H). */
export const MARK_REACH = 1;
/** Marks fade in over this long when a slab gains them, ms. */
export const MARK_FADE_MS = 120;
/** From this tier on (plan §Quality tiers: marks join at 2). */
export const MARK_TIER = 2;
/** The axis ticks are this long, px. */
export const AXIS_TICK = 12;
/** The angle's sector: its radius, px, and its opening, degrees. */
export const ARC_RADIUS = 14;
export const ARC_DEG = 30;
/** The dimension line runs this far below the slab's near edge, px, with end ticks this long (each way). */
export const DIM_OFFSET = 10;
export const DIM_TICK = 4;
/** The lane slots' widths (px): the axes at the start edge, the angle at the end edge. They must be granted whole. */
export const AXIS_LANE_W = 64;
export const ANGLE_LANE_W = 72;
/** Margin priority: above the journey (0) and below the rulers (90), which hug the strip. */
export const MARK_PRIORITY = 40;
/** A slab shorter than this carries only `x(t)` and the angle; one shorter than `Z_MIN_H` has no `z(t)`. */
export const Y_MIN_H = 44;
export const Z_MIN_H = 72;
/** A slab narrower than this draws no dimension line. */
export const DIM_MIN_W = 64;
/** The marks' type size, px (`t-meta`). */
const SIZE = 12;
/** Space between a tick's end and its name, and the inset of a tick from the slot's top and bottom, px. */
const NAME_GAP = 4;
const INSET = 8;
const SVG_NS = 'http://www.w3.org/2000/svg';
const DEG = Math.PI / 180;

// ── Pure helpers (tested in node) ───────────────────────────────────────────────────────────────────────────────────

/** `"{{w}} × {{h}} px"` with its names replaced (a label's template reaches the engine as the catalog wrote it). */
export function fillTemplate(template: string, values: Readonly<Record<string, string>>): string {
  return template.replace(/\{\{\s*([\w.]+)\s*\}\}/g, (whole, name: string) => values[name] ?? whole);
}

const centreDist = (p: Plane, focusY: number): number => Math.abs(p.rect.y + p.rect.h / 2 - focusY);

/** The slabs that carry marks: slab planes within `MARK_REACH` viewport heights of the reading row, nearest first, capped. */
export function markedSlabs(planes: readonly Plane[], focusY: number, vpH: number, cap: number = MAX_MARKED): Plane[] {
  return planes
    .filter((p) => isSlabPlane(p) && centreDist(p, focusY) <= MARK_REACH * vpH)
    .sort((a, b) => centreDist(a, focusY) - centreDist(b, focusY) || a.rect.y - b.rect.y)
    .slice(0, cap);
}

/** A slab's tilt toward the reader, degrees: the sheet's angle under it and the raise's turn about its base edge. */
export function tiltDegrees(angleRad: number, raise: number): number {
  const r = raise < 0 ? 0 : raise > 1 ? 1 : raise;
  return Math.abs(angleRad) / DEG + r * RAISE_DEG;
}

export type LaneSide = 'left' | 'right';
export interface MarkText {
  x: number;
  y: number;
  text: string;
  anchor: 'start' | 'end' | 'middle';
}
export interface MarkShape {
  /** One path: ticks and the sector, in the plane's own px. */
  path: string;
  texts: MarkText[];
}

const n2 = (v: number): number => Math.round(v * 100) / 100;

/**
 * The axes at a slab's start edge, in the lane slot's own px (`w × h`, the slab's height). `side` is which side of the
 * strip the lane lies on, so its inner edge is the slot's right edge for a left lane and its left edge for a right one;
 * ticks and names grow outward from it. `y(t)` and `z(t)` need height to stand clear of `x(t)`.
 */
export function axisShape(w: number, h: number, side: LaneSide, names: { x: string; y: string; z: string }): MarkShape {
  const inner = side === 'left' ? w : 0;
  const dir = side === 'left' ? -1 : 1;
  const anchor = dir < 0 ? 'end' : 'start';
  const nameX = inner + dir * (AXIS_TICK + NAME_GAP);
  const tall = h >= Y_MIN_H;
  const yb = tall ? h - INSET : h / 2;
  const yt = INSET;
  let path = `M${n2(inner)} ${n2(yb)}h${dir * AXIS_TICK}`;
  const texts: MarkText[] = [{ x: n2(nameX), y: n2(yb + SIZE / 3), text: names.x, anchor }];
  if (tall) {
    path += `M${n2(inner)} ${n2(yt)}h${dir * AXIS_TICK}`;
    texts.push({ x: n2(nameX), y: n2(yt + SIZE / 3), text: names.y, anchor });
  }
  if (h >= Z_MIN_H) {
    const zx = inner + dir * (AXIS_TICK / 2);
    path += `M${n2(zx)} ${n2(yb)}v${-(AXIS_TICK + 2)}`;
    texts.push({ x: n2(nameX), y: n2(yb - AXIS_TICK - 2 + SIZE / 3), text: names.z, anchor });
  }
  return { path, texts };
}

/**
 * The angle at a slab's end edge: a sector of `ARC_DEG` degrees and `ARC_RADIUS` px opening up from the sheet's line at
 * the near corner, and its name (`θ 18°`) beyond it when the lane is wide enough for it.
 */
export function angleShape(w: number, h: number, side: LaneSide, name: string): MarkShape {
  const inner = side === 'left' ? w : 0;
  const dir = side === 'left' ? -1 : 1;
  const cy = h >= Y_MIN_H ? h - INSET : h / 2;
  const a = ARC_DEG * DEG;
  const bx = inner + dir * ARC_RADIUS * Math.cos(a);
  const by = cy - ARC_RADIUS * Math.sin(a);
  // Counter-clockwise on the screen is sweep 0 to the right of the strip's lane and 1 to the left of it.
  const sweep = dir > 0 ? 0 : 1;
  const path =
    `M${n2(inner)} ${n2(cy)}h${dir * ARC_RADIUS}` + `A${ARC_RADIUS} ${ARC_RADIUS} 0 0 ${sweep} ${n2(bx)} ${n2(by)}Z`;
  const texts: MarkText[] = [];
  const x = inner + dir * (ARC_RADIUS + NAME_GAP + 2);
  if (name !== '' && textWidth(name, SIZE, true) <= w - ARC_RADIUS - NAME_GAP - 2 - 2) {
    texts.push({ x: n2(x), y: n2(cy), text: name, anchor: dir < 0 ? 'end' : 'start' });
  }
  return { path, texts };
}

/** The dimension line in its plane's px (`w` is the slab's width; the plane is `DIM_PAD` wider on each side). */
export const DIM_PAD = 6;
export function dimShape(w: number, name: string): MarkShape {
  const x0 = DIM_PAD;
  const x1 = DIM_PAD + w;
  const y = DIM_OFFSET;
  const texts: MarkText[] = [];
  let path = `M${x0} ${y - DIM_TICK}v${2 * DIM_TICK}M${x1} ${y - DIM_TICK}v${2 * DIM_TICK}`;
  const room = textWidth(name, SIZE, true) + 12;
  if (name !== '' && w >= room + 24) {
    const mid = DIM_PAD + w / 2;
    path += `M${x0} ${y}H${n2(mid - room / 2)}M${n2(mid + room / 2)} ${y}H${x1}`;
    texts.push({ x: n2(mid), y: y + SIZE / 3, text: name, anchor: 'middle' });
  } else path += `M${x0} ${y}H${x1}`;
  return { path, texts };
}

/** The rectangle the dimension line's plane takes: just under the slab, as wide as it plus the end ticks. */
export function dimRect(rect: DocRect): DocRect {
  return { x: rect.x - DIM_PAD, y: rect.y + rect.h, w: rect.w + 2 * DIM_PAD, h: DIM_OFFSET + SIZE };
}

/** Opacity for a slab's marks: the camera's rise times the fade-in (0 → 1 over `MARK_FADE_MS`), written as it is. */
export function markOpacity(rise: number, now: number, since: number): number {
  const r = rise < 0 ? 0 : rise > 1 ? 1 : rise;
  const f = MARK_FADE_MS <= 0 ? 1 : Math.max(0, Math.min(1, (now - since) / MARK_FADE_MS));
  return Math.round(r * f * 1000) / 1000;
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Lane {
  slot: MarginSlot | null;
  plane: DrawingPlane | null;
  key: string;
}
interface Rec {
  readonly plane: Plane;
  rect: DocRect;
  rtl: boolean;
  /** The axes (start edge) and the angle (end edge). */
  axes: Lane;
  angle: Lane;
  dim: DrawingPlane | null;
  dimKey: string;
  since: number;
  opacity: string;
  deg: number;
}

const REST = { lift: 0, stand: 0, yaw: 0, raise: 0 } as const;
let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
const recs = new Map<number, Rec>();
let sig = '';

function newLane(): Lane {
  return { slot: null, plane: null, key: '' };
}

function reserve(c: FamilyContext, rec: Rec, side: 'start' | 'end', w: number): MarginSlot | null {
  return c.margins.reserve({
    family: 'marks',
    side,
    y: rec.rect.y,
    h: rec.rect.h,
    w,
    minW: w,
    priority: MARK_PRIORITY,
  });
}

function dropLane(lane: Lane): void {
  lane.slot?.release();
  lane.plane?.remove();
  lane.slot = null;
  lane.plane = null;
  lane.key = '';
}

function dropRec(rec: Rec, id: number): void {
  dropLane(rec.axes);
  dropLane(rec.angle);
  rec.dim?.remove();
  rec.dim = null;
  guard?.forget(`${id}:axes`);
  guard?.forget(`${id}:angle`);
}

function sameRect(a: DocRect, b: DocRect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

function paint(el: SVGSVGElement, shape: MarkShape): void {
  const doc = el.ownerDocument;
  el.replaceChildren();
  el.setAttribute('class', 'fly-plane fly-mk');
  const path = doc.createElementNS(SVG_NS, 'path');
  path.setAttribute('class', 'fly-mk-line');
  path.setAttribute('d', shape.path);
  el.appendChild(path);
  for (const t of shape.texts) {
    const node = doc.createElementNS(SVG_NS, 'text') as SVGTextElement;
    node.setAttribute('class', 'fly-mk-text');
    node.setAttribute('x', String(t.x));
    node.setAttribute('y', String(t.y));
    node.setAttribute('direction', 'ltr');
    node.setAttribute('text-anchor', t.anchor);
    node.textContent = t.text;
    el.appendChild(node);
  }
}

function ensurePlane(c: FamilyContext, f: FrameContext, layer: 'margin' | 'under', rect: DocRect): DrawingPlane {
  const plane = c.plane({ layer, kind: 'svg', rect });
  // Posed in this frame already: the engine writes the matrix only from the next one (no flat flash).
  (plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(rect, REST, f.cam, f.vp);
  (plane.el as HTMLElement).style.opacity = '0';
  return plane;
}

function degreesOf(f: FrameContext, rec: Rec): number {
  const centre = rec.rect.y + rec.rect.h / 2;
  const { angle } = f.geometry.ribbonAt(centre, f.cam, f.vp);
  return Math.round(tiltDegrees(angle, rec.plane.pose.raise));
}

/** Re-draw the lanes and the dimension line of one slab for the current picture. */
function draw(c: FamilyContext, f: FrameContext, id: number, rec: Rec): void {
  const strip = f.strip;
  const mid = (strip.left + strip.right) / 2;
  const sideOf = (slot: MarginSlot): LaneSide => (slot.rect.x + slot.rect.w / 2 < mid ? 'left' : 'right');
  rec.deg = degreesOf(f, rec);
  const number = (n: number): string => c.format.number(n);

  const lane = (l: Lane, name: string, build: (r: DocRect, side: LaneSide) => MarkShape): void => {
    const slot = l.slot;
    const r = slot?.rect;
    if (!slot || !r || r.w <= 0 || guard?.blocked(`${id}:${name}`, f, r)) {
      l.plane?.remove();
      l.plane = null;
      l.key = '';
      return;
    }
    const side = sideOf(slot);
    const key = `${r.x}|${r.y}|${r.w}|${r.h}|${side}|${rec.deg}|${f.vp.rtl}`;
    if (l.plane && l.key === key) return;
    if (!l.plane) {
      l.plane = ensurePlane(c, f, 'margin', r);
      (l.plane.el as HTMLElement).style.opacity = rec.opacity;
    } else l.plane.setRect(r);
    l.key = key;
    paint(l.plane.el as SVGSVGElement, build(r, side));
  };

  lane(rec.axes, 'axes', (r, side) => axisShape(r.w, r.h, side, { x: 'x(t)', y: 'y(t)', z: 'z(t)' }));
  lane(rec.angle, 'angle', (r, side) =>
    angleShape(r.w, r.h, side, fillTemplate(c.labels['marks-angle'] ?? 'θ {{deg}}°', { deg: number(rec.deg) })),
  );

  if (rec.rect.w >= DIM_MIN_W) {
    const dr = dimRect(rec.rect);
    const label = fillTemplate(c.labels['marks-width'] ?? '{{w}} px', { w: number(Math.round(rec.rect.w)) });
    const key = `${dr.x}|${dr.y}|${dr.w}|${label}`;
    if (!rec.dim) rec.dim = ensurePlane(c, f, 'under', dr);
    else if (rec.dimKey !== key) rec.dim.setRect(dr);
    if (rec.dimKey !== key) {
      (rec.dim.el as HTMLElement).style.opacity = rec.opacity;
      paint(rec.dim.el as SVGSVGElement, dimShape(rec.rect.w, label));
      rec.dimKey = key;
    }
  } else if (rec.dim) {
    rec.dim.remove();
    rec.dim = null;
    rec.dimKey = '';
  }
}

function applyOpacity(f: FrameContext, rec: Rec): boolean {
  const o = markOpacity(f.cam.rise, f.now, rec.since);
  const text = String(o);
  if (text !== rec.opacity) {
    rec.opacity = text;
    for (const p of [rec.axes.plane, rec.angle.plane, rec.dim]) if (p) (p.el as HTMLElement).style.opacity = text;
  }
  return o < 1 && f.cam.rise >= 1;
}

function reconcile(c: FamilyContext, f: FrameContext): void {
  const want = markedSlabs(f.planes, f.cam.focusY, f.vp.h);
  const keep = new Set(want.map((p) => p.id));
  for (const [id, rec] of [...recs]) {
    if (keep.has(id)) continue;
    dropRec(rec, id);
    recs.delete(id);
  }
  for (const p of want) {
    let rec = recs.get(p.id);
    if (!rec) {
      rec = {
        plane: p,
        rect: { ...p.rect },
        rtl: f.vp.rtl,
        axes: newLane(),
        angle: newLane(),
        dim: null,
        dimKey: '',
        since: f.now,
        opacity: '0',
        deg: 0,
      };
      recs.set(p.id, rec);
    } else if (!sameRect(rec.rect, p.rect) || rec.rtl !== f.vp.rtl) {
      dropRec(rec, p.id);
      rec.rect = { ...p.rect };
      rec.rtl = f.vp.rtl;
      rec.dimKey = '';
    }
    const lost = (l: Lane): boolean => !l.slot || l.slot.rect.w <= 0;
    if (lost(rec.axes)) {
      rec.axes.slot?.release();
      rec.axes.slot = reserve(c, rec, 'start', AXIS_LANE_W);
    }
    if (lost(rec.angle)) {
      rec.angle.slot?.release();
      rec.angle.slot = reserve(c, rec, 'end', ANGLE_LANE_W);
    }
    // The start lane is often closed (at 1280 the sidebar meets the strip): the axes then stand at the end edge, beyond
    // the angle (asked for after it, so the angle keeps the place against the strip), rather than not at all.
    if (lost(rec.axes)) {
      rec.axes.slot?.release();
      rec.axes.slot = reserve(c, rec, 'end', AXIS_LANE_W);
    }
    draw(c, f, p.id, rec);
  }
  const first = f.planes[0];
  const last = f.planes[f.planes.length - 1];
  sig = `${f.planes.length}|${first ? first.id : -1}|${last ? last.id : -1}|${want.map((p) => p.id).join(',')}|${f.tier}`;
}

export const family: DrawingFamily = {
  id: 'marks',
  minTier: MARK_TIER,

  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
  },

  layout(f) {
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    reconcile(c, f);
    for (const rec of recs.values()) applyOpacity(f, rec);
  },

  frame(f) {
    const c = ctx;
    if (!c) return false;
    const first = f.planes[0];
    const last = f.planes[f.planes.length - 1];
    const want = markedSlabs(f.planes, f.cam.focusY, f.vp.h);
    const now = `${f.planes.length}|${first ? first.id : -1}|${last ? last.id : -1}|${want.map((p) => p.id).join(',')}|${f.tier}`;
    if (now !== sig) reconcile(c, f);
    let busy = false;
    for (const [id, rec] of recs) {
      if (applyOpacity(f, rec)) busy = true;
      const deg = degreesOf(f, rec);
      if (deg !== rec.deg) {
        rec.deg = deg;
        draw(c, f, id, rec);
      }
    }
    return busy;
  },

  unmount() {
    for (const [id, rec] of recs) dropRec(rec, id);
    recs.clear();
    sig = '';
    guard = null;
    ctx = null;
  },
};
