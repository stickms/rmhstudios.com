/**
 * Slabs (Sprint 16, feature 07; plan §The plane model, reference E6 and F20). A post rises off the sheet into a slab:
 * its face is the DOM row itself (lifted by `pose.lift`, opaque by 01's `data-fly-face`), and everything else of the
 * slab is an engraving in the `under` layer, one posed drawing plane per slab:
 *
 *  - a 1px `--site-text` ring just outside the row's border box, lifted with the face (the "top outline");
 *  - the four walls as children of that plane, each standing on the sheet at one edge and as tall as the lift, filled
 *    with the ground colour, with 1px muted vertical edges, and hatched where they face away from the key light
 *    (azimuth −41°, elevation 35°, mirrored in right-to-left layouts). A wall is `backface-visibility: hidden` and
 *    its front is the outward side, so the browser shows the walls the camera can see and drops the rest, with no
 *    script on scroll: the near wall on the floor, the up-facing far wall wherever the camera looks down on the
 *    curled sheet from above, edge-on in between, and consecutive slabs share their joint edge, so they read as a
 *    stair;
 *  - the footprint: a hatched band on the sheet, offset down-light by the lift times the light's cotangent.
 *
 * Nothing is shaded with light, a gradient, a shadow or a blur (R1): depth is told in ink hairlines. A slab's drawings
 * sit below every face, so they never cover a post's own pixels. The ScrollDriver moves the one plane per slab like
 * any other; settled, nothing here runs per frame beyond a handful of scalar compares.
 *
 * Exports for 11 (keycaps) and 13 (inspector walls): `slabCorners`, `slabWalls` and the pure helpers below.
 */
import { HATCH, SLAB_LIFT, SLAB_LIFT_RAISED } from '../constants';
import type {
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  LayerId,
  Plane,
  PlaneKind,
  Projection,
} from '../types';

const SVG_NS = 'http://www.w3.org/2000/svg';
const DEG = Math.PI / 180;

// ── The numbers this family owns ────────────────────────────────────────────────────────────────────────────────────
/** The key light (REF-F16, E6): where it comes from, measured from the page's far direction, and how high it stands. */
export const KEY_LIGHT = { azimuthDeg: -41, elevationDeg: 35 } as const;
/** A `feature` row (the announcement, the question of the day) is a taller slab, px. */
export const SLAB_LIFT_FEATURE = 28;
/** Slabs with walls: at most this many, within this many viewport heights of the reading row. */
export const MAX_WALLED = 12;
/**
 * The tier from which slabs get walls and footprints (plan §Quality tiers and `QualityTier`: tier 2 adds "slabs'
 * walls", tier 1 has "slabs' outlines only"). Below it a slab is its lift and its top outline.
 */
export const WALL_TIER = 2;
export const WALL_REACH = 1.5;
/** Drawing planes (one per slab) in all. */
export const MAX_SLABS = 60;
/** A `prose` block shorter than this is not a slab, px. */
export const MIN_PROSE_H = 24;
/** Below this height a slab's drawings are not shown at all, px. */
const MIN_SHOWN = 0.25;

// ── Pure helpers (tested in node) ───────────────────────────────────────────────────────────────────────────────────

export type WallSide = 'near' | 'far' | 'left' | 'right';
export const WALL_SIDES: readonly WallSide[] = ['near', 'far', 'left', 'right'];

export interface Vec2 {
  x: number;
  y: number;
}
export interface Light {
  /** Horizontal unit vector from the scene toward the light (x right, y down the page). */
  toward: Vec2;
  /** The way shadows fall: the opposite. */
  shadow: Vec2;
  /** cot(elevation): a shadow is this many times as long as the height that casts it. */
  cot: number;
}

/** The key light in a layout direction: from the far left in LTR, mirrored from the far right in RTL. */
export function lightFor(rtl: boolean): Light {
  const az = KEY_LIGHT.azimuthDeg * DEG;
  const mirror = rtl ? -1 : 1;
  const tx = Math.sin(az) * mirror;
  const ty = -Math.cos(az);
  return { toward: { x: tx, y: ty }, shadow: { x: -tx, y: -ty }, cot: 1 / Math.tan(KEY_LIGHT.elevationDeg * DEG) };
}

const NORMAL: Readonly<Record<WallSide, Vec2>> = {
  near: { x: 0, y: 1 },
  far: { x: 0, y: -1 },
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
};

/** A wall is shaded (hatched) when its outward normal faces away from the key light. */
export function isShaded(side: WallSide, rtl: boolean): boolean {
  const n = NORMAL[side];
  const l = lightFor(rtl).toward;
  return n.x * l.x + n.y * l.y < 0;
}

/** Where the slab's shadow reaches on the sheet for a height, px (document axes: x right, y down the page). */
export function footprintOffset(lift: number, rtl: boolean): Vec2 {
  const l = lightFor(rtl);
  return { x: lift * l.cot * l.shadow.x, y: lift * l.cot * l.shadow.y };
}

type Pt = readonly [number, number];
const cross = (o: Pt, a: Pt, b: Pt): number => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);

/** The convex hull of a `w × h` rectangle and itself shifted by (dx, dy), relative to the rectangle's top-left. */
export function footprintHull(w: number, h: number, dx: number, dy: number): Pt[] {
  const pts: Pt[] = [
    [0, 0],
    [w, 0],
    [w, h],
    [0, h],
    [dx, dy],
    [w + dx, dy],
    [w + dx, h + dy],
    [dx, h + dy],
  ];
  pts.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = (list: Pt[]): Pt[] => {
    const out: Pt[] = [];
    for (const p of list) {
      for (;;) {
        const b = out[out.length - 1];
        const a = out[out.length - 2];
        if (a === undefined || b === undefined || cross(a, b, p) > 0) break;
        out.pop();
      }
      out.push(p);
    }
    out.pop();
    return out;
  };
  return [...half(pts), ...half([...pts].reverse())];
}

/**
 * The basis of a wall's own plane inside the slab's lying plane (x right, y down the page, z up from the sheet): where
 * its x and y axes go, the front's normal (their cross product: the outward side), its origin at the lift's height, and
 * its length along the edge. Every basis is a proper rotation, so a wall's front is the side it faces outward.
 */
export interface WallBasis {
  c1: readonly [number, number, number];
  c2: readonly [number, number, number];
  c3: readonly [number, number, number];
}
const DOWN: readonly [number, number, number] = [0, 0, -1];
export const WALL_BASIS: Readonly<Record<WallSide, WallBasis>> = {
  near: { c1: [1, 0, 0], c2: DOWN, c3: [0, 1, 0] },
  far: { c1: [-1, 0, 0], c2: DOWN, c3: [0, -1, 0] },
  right: { c1: [0, -1, 0], c2: DOWN, c3: [1, 0, 0] },
  left: { c1: [0, 1, 0], c2: DOWN, c3: [-1, 0, 0] },
};

export function wallLength(side: WallSide, w: number, h: number): number {
  return side === 'near' || side === 'far' ? w : h;
}
/** Where the wall's top-left corner stands, relative to the slab's top-left, before the lift. */
export function wallOrigin(side: WallSide, w: number, h: number): Vec2 {
  if (side === 'near') return { x: 0, y: h };
  if (side === 'far') return { x: w, y: 0 };
  if (side === 'right') return { x: w, y: h };
  return { x: 0, y: 0 };
}
/** The CSS matrix that stands a wall's element (its top-left at its local origin) on the sheet, `lift` tall. */
export function wallMatrix(side: WallSide, w: number, h: number, lift: number): string {
  const b = WALL_BASIS[side];
  const o = wallOrigin(side, w, h);
  const n = (v: number): number => (v === 0 ? 0 : v);
  return (
    `matrix3d(${n(b.c1[0])},${n(b.c1[1])},${n(b.c1[2])},0,` +
    `${n(b.c2[0])},${n(b.c2[1])},${n(b.c2[2])},0,` +
    `${n(b.c3[0])},${n(b.c3[1])},${n(b.c3[2])},0,${o.x},${o.y},${lift},1)`
  );
}

/**
 * The side walls a camera can ever see: the camera hangs at the viewport's horizontal centre, so a slab's left wall
 * faces it only when it is left of the slab's left edge and its right wall only past the right edge. The near and far
 * walls are always made; which of the two shows is the browser's backface test, and `visibleFace` says which.
 */
export function visibleSides(rect: DocRect, camX: number): WallSide[] {
  const out: WallSide[] = ['near', 'far'];
  if (camX < rect.x - 0.5) out.push('left');
  if (camX > rect.x + rect.w + 0.5) out.push('right');
  return out;
}

/** Whether a plane is a slab: a row or a feature, or a block of prose taller than `MIN_PROSE_H`. */
export function isSlabPlane(p: Pick<Plane, 'kind' | 'rect'>): boolean {
  if (p.rect.w < 8 || p.rect.h <= 0) return false;
  if (p.kind === 'row' || p.kind === 'feature') return true;
  return p.kind === 'prose' && p.rect.h > MIN_PROSE_H;
}

/** A slab's full lift, px: ordinary rows, features, and the row being raised (12) easing to the raised lift. */
export function slabLift(kind: PlaneKind, raise: number): number {
  const base = kind === 'feature' ? SLAB_LIFT_FEATURE : SLAB_LIFT;
  const r = raise < 0 ? 0 : raise > 1 ? 1 : raise;
  return base + (SLAB_LIFT_RAISED - base) * r;
}

/** The lift to pose now: the full lift scaled by the camera's rise (0 for the first 35 % of the transition, 1 settled). */
export function liftNow(kind: PlaneKind, raise: number, rise: number): number {
  return slabLift(kind, raise) * (rise < 0 ? 0 : rise > 1 ? 1 : rise);
}

type Geo = Pick<FrameContext, 'geometry' | 'cam' | 'vp'>;

/** The four corners of a slab's top (at its lift) and of its base (on the sheet), clockwise from the top-left. */
export function slabCorners(plane: Pick<Plane, 'rect' | 'pose'>, f: Geo): { top: Projection[]; base: Projection[] } {
  const { x, y, w, h } = plane.rect;
  const pts: Pt[] = [
    [x, y],
    [x + w, y],
    [x + w, y + h],
    [x, y + h],
  ];
  return {
    top: pts.map(([px, py]) => f.geometry.project(px, py, plane.pose.lift, f.cam, f.vp)),
    base: pts.map(([px, py]) => f.geometry.project(px, py, 0, f.cam, f.vp)),
  };
}

/**
 * Which of a slab's two edge walls the camera sees: `'near'` while the sheet lies toward the camera (the floor),
 * `'far'` once it has curled up into the wall (the up-facing edge of each slab shows, so the slabs read as a stair),
 * null where the walls are edge-on. Read from the orientation of the projected x and lift axes.
 */
export function visibleFace(rect: DocRect, f: Geo): 'near' | 'far' | null {
  const y = rect.y + rect.h / 2;
  const x = rect.x + rect.w / 2;
  const o = f.geometry.project(x, y, 0, f.cam, f.vp);
  const ex = f.geometry.project(x + 10, y, 0, f.cam, f.vp);
  const ez = f.geometry.project(x, y, 10, f.cam, f.vp);
  const c = (ex.x - o.x) * (ez.y - o.y) - (ex.y - o.y) * (ez.x - o.x);
  if (Math.abs(c) < 1e-6) return null;
  return c < 0 ? 'near' : 'far';
}

// ── The hatch (FR-2): one SVG <pattern> of hairlines per layer, in the family's own context ────────────────────────

interface Hatch {
  readonly id: string;
  setRtl(rtl: boolean): void;
}
const hatches = new WeakMap<FamilyContext, Map<LayerId, Hatch>>();
let hatchSeq = 0;

function hatchFor(ctx: FamilyContext, layer: LayerId, rtl: boolean): Hatch {
  let byLayer = hatches.get(ctx);
  if (!byLayer) {
    byLayer = new Map();
    hatches.set(ctx, byLayer);
  }
  const found = byLayer.get(layer);
  if (found) {
    found.setRtl(rtl);
    return found;
  }
  // A zero-size svg that only holds the definition (a `display: none` one would not paint in every engine).
  const holder = ctx.plane({ layer, kind: 'svg', rect: { x: 0, y: 0, w: 0, h: 0 } });
  const doc = holder.el.ownerDocument;
  const id = `fly-hatch-${++hatchSeq}`;
  const defs = doc.createElementNS(SVG_NS, 'defs');
  const pattern = doc.createElementNS(SVG_NS, 'pattern');
  pattern.setAttribute('id', id);
  pattern.setAttribute('patternUnits', 'userSpaceOnUse');
  pattern.setAttribute('width', String(HATCH));
  pattern.setAttribute('height', String(HATCH));
  const line = doc.createElementNS(SVG_NS, 'line');
  line.setAttribute('class', 'fly-hatch-line');
  line.setAttribute('x1', '0.5');
  line.setAttribute('y1', '0');
  line.setAttribute('x2', '0.5');
  line.setAttribute('y2', String(HATCH));
  pattern.appendChild(line);
  defs.appendChild(pattern);
  holder.el.appendChild(defs);
  const hatch: Hatch = {
    id,
    setRtl(r) {
      pattern.setAttribute('patternTransform', `rotate(${r ? -45 : 45})`);
    },
  };
  hatch.setRtl(rtl);
  byLayer.set(layer, hatch);
  return hatch;
}

// ── One slab's drawing plane ────────────────────────────────────────────────────────────────────────────────────────

interface SlabOptions {
  layer: LayerId;
  rtl: boolean;
  camX: number;
  /** The 1px ring around the face (the family's slabs; 11 and 13 draw their own). */
  ring: boolean;
}
interface Slab {
  readonly plane: DrawingPlane;
  readonly opts: SlabOptions;
  rect: DocRect;
  hw: number;
  walls: boolean;
  readonly ring: HTMLElement | null;
  wallEls: Map<WallSide, HTMLElement>;
  shadow: SVGSVGElement | null;
  poly: SVGPolygonElement | null;
}

const px = (n: number): string => `${Math.round(n * 1000) / 1000}px`;
const MAX_OFFSET = (rtl: boolean): Vec2 => footprintOffset(SLAB_LIFT_RAISED, rtl);

function newSlab(ctx: FamilyContext, rect: DocRect, opts: SlabOptions): Slab {
  const plane = ctx.plane({ layer: opts.layer, kind: 'div', rect });
  const el = plane.el as HTMLElement;
  el.classList.add('fly-slab');
  const doc = el.ownerDocument;
  let ring: HTMLElement | null = null;
  if (opts.ring) {
    ring = doc.createElement('div');
    ring.className = 'fly-slab-ring';
    el.appendChild(ring);
  }
  const slab: Slab = {
    plane,
    opts,
    rect: { ...rect },
    hw: 0,
    walls: false,
    ring,
    wallEls: new Map(),
    shadow: null,
    poly: null,
  };
  sizeRing(slab);
  paintHeight(slab);
  return slab;
}

function sizeRing(s: Slab): void {
  if (!s.ring) return;
  const st = s.ring.style;
  st.left = '-1px';
  st.top = '-1px';
  st.width = px(s.rect.w + 2);
  st.height = px(s.rect.h + 2);
}

function addWalls(ctx: FamilyContext, s: Slab): void {
  if (s.walls) return;
  s.walls = true;
  const el = s.plane.el as HTMLElement;
  const doc = el.ownerDocument;
  const hatch = hatchFor(ctx, s.opts.layer, s.opts.rtl);
  const { w, h } = s.rect;
  // The footprint: the hatched band the slab's shadow would fall on, drawn on the sheet below the walls.
  const o = MAX_OFFSET(s.opts.rtl);
  const minX = Math.min(0, o.x);
  const minY = Math.min(0, o.y);
  const svg = doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement;
  svg.setAttribute('class', 'fly-slab-shadow');
  svg.style.left = px(minX);
  svg.style.top = px(minY);
  svg.style.width = px(w + Math.abs(o.x));
  svg.style.height = px(h + Math.abs(o.y));
  const poly = doc.createElementNS(SVG_NS, 'polygon') as SVGPolygonElement;
  poly.setAttribute('fill', `url(#${hatch.id})`);
  svg.appendChild(poly);
  el.appendChild(svg);
  s.shadow = svg;
  s.poly = poly;
  for (const side of visibleSides(s.rect, s.opts.camX)) {
    const wall = doc.createElement('div');
    wall.className = 'fly-slab-wall';
    wall.setAttribute('data-wall', side);
    wall.style.width = px(wallLength(side, w, h));
    if (isShaded(side, s.opts.rtl)) {
      const hs = doc.createElementNS(SVG_NS, 'svg');
      hs.setAttribute('class', 'fly-slab-hatch');
      const rect = doc.createElementNS(SVG_NS, 'rect');
      rect.setAttribute('width', '100%');
      rect.setAttribute('height', '100%');
      rect.setAttribute('fill', `url(#${hatch.id})`);
      hs.appendChild(rect);
      wall.appendChild(hs);
    }
    el.appendChild(wall);
    s.wallEls.set(side, wall);
  }
  // The ring stays the last child, so it paints over the walls it caps.
  if (s.ring) el.appendChild(s.ring);
  paintHeight(s);
}

function removeWalls(s: Slab): void {
  if (!s.walls) return;
  s.walls = false;
  s.shadow?.remove();
  s.shadow = null;
  s.poly = null;
  for (const wall of s.wallEls.values()) wall.remove();
  s.wallEls.clear();
}

/** Write everything that depends on the current height (the only per-frame writes, and only while it moves). */
function paintHeight(s: Slab): void {
  const hw = s.hw;
  const shown = hw > MIN_SHOWN;
  if (s.ring) {
    s.ring.style.display = shown ? '' : 'none';
    s.ring.style.transform = `translate3d(0,0,${px(hw)})`;
  }
  const { w, h } = s.rect;
  for (const [side, wall] of s.wallEls) {
    wall.style.display = shown ? '' : 'none';
    wall.style.height = px(hw);
    wall.style.transform = wallMatrix(side, w, h, hw);
  }
  if (s.shadow && s.poly) {
    s.shadow.style.display = shown ? '' : 'none';
    if (shown) {
      const o = MAX_OFFSET(s.opts.rtl);
      const d = footprintOffset(hw, s.opts.rtl);
      const ox = Math.min(0, o.x);
      const oy = Math.min(0, o.y);
      s.poly.setAttribute(
        'points',
        footprintHull(w, h, d.x, d.y)
          .map(([x, y]) => `${Math.round((x - ox) * 100) / 100},${Math.round((y - oy) * 100) / 100}`)
          .join(' '),
      );
    }
  }
}

function setHeight(s: Slab, hw: number): void {
  if (s.hw === hw) return;
  s.hw = hw;
  paintHeight(s);
}

function sameRect(a: DocRect, b: DocRect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

/** A new size or camera: the plane takes its rectangle and the walls are laid out again. */
function relayout(ctx: FamilyContext, s: Slab, rect: DocRect, walled: boolean): void {
  const had = s.walls;
  removeWalls(s);
  s.rect = { ...rect };
  s.plane.setRect(rect);
  sizeRing(s);
  if (had || walled) addWalls(ctx, s);
  else paintHeight(s);
}

function removeSlab(s: Slab): void {
  removeWalls(s);
  s.plane.remove();
}

// ── The helper 11 and 13 reuse (FR-4) ───────────────────────────────────────────────────────────────────────────────

export interface SlabWallsOptions {
  /** Defaults to `under`. */
  layer?: LayerId;
  /** The height to start at, px. */
  lift: number;
  rtl: boolean;
  /** The camera's horizontal position (the viewport's centre), for which side walls can be seen. */
  camX: number;
  /** Also draw the 1px ring around the top. */
  outline?: boolean;
}

/**
 * Walls, footprint and (optionally) the top ring for a rectangle, as one posed plane in `layer`. `update(lift)` sets the
 * height (the plane itself is posed by the engine like any other); `remove()` takes everything away.
 */
export function slabWalls(
  ctx: FamilyContext,
  plane: Pick<Plane, 'rect'>,
  opts: SlabWallsOptions,
): { update(lift: number): void; remove(): void } {
  const slab = newSlab(ctx, plane.rect, {
    layer: opts.layer ?? 'under',
    rtl: opts.rtl,
    camX: opts.camX,
    ring: opts.outline === true,
  });
  addWalls(ctx, slab);
  setHeight(slab, opts.lift);
  return {
    update(lift) {
      setHeight(slab, lift);
    },
    remove() {
      removeSlab(slab);
    },
  };
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Rec {
  readonly plane: Plane;
  readonly slab: Slab;
}
interface State {
  readonly ctx: FamilyContext;
  readonly recs: Map<number, Rec>;
  /** Far to near: the order the slabs' planes must have in the layer (painter's order, V-18). */
  order: Rec[];
  layerEl: HTMLElement | null;
  /** The layer's child count when the slabs were last put in order (-1: never). */
  layerCount: number;
  sigLen: number;
  sigFirst: number;
  sigLast: number;
  focusId: number;
  tier: number;
  rtl: boolean;
  camX: number;
}

const REST = { lift: 0, stand: 0, yaw: 0, raise: 0 } as const;

function centreDist(p: Plane, focusY: number): number {
  return Math.abs(p.rect.y + p.rect.h / 2 - focusY);
}

function nearestId(order: readonly Rec[], focusY: number): number {
  let best = -1;
  let bestD = Infinity;
  for (const r of order) {
    const d = centreDist(r.plane, focusY);
    if (d < bestD) {
      bestD = d;
      best = r.plane.id;
    }
  }
  return best;
}

/**
 * Keep the slabs' planes last in the layer, in order: they must paint above the ribbon's tiles and each other. Checked
 * when the slabs change (`reconcile`) and when the layer gains or loses a node; never because another family re-appended
 * one of its own planes without adding any, so two families that each want to be last cannot trade places every frame
 * (05's holes move a new funnel to the end once, when it opens). Settled, that is one integer compare per frame.
 */
function syncOrder(st: State): void {
  const layer = st.layerEl;
  if (!layer || st.order.length === 0) return;
  st.layerCount = layer.children.length;
  const kids = layer.children;
  const n = kids.length;
  let ok = n >= st.order.length;
  for (let i = st.order.length - 1, k = n - 1; ok && i >= 0; i -= 1, k -= 1) {
    if (kids[k] !== (st.order[i] as Rec).slab.plane.el) ok = false;
  }
  if (ok) return;
  for (const r of st.order) layer.appendChild(r.slab.plane.el);
  st.layerCount = layer.children.length;
}

function reconcile(st: State, f: FrameContext): void {
  const { ctx } = st;
  st.rtl = f.vp.rtl;
  st.camX = f.vp.w / 2;
  st.tier = f.tier;
  const focusY = f.cam.focusY;
  let cand = f.planes.filter(isSlabPlane);
  if (cand.length > MAX_SLABS) {
    cand = [...cand].sort((a, b) => centreDist(a, focusY) - centreDist(b, focusY)).slice(0, MAX_SLABS);
  }
  const walled = new Set<number>();
  if (f.tier >= WALL_TIER) {
    const near = cand
      .filter((p) => centreDist(p, focusY) <= WALL_REACH * f.vp.h)
      .sort((a, b) => centreDist(a, focusY) - centreDist(b, focusY))
      .slice(0, MAX_WALLED);
    for (const p of near) walled.add(p.id);
  }
  const keep = new Set<number>();
  for (const p of cand) keep.add(p.id);
  for (const [id, rec] of [...st.recs]) {
    if (keep.has(id)) continue;
    rec.plane.pose.lift = 0;
    removeSlab(rec.slab);
    st.recs.delete(id);
  }
  for (const p of cand) {
    const want = walled.has(p.id);
    let rec = st.recs.get(p.id);
    if (!rec) {
      const slab = newSlab(ctx, p.rect, { layer: 'under', rtl: st.rtl, camX: st.camX, ring: true });
      // Posed at once: the engine writes drawing planes' matrices before the families run, so a new plane would
      // otherwise stand flat for a frame.
      (slab.plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(p.rect, REST, f.cam, f.vp);
      rec = { plane: p, slab };
      st.recs.set(p.id, rec);
      if (want) addWalls(ctx, slab);
      continue;
    }
    const s = rec.slab;
    if (s.opts.rtl !== st.rtl || s.opts.camX !== st.camX) {
      s.opts.rtl = st.rtl;
      s.opts.camX = st.camX;
      relayout(ctx, s, p.rect, want);
    } else if (!sameRect(s.rect, p.rect)) relayout(ctx, s, p.rect, want);
    else if (want) addWalls(ctx, s);
    else removeWalls(s);
  }
  st.order = [...st.recs.values()].sort((a, b) => a.plane.rect.y - b.plane.rect.y);
  st.layerEl = st.layerEl ?? findLayer(st);
  st.focusId = nearestId(st.order, focusY);
  const first = f.planes[0];
  const last = f.planes[f.planes.length - 1];
  st.sigLen = f.planes.length;
  st.sigFirst = first ? first.id : -1;
  st.sigLast = last ? last.id : -1;
  syncOrder(st);
}

/** Pose every slab's lift for the camera's rise; writes only what changed. */
function applyLifts(st: State, f: FrameContext, force: boolean): void {
  const rise = f.cam.rise;
  for (const r of st.order) {
    const target = liftNow(r.plane.kind, r.plane.pose.raise, rise);
    if (force || r.plane.pose.lift !== target || r.slab.hw !== target) {
      r.plane.pose.lift = target;
      setHeight(r.slab, target);
    }
  }
}

let state: State | null = null;

export const family: DrawingFamily = {
  id: 'slabs',
  minTier: 0,

  mount(ctx) {
    hatchFor(ctx, 'under', false);
    state = {
      ctx,
      recs: new Map(),
      order: [],
      layerEl: null,
      layerCount: -1,
      sigLen: -1,
      sigFirst: -1,
      sigLast: -1,
      focusId: -1,
      tier: -1,
      rtl: false,
      camX: 0,
    };
  },

  layout(f) {
    const st = state;
    if (!st) return;
    reconcile(st, f);
    applyLifts(st, f, true);
  },

  frame(f) {
    const st = state;
    if (!st) return false;
    const first = f.planes[0];
    const last = f.planes[f.planes.length - 1];
    const moved =
      f.planes.length !== st.sigLen ||
      (first ? first.id : -1) !== st.sigFirst ||
      (last ? last.id : -1) !== st.sigLast ||
      f.tier !== st.tier ||
      f.vp.rtl !== st.rtl ||
      f.vp.w / 2 !== st.camX;
    if (moved || nearestId(st.order, f.cam.focusY) !== st.focusId) {
      reconcile(st, f);
      applyLifts(st, f, true);
    } else {
      applyLifts(st, f, false);
      if (st.layerEl && st.layerEl.children.length !== st.layerCount) syncOrder(st);
    }
    return false;
  },

  unmount() {
    const st = state;
    state = null;
    if (!st) return;
    for (const rec of st.recs.values()) {
      rec.plane.pose.lift = 0;
      removeSlab(rec.slab);
    }
    st.recs.clear();
    st.order = [];
  },
};

/** The `under` layer's element: where a slab's plane lives (its first plane's parent). */
function findLayer(st: State): HTMLElement | null {
  const first = st.order[0] ?? [...st.recs.values()][0];
  return first ? first.slab.plane.el.parentElement : null;
}
