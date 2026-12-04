/**
 * The inspector (Sprint 16, feature 13, FR-2; REF-F32, E18). The post being read (a row raised to 0.8 or more, by hover,
 * focus or typing; at most two at once) opens like an inspector's view of a part: hatched walls on every side the camera
 * can see, not only the shaded ones; the top outline with a 3 px dot at each corner; and two small tags in the lane
 * beside it, its size (`W × H px`, the row's layout size) and, for a title, a heading or a station, its type (family, size over
 * line height, weight, read from the element's computed style).
 *
 * The raised face turns up about its near edge by `RAISE_DEG · raise` (12), and the walls follow it: the near wall
 * stands at the near edge, the far wall at where the far edge has come to and as tall as the face's far edge stands, and
 * each side wall is the quadrilateral between them. All of it is one posed drawing plane in the `under` layer (its walls
 * are children, as the slabs' are), so it lies beneath every posed face and can never cover a row's text; it is kept
 * above the slabs' own walls, whose ground fill would otherwise hide the hatching on the same edges. The tags are the one
 * ink-filled shape in the drawing (`--site-text` fill, `--site-bg` text), in a margin slot of their own: where the lane
 * has none, or the slab is narrower than `PILL_MIN_W` on the screen, or a tag would meet another row, there are none.
 *
 * Made when a row is raised and removed when it is not; while the raise moves the walls are rewritten (at most two
 * slabs, four walls each), and settled a frame compares two numbers.
 */
import { HATCH, RAISE_DEG } from '../constants';
import { raiseLocalMatrix } from '../geometry';
import type { DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginSlot, Plane } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { fillTemplate, MARK_FADE_MS } from './marks';
import { textWidth } from './mark-text';
import { isSlabPlane, liftNow, visibleSides, WALL_BASIS, type WallSide } from './slabs';

// ── The numbers this family owns ────────────────────────────────────────────────────────────────────────────────────
/** A row is inspected from this raise on. */
export const INSPECT_RAISE = 0.8;
/** At most this many slabs at once: the reading row and a hovered or focused one. */
export const MAX_INSPECTED = 2;
/** A tag appears only when the slab's top is wider than this on the screen, px. */
export const PILL_MIN_W = 240;
/** The tags: height, side padding and radius (the small Steel radius as drawing geometry), px; the gap between two, px. */
export const PILL_H = 18;
export const PILL_PAD = 6;
export const PILL_RADIUS = 4;
export const PILL_GAP = 4;
/** The lane slot a tag pair asks for: the widest it will use and the narrowest that holds a size tag, px. */
export const PILL_LANE_W = 176;
export const PILL_LANE_MIN_W = 104;
/** Margin priority: above the marks (40). */
export const PILL_PRIORITY = 45;
/** The corner dots' radius, px (3 px across). */
export const DOT_R = 1.5;
/** Below this height the walls are not shown, px. */
const MIN_SHOWN = 0.25;
const SIZE = 12;
const SVG_NS = 'http://www.w3.org/2000/svg';
const DEG = Math.PI / 180;

// ── Pure helpers (tested in node) ───────────────────────────────────────────────────────────────────────────────────

export interface TypeSpec {
  family: string;
  size: number;
  /** Line height over size. */
  lineHeight: number;
  weight: number;
}
export interface ComputedType {
  fontFamily: string;
  fontSize: string;
  lineHeight: string;
  fontWeight: string;
}

/** The first family name of a `font-family` list: `"DM Sans", sans-serif` is `DM Sans`. */
export function firstFamily(list: string): string {
  const s = list.trim();
  const quote = s[0];
  if (quote === '"' || quote === "'") {
    const end = s.indexOf(quote, 1);
    if (end > 0) return s.slice(1, end).trim();
  }
  return (s.split(',')[0] ?? '').trim().replace(/^["']|["']$/g, '');
}

const px = (v: string): number => {
  const m = /^(-?\d*\.?\d+)px$/.exec(v.trim());
  return m ? Number.parseFloat(m[1] as string) : Number.NaN;
};

/**
 * The type spec of a computed style: `"DM Sans", sans-serif`, `28px`, `30.8px`, `600` is DM Sans 28 over 1.1 at 600. A
 * `normal` line height reads as 1.2; a unitless one is already the ratio. Null when the size or the weight is unreadable.
 */
export function parseTypeSpec(s: ComputedType): TypeSpec | null {
  const family = firstFamily(s.fontFamily);
  const size = px(s.fontSize);
  const weight = Number.parseFloat(s.fontWeight);
  if (family === '' || !(size > 0) || !Number.isFinite(weight)) return null;
  const lh = s.lineHeight.trim();
  let ratio: number;
  if (lh === 'normal') ratio = 1.2;
  else if (lh.endsWith('px')) ratio = px(lh) / size;
  else ratio = Number.parseFloat(lh);
  if (!Number.isFinite(ratio) || !(ratio > 0)) return null;
  return {
    family,
    size: Math.round(size * 100) / 100,
    lineHeight: Math.round(ratio * 100) / 100,
    weight: Math.round(weight),
  };
}

/** The tag's words: the `marks-type` template filled in (`DM Sans 28/1.1 · 600`). */
export function typeText(
  spec: TypeSpec,
  template: string,
  number: (n: number) => string,
  ratio: (n: number) => string,
): string {
  return fillTemplate(template, {
    family: spec.family,
    size: number(spec.size),
    lh: ratio(spec.lineHeight),
    weight: number(spec.weight),
  });
}

/** Whether a plane kind carries a type tag: a title, a heading, or a station (a band's name). */
export function wantsType(kind: Plane['kind']): boolean {
  return kind === 'title' || kind === 'heading' || kind === 'station';
}

/** The planes to inspect: raised to `INSPECT_RAISE` or more, a slab or a title or heading, most raised first, capped. */
export function inspectedPlanes(planes: readonly Plane[], cap: number = MAX_INSPECTED): Plane[] {
  return planes
    .filter(
      (p) => p.pose.raise >= INSPECT_RAISE && (isSlabPlane(p) || wantsType(p.kind)) && p.rect.w >= 8 && p.rect.h > 0,
    )
    .sort((a, b) => b.pose.raise - a.pose.raise || a.rect.y - b.rect.y)
    .slice(0, cap);
}

/** The height a slab's walls stand to now: its lift for the camera's rise (a title's own pose, which is not a slab's). */
export function inspectLift(p: Pick<Plane, 'kind' | 'pose'>, rise: number): number {
  return p.kind === 'row' || p.kind === 'feature' || p.kind === 'prose'
    ? liftNow(p.kind, p.pose.raise, rise)
    : p.pose.lift;
}

export interface WallShape {
  side: WallSide;
  /** Where the wall's local origin stands, relative to the slab's top-left, before the lift. */
  origin: { x: number; y: number };
  /** The wall's width along its edge, px. */
  length: number;
  /** The wall's outline in its own px: `u` along the edge, `v` down from the height of the near edge. */
  points: Array<[number, number]>;
}

/**
 * One wall of a raised slab. The face turns up about its near edge by `RAISE_DEG · raise`, so its far edge has come back
 * `h(1 − cos ρ)` toward the near edge and stands `h sin ρ` higher: the near wall is a rectangle of the lift's height at
 * the near edge, the far wall a taller rectangle at where the far edge now is, and the side walls the quadrilaterals
 * between the two. At raise 0 every wall is the rectangle of the lift's height, as the slabs' own.
 */
export function wallShape(side: WallSide, w: number, h: number, lift: number, raise: number): WallShape {
  const rho = Math.max(0, Math.min(1, raise)) * RAISE_DEG * DEG;
  const back = h * (1 - Math.cos(rho));
  const up = h * Math.sin(rho);
  // The far edge's top, as `v` (down from the near edge's height); never a negative zero.
  const topV = up === 0 ? 0 : -up;
  const L = lift;
  switch (side) {
    case 'near':
      return {
        side,
        origin: { x: 0, y: h },
        length: w,
        points: [
          [0, 0],
          [w, 0],
          [w, L],
          [0, L],
        ],
      };
    case 'far':
      return {
        side,
        origin: { x: w, y: back },
        length: w,
        points: [
          [0, L],
          [w, L],
          [w, topV],
          [0, topV],
        ],
      };
    case 'left':
      return {
        side,
        origin: { x: 0, y: 0 },
        length: h,
        points: [
          [back, L],
          [h, L],
          [h, 0],
          [back, topV],
        ],
      };
    case 'right':
      return {
        side,
        origin: { x: w, y: h },
        length: h,
        points: [
          [0, L],
          [h - back, L],
          [h - back, topV],
          [0, 0],
        ],
      };
  }
}

/** The CSS matrix that stands a wall on the sheet: the slabs' basis, at the wall's own origin and the near edge's height. */
export function wallMatrixAt(shape: WallShape, lift: number): string {
  const b = WALL_BASIS[shape.side];
  const n = (v: number): number => (v === 0 ? 0 : v);
  const r = (v: number): number => Math.round(v * 1000) / 1000;
  return (
    `matrix3d(${n(b.c1[0])},${n(b.c1[1])},${n(b.c1[2])},0,` +
    `${n(b.c2[0])},${n(b.c2[1])},${n(b.c2[2])},0,` +
    `${n(b.c3[0])},${n(b.c3[1])},${n(b.c3[2])},0,${r(shape.origin.x)},${r(shape.origin.y)},${r(lift)},1)`
  );
}

export interface Pill {
  /** In the lane slot's own px. */
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  kind: 'size' | 'type';
}

/** A tag's width for its text: the mono estimate plus its padding. */
export function pillWidth(text: string): number {
  return Math.ceil(textWidth(text, SIZE, true)) + 2 * PILL_PAD;
}

export interface PillInput {
  /** The slab's top on the screen, wide enough or not: `top[1].x − top[0].x`. */
  screenW: number;
  /** The lane slot: its width, its height (the slab's) and which side of the strip it lies on. */
  laneW: number;
  laneH: number;
  side: 'left' | 'right';
  size: string;
  /** The type tag's words, or null (not a title or heading, or its style could not be read). */
  type: string | null;
}

/**
 * The tags in the lane slot, stacked just above the slab's near corner (the lane's bottom edge), against the strip. None
 * when the slab is narrower on the screen than `PILL_MIN_W`; a tag wider than the lane, or without the height, is dropped.
 */
export function pillPlan(input: PillInput): Pill[] {
  if (!(input.screenW > PILL_MIN_W)) return [];
  const out: Pill[] = [];
  const place = (text: string, kind: Pill['kind'], row: number): void => {
    const w = pillWidth(text);
    const y = input.laneH - (row + 1) * PILL_H - row * PILL_GAP - 2;
    if (w > input.laneW || y < 0) return;
    out.push({ x: input.side === 'left' ? input.laneW - w : 0, y, w, h: PILL_H, text, kind });
  };
  place(input.size, 'size', 0);
  if (input.type !== null) place(input.type, 'type', out.length);
  // The type tag stands above the size tag: size nearest the corner, type over it.
  return out;
}

/** True when a rectangle meets any of the others (document px; touching edges do not count). */
export function meetsAny(r: DocRect, others: readonly DocRect[]): boolean {
  return others.some((o) => r.x < o.x + o.w && r.x + r.w > o.x && r.y < o.y + o.h && r.y + r.h > o.y);
}

/**
 * The tags' opacity: they fade in over `MARK_FADE_MS` from when they appear (the block has grown to `INSPECT_RAISE`), and
 * are then whole. Never a share of the raise: a raise that settles part way (12's scroll settle) would otherwise leave
 * the ink tag translucent at rest, and its words below 4.5:1 (A1, R1: opacity is for fades only).
 */
export function pillOpacity(now: number, since: number): number {
  const t = MARK_FADE_MS <= 0 ? 1 : (now - since) / MARK_FADE_MS;
  return Math.round(Math.max(0, Math.min(1, t)) * 1000) / 1000;
}

// ── One inspected slab ──────────────────────────────────────────────────────────────────────────────────────────────

interface Wall {
  shape: WallShape;
  el: HTMLElement;
  poly: SVGPolygonElement;
}
interface Assembly {
  plane: DrawingPlane;
  walls: Map<WallSide, Wall>;
  top: SVGSVGElement;
  rect: DocRect;
  rtl: boolean;
  camX: number;
  /** The last numbers written (lift, raise): written again only when they change. */
  lift: number;
  raise: number;
}
interface Rec {
  readonly plane: Plane;
  assembly: Assembly | null;
  slot: MarginSlot | null;
  pills: DrawingPlane | null;
  pillKey: string;
  /** When the tags appeared (their fade starts), ms. */
  pillSince: number;
  spec: TypeSpec | null;
  specAsked: boolean;
  opacity: string;
}

const REST = { lift: 0, stand: 0, yaw: 0, raise: 0 } as const;
let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
const recs = new Map<number, Rec>();
let sig = '';
let patternSeq = 0;
let ratioFormat: ((n: number) => string) | null = null;

function px3(n: number): string {
  return `${Math.round(n * 1000) / 1000}px`;
}

function buildAssembly(c: FamilyContext, f: FrameContext, p: Plane): Assembly {
  const rect = { ...p.rect };
  const plane = c.plane({ layer: 'under', kind: 'div', rect });
  const el = plane.el as HTMLElement;
  el.classList.add('fly-insp');
  (el as HTMLElement).style.transform = f.geometry.planeMatrix(rect, REST, f.cam, f.vp);
  const doc = el.ownerDocument;
  const id = `fly-insp-hatch-${++patternSeq}`;
  // The hatch: a zero-size svg that only holds the definition, a 1px line every HATCH px at 45° (mirrored in RTL).
  const defs = doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement;
  defs.setAttribute('class', 'fly-insp-defs');
  defs.setAttribute('width', '0');
  defs.setAttribute('height', '0');
  const pattern = doc.createElementNS(SVG_NS, 'pattern');
  pattern.setAttribute('id', id);
  pattern.setAttribute('patternUnits', 'userSpaceOnUse');
  pattern.setAttribute('width', String(HATCH));
  pattern.setAttribute('height', String(HATCH));
  pattern.setAttribute('patternTransform', `rotate(${f.vp.rtl ? -45 : 45})`);
  const line = doc.createElementNS(SVG_NS, 'line');
  line.setAttribute('class', 'fly-insp-hatch-line');
  line.setAttribute('x1', '0.5');
  line.setAttribute('y1', '0');
  line.setAttribute('x2', '0.5');
  line.setAttribute('y2', String(HATCH));
  pattern.appendChild(line);
  const defsEl = doc.createElementNS(SVG_NS, 'defs');
  defsEl.appendChild(pattern);
  defs.appendChild(defsEl);
  el.appendChild(defs);

  const camX = f.vp.w / 2;
  const walls = new Map<WallSide, Wall>();
  for (const side of visibleSides(rect, camX)) {
    const wallEl = doc.createElement('div');
    wallEl.className = 'fly-insp-wall';
    wallEl.setAttribute('data-wall', side);
    const svg = doc.createElementNS(SVG_NS, 'svg');
    svg.setAttribute('class', 'fly-insp-wall-art');
    const poly = doc.createElementNS(SVG_NS, 'polygon') as SVGPolygonElement;
    poly.setAttribute('fill', `url(#${id})`);
    poly.setAttribute('class', 'fly-insp-wall-edge');
    svg.appendChild(poly);
    wallEl.appendChild(svg);
    el.appendChild(wallEl);
    walls.set(side, { shape: wallShape(side, rect.w, rect.h, 0, 0), el: wallEl, poly });
  }
  // The top: its outline and a dot at each corner, lifted and turned with the face.
  const top = doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement;
  top.setAttribute('class', 'fly-insp-top');
  top.style.width = px3(rect.w);
  top.style.height = px3(rect.h);
  const outline = doc.createElementNS(SVG_NS, 'rect');
  outline.setAttribute('class', 'fly-insp-outline');
  outline.setAttribute('x', '0');
  outline.setAttribute('y', '0');
  outline.setAttribute('width', String(rect.w));
  outline.setAttribute('height', String(rect.h));
  top.appendChild(outline);
  for (const [cx, cy] of [
    [0, 0],
    [rect.w, 0],
    [rect.w, rect.h],
    [0, rect.h],
  ] as const) {
    const dot = doc.createElementNS(SVG_NS, 'circle');
    dot.setAttribute('class', 'fly-insp-dot');
    dot.setAttribute('cx', String(cx));
    dot.setAttribute('cy', String(cy));
    dot.setAttribute('r', String(DOT_R));
    top.appendChild(dot);
  }
  el.appendChild(top);
  return { plane, walls, top, rect, rtl: f.vp.rtl, camX, lift: Number.NaN, raise: Number.NaN };
}

function paintAssembly(a: Assembly, lift: number, raise: number): void {
  if (a.lift === lift && a.raise === raise) return;
  a.lift = lift;
  a.raise = raise;
  const shown = lift > MIN_SHOWN;
  const { w, h } = a.rect;
  // A plane that is not lifted (a station) has no walls to show: its outline, dots and tags are all there is.
  for (const [side, wall] of a.walls) {
    wall.el.style.display = shown ? '' : 'none';
    if (!shown) continue;
    const shape = wallShape(side, w, h, lift, raise);
    wall.shape = shape;
    wall.el.style.width = px3(shape.length);
    wall.el.style.height = px3(lift);
    wall.el.style.transform = wallMatrixAt(shape, lift);
    const r = (v: number): number => Math.round(v * 100) / 100;
    wall.poly.setAttribute('points', shape.points.map(([u, v]) => `${r(u)},${r(v)}`).join(' '));
  }
  a.top.style.transform = `translate3d(0,0,${px3(lift)}) ${raiseLocalMatrix(raise, h)}`;
}

function dropAssembly(a: Assembly | null): void {
  a?.plane.remove();
}

function dropRec(rec: Rec, id: number): void {
  dropAssembly(rec.assembly);
  rec.assembly = null;
  rec.slot?.release();
  rec.slot = null;
  rec.pills?.remove();
  rec.pills = null;
  guard?.forget(`${id}:pills`);
}

function sameRect(a: DocRect, b: DocRect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

/** Ask for the title's type: read from the element's computed style in the next read phase (nothing is forced here). */
function askSpec(c: FamilyContext, rec: Rec): void {
  if (rec.specAsked || !wantsType(rec.plane.kind)) return;
  rec.specAsked = true;
  c.measure(() => {
    const el = rec.plane.el;
    const view = el.ownerDocument?.defaultView;
    if (!view) return;
    const s = view.getComputedStyle(el);
    rec.spec = parseTypeSpec({
      fontFamily: s.fontFamily,
      fontSize: s.fontSize,
      lineHeight: s.lineHeight,
      fontWeight: s.fontWeight,
    });
    rec.pillKey = '';
    c.request('layout');
  });
}

function ratioText(c: FamilyContext, n: number): string {
  if (!ratioFormat) {
    const lang = typeof document === 'undefined' ? undefined : document.documentElement.lang || undefined;
    try {
      const nf = new Intl.NumberFormat(lang, { maximumFractionDigits: 2 });
      ratioFormat = (v) => nf.format(v);
    } catch {
      ratioFormat = (v) => c.format.number(v);
    }
  }
  return ratioFormat(n);
}

function drawPills(c: FamilyContext, f: FrameContext, rec: Rec, id: number, lift: number): void {
  const hide = (): void => {
    rec.pills?.remove();
    rec.pills = null;
    rec.pillKey = '';
  };
  const p = rec.plane;
  const slot = rec.slot;
  const r = slot?.rect;
  if (!slot || !r || r.w <= 0) return hide();
  // The top's width on the screen (the lift's height changes it a little): two top corners projected.
  const a = f.geometry.project(p.rect.x, p.rect.y + p.rect.h, lift, f.cam, f.vp);
  const b = f.geometry.project(p.rect.x + p.rect.w, p.rect.y + p.rect.h, lift, f.cam, f.vp);
  const screenW = a.visible && b.visible ? Math.abs(b.x - a.x) : 0;
  const mid = (f.strip.left + f.strip.right) / 2;
  const side: 'left' | 'right' = r.x + r.w / 2 < mid ? 'left' : 'right';
  const size = fillTemplate(c.labels['marks-size'] ?? '{{w}} × {{h}} px', {
    w: c.format.number(Math.round(p.rect.w)),
    h: c.format.number(Math.round(p.rect.h)),
  });
  const type = rec.spec
    ? typeText(
        rec.spec,
        c.labels['marks-type'] ?? '{{family}} {{size}}/{{lh}} · {{weight}}',
        (n) => c.format.number(n),
        (n) => ratioText(c, n),
      )
    : null;
  const key = `${r.x}|${r.y}|${r.w}|${r.h}|${side}|${screenW > PILL_MIN_W}|${size}|${type ?? ''}`;
  if (rec.pills && rec.pillKey === key) return;
  let plan = pillPlan({ screenW, laneW: r.w, laneH: r.h, side, size, type });
  // A tag that would meet another row is dropped (the lane lies beside the strip, so this holds the rule rather than
  // changes the picture).
  const others = f.planes.filter((q) => q.id !== p.id).map((q) => q.rect);
  plan = plan.filter((pill) => !meetsAny({ x: r.x + pill.x, y: r.y + pill.y, w: pill.w, h: pill.h }, others));
  if (plan.length === 0 || guard?.blocked(`${id}:pills`, f, r)) return hide();
  if (!rec.pills) {
    rec.pills = c.plane({ layer: 'margin', kind: 'svg', rect: r });
    (rec.pills.el as HTMLElement).style.transform = f.geometry.planeMatrix(r, REST, f.cam, f.vp);
    rec.pillSince = f.now;
    rec.opacity = '';
  } else rec.pills.setRect(r);
  rec.pillKey = key;
  const el = rec.pills.el as SVGSVGElement;
  const doc = el.ownerDocument;
  el.replaceChildren();
  el.setAttribute('class', 'fly-plane fly-ip');
  for (const pill of plan) {
    const rectEl = doc.createElementNS(SVG_NS, 'rect');
    rectEl.setAttribute('class', 'fly-ip-pill');
    rectEl.setAttribute('x', String(pill.x));
    rectEl.setAttribute('y', String(pill.y));
    rectEl.setAttribute('width', String(pill.w));
    rectEl.setAttribute('height', String(pill.h));
    rectEl.setAttribute('rx', String(PILL_RADIUS));
    el.appendChild(rectEl);
    const text = doc.createElementNS(SVG_NS, 'text');
    text.setAttribute('class', 'fly-ip-text');
    text.setAttribute('x', String(pill.x + PILL_PAD));
    text.setAttribute('y', String(pill.y + PILL_H / 2 + SIZE / 3));
    text.setAttribute('direction', 'ltr');
    text.textContent = pill.text;
    el.appendChild(text);
  }
}

function reconcile(c: FamilyContext, f: FrameContext): void {
  const want = inspectedPlanes(f.planes);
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
        assembly: null,
        slot: null,
        pills: null,
        pillKey: '',
        pillSince: 0,
        spec: null,
        specAsked: false,
        opacity: '',
      };
      recs.set(p.id, rec);
    }
    const a = rec.assembly;
    if (a && (!sameRect(a.rect, p.rect) || a.rtl !== f.vp.rtl || a.camX !== f.vp.w / 2)) {
      dropAssembly(a);
      rec.assembly = null;
    }
    if (!rec.assembly) rec.assembly = buildAssembly(c, f, p);
    if (!rec.slot || rec.slot.rect.w <= 0) {
      rec.slot?.release();
      rec.slot = c.margins.reserve({
        family: 'inspect',
        side: 'either',
        y: p.rect.y,
        h: p.rect.h,
        w: PILL_LANE_W,
        minW: PILL_LANE_MIN_W,
        priority: PILL_PRIORITY,
      });
    }
    askSpec(c, rec);
  }
  const first = f.planes[0];
  const last = f.planes[f.planes.length - 1];
  sig = `${f.planes.length}|${first ? first.id : -1}|${last ? last.id : -1}|${want.map((p) => p.id).join(',')}|${f.tier}`;
}

/**
 * Keep the assemblies the last nodes of their layer, in order: above the slabs' walls, still under every posed face. The
 * tail is compared as a whole and re-appended only when it is not already ours, so two assemblies never trade the last
 * place every frame, and a settled frame moves nothing (07's slabs keep the same rule and re-sync only when the layer
 * gains or loses a node, so the two do not fight: whichever ran last on a change keeps its place from then on).
 */
export function keepOnTop(els: readonly Element[]): number {
  const layer = els[0]?.parentElement;
  if (!layer) return 0;
  const kids = layer.children;
  let ok = kids.length >= els.length;
  for (let i = els.length - 1, k = kids.length - 1; ok && i >= 0; i -= 1, k -= 1) {
    if (kids[k] !== els[i]) ok = false;
  }
  if (ok) return 0;
  for (const el of els) layer.appendChild(el);
  return els.length;
}

function assemblies(): Element[] {
  const out: Element[] = [];
  for (const rec of recs.values()) if (rec.assembly) out.push(rec.assembly.plane.el);
  return out;
}

/** Writes the walls and the tags for this frame; true while a tag is still fading in. */
function paintAll(c: FamilyContext, f: FrameContext): boolean {
  let busy = false;
  for (const [id, rec] of recs) {
    const p = rec.plane;
    const lift = inspectLift(p, f.cam.rise);
    const raise = Math.round(p.pose.raise * 1000) / 1000;
    if (rec.assembly) paintAssembly(rec.assembly, lift, raise);
    drawPills(c, f, rec, id, lift);
    if (rec.pills) {
      const v = pillOpacity(f.now, rec.pillSince);
      const o = String(v);
      if (o !== rec.opacity) {
        rec.opacity = o;
        (rec.pills.el as HTMLElement).style.opacity = o;
      }
      if (v < 1) busy = true;
    }
  }
  return busy;
}

export const family: DrawingFamily = {
  id: 'inspect',
  minTier: 2,

  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
  },

  layout(f) {
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    reconcile(c, f);
    paintAll(c, f);
    keepOnTop(assemblies());
  },

  frame(f) {
    const c = ctx;
    if (!c) return false;
    const first = f.planes[0];
    const last = f.planes[f.planes.length - 1];
    const want = inspectedPlanes(f.planes);
    const now = `${f.planes.length}|${first ? first.id : -1}|${last ? last.id : -1}|${want.map((p) => p.id).join(',')}|${f.tier}`;
    if (now !== sig || want.some((p) => !recs.has(p.id))) reconcile(c, f);
    if (recs.size === 0) return false;
    // The raise's own tween keeps the engine's frames coming; this family asks for one only while a tag fades in.
    const busy = paintAll(c, f);
    keepOnTop(assemblies());
    return busy;
  },

  unmount() {
    for (const [id, rec] of recs) dropRec(rec, id);
    recs.clear();
    sig = '';
    ratioFormat = null;
    guard = null;
    ctx = null;
  },
};
