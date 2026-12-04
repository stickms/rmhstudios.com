/**
 * Plates (Sprint 16, feature 11; plan §The plane model, reference E8 and E9): what a keycap and a propped picture have in
 * common. An element inside a row is posed as a plate: a flat slab with a thickness, standing off the row by `lift` px and
 * tilted `stand` radians about its bottom edge toward the camera. Two halves make one object:
 *
 *  - the FACE is the element itself, posed through `ctx.child(el, row)` with a local matrix (`tiltMatrix`), so it stays
 *    the real, clickable, focusable, playing element;
 *  - the EDGE is a drawing plane in the `over` layer, posed with the same lift and stand, whose walls (the same four
 *    walls a slab has, `wallMatrix`) are as tall as the plate is thick and hatched where they face away from the key
 *    light. It is in `over` because the row's own face is opaque and would cover an edge drawn below it.
 *
 * Nothing here is shaded with light, a gradient, a shadow or a blur (R1): depth is told in ink hairlines.
 *
 * `PosedSet` is the bookkeeping both families share: scan the window's rows for the elements to pose (in the read phase,
 * where the page is flat), keep the nearest few, pose them, and follow their rows' lift and the camera's rise.
 */
import { HATCH } from '../constants';
import type { ChildPlane, DocRect, DrawingPlane, FamilyContext, FrameContext, Plane, PlaneKind } from '../types';
import { isShaded, visibleSides, wallLength, wallMatrix, type WallSide } from './slabs';

const SVG_NS = 'http://www.w3.org/2000/svg';
const DEG = Math.PI / 180;

export const toRad = (deg: number): number => deg * DEG;

// ── Pure helpers (tested in node) ───────────────────────────────────────────────────────────────────────────────────

/**
 * The local matrix of a plate's face, in its row's untransformed coordinates (x right, y down the page, z up from the
 * row; transform-origin is the element's own top-left, so `h` is its height). The plate stands `lift` above the row,
 * tilted `stand` about its bottom edge so the top edge rises toward the camera; its face sits `depth` above the plate's
 * underside, measured along the plate's own normal, which is where the edge drawing's walls end. No perspective: the
 * row's matrix already projects.
 */
export function tiltMatrix(h: number, lift: number, stand: number, depth: number): string {
  const c = Math.cos(stand);
  const s = Math.sin(stand);
  const ty = h - c * h + s * depth;
  const tz = lift + s * h + c * depth;
  const n = (v: number): string => String(Math.round(v * 10000) / 10000 || 0);
  return `matrix3d(1,0,0,0,0,${n(c)},${n(-s)},0,0,${n(s)},${n(c)},0,0,${n(ty)},${n(tz)},1)`;
}

/** Where `point` of a plate's face (x, y inside its box) lands in the row's coordinates; the matrix above, applied. */
export function tiltPoint(
  h: number,
  lift: number,
  stand: number,
  depth: number,
  x: number,
  y: number,
): { x: number; y: number; z: number } {
  const c = Math.cos(stand);
  const s = Math.sin(stand);
  const yy = y - h;
  return { x, y: h + c * yy + s * depth, z: lift - s * yy + c * depth };
}

export interface Pickable {
  /** The row's vertical centre, document px. */
  centre: number;
  /** The element's own top, document px (the tie-break: reading order). */
  top: number;
}

/** At most `cap` items, nearest the focus row first (ties: higher on the page first). */
export function pickNearest<T extends Pickable>(items: readonly T[], focusY: number, cap: number): T[] {
  return [...items]
    .sort((a, b) => Math.abs(a.centre - focusY) - Math.abs(b.centre - focusY) || a.centre - b.centre || a.top - b.top)
    .slice(0, cap);
}

/** A portrait picture (a phone's screen): at least 1.6 times as tall as it is wide. */
export const PORTRAIT_RATIO = 1.6;
export function isPortrait(rect: Pick<DocRect, 'w' | 'h'>): boolean {
  return rect.w > 0 && rect.h >= PORTRAIT_RATIO * rect.w;
}

/** The device frame's geometry (2 % inset hairline, 18 % corner radius; on the drawing only, never on the picture). */
export const DEVICE_INSET = 0.02;
export const DEVICE_RADIUS = 0.18;
export function deviceFrame(w: number, h: number): { x: number; y: number; w: number; h: number; r: number } {
  const inset = DEVICE_INSET * w;
  const iw = Math.max(0, w - 2 * inset);
  const ih = Math.max(0, h - 2 * inset);
  return { x: inset, y: inset, w: iw, h: ih, r: Math.min(DEVICE_RADIUS * w, iw / 2, ih / 2) };
}

/**
 * How much of a wanted pose a plate may have so that its top edge never stands above `ceilingY` on screen (over what the
 * row holds above it): 0..1, the share of the wanted lift, stand and thickness. A picture propped by the full angle would rise
 * over the post's text, and near the bottom of the screen perspective grows it past the row. Found by bisection on the
 * share (the top edge only rises as the share grows); `screenY(docY, z)` projects a point of the sheet (0 = the top of the
 * viewport, smaller is higher).
 */
export function propShare(
  screenY: (docY: number, z: number) => number,
  rect: DocRect,
  rowLift: number,
  ceilingY: number,
  stand: number,
  depth: number,
  lift = 0,
): number {
  const limit = screenY(ceilingY, rowLift);
  const topAt = (k: number): number => {
    const p = tiltPoint(rect.h, lift * k, stand * k, depth * k, 0, 0);
    return screenY(rect.y + p.y, rowLift + p.z);
  };
  if (topAt(1) >= limit) return 1;
  if (topAt(0) < limit) return 0;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 14; i += 1) {
    const mid = (lo + hi) / 2;
    if (topAt(mid) >= limit) lo = mid;
    else hi = mid;
  }
  return lo;
}

/** The row kinds whose descendants are posed. */
export const HOST_KINDS: ReadonlySet<PlaneKind> = new Set<PlaneKind>(['row', 'feature', 'prose']);

/** An element in a row is flat on screen when an ancestor between it and the row groups its subtree. */
export interface GroupingStyle {
  overflowX: string;
  overflowY: string;
  opacity: string;
  filter: string;
  clipPath: string;
  contain: string;
  mixBlendMode: string;
  maskImage?: string;
  backdropFilter?: string;
}
export function groupsSubtree(cs: GroupingStyle): boolean {
  if (cs.overflowX !== 'visible' || cs.overflowY !== 'visible') return true;
  if (cs.opacity !== '1') return true;
  if (cs.filter !== 'none' && cs.filter !== '') return true;
  if (cs.clipPath !== 'none' && cs.clipPath !== '') return true;
  if (/layout|paint|strict|content/.test(cs.contain)) return true;
  if (cs.mixBlendMode !== 'normal' && cs.mixBlendMode !== '') return true;
  if (cs.maskImage !== undefined && cs.maskImage !== 'none' && cs.maskImage !== '') return true;
  if (cs.backdropFilter !== undefined && cs.backdropFilter !== 'none' && cs.backdropFilter !== '') return true;
  return false;
}

// ── The edge drawing ────────────────────────────────────────────────────────────────────────────────────────────────

const hatches = new WeakMap<FamilyContext, string>();
let hatchSeq = 0;

/** One SVG `<pattern>` of 1px hairlines per family context, in a zero-size svg the engine poses like any plane. */
function hatchId(ctx: FamilyContext, rtl: boolean): string {
  const known = hatches.get(ctx);
  if (known) return known;
  const holder = ctx.plane({ layer: 'over', kind: 'svg', rect: { x: 0, y: 0, w: 0, h: 0 } });
  const doc = holder.el.ownerDocument;
  const id = `fly-plate-hatch-${++hatchSeq}`;
  const defs = doc.createElementNS(SVG_NS, 'defs');
  const pattern = doc.createElementNS(SVG_NS, 'pattern');
  pattern.setAttribute('id', id);
  pattern.setAttribute('patternUnits', 'userSpaceOnUse');
  pattern.setAttribute('width', String(HATCH));
  pattern.setAttribute('height', String(HATCH));
  pattern.setAttribute('patternTransform', `rotate(${rtl ? -45 : 45})`);
  const line = doc.createElementNS(SVG_NS, 'line');
  line.setAttribute('class', 'fly-plate-hatch-line');
  line.setAttribute('x1', '0.5');
  line.setAttribute('y1', '0');
  line.setAttribute('x2', '0.5');
  line.setAttribute('y2', String(HATCH));
  pattern.appendChild(line);
  defs.appendChild(pattern);
  holder.el.appendChild(defs);
  hatches.set(ctx, id);
  return id;
}

const px = (n: number): string => `${Math.round(n * 1000) / 1000}px`;
/** Below this thickness the edge is not drawn, px. */
const MIN_SHOWN = 0.25;

export interface PlateOptions {
  rtl: boolean;
  /** The camera's horizontal position (the viewport's centre): which side walls can be seen. */
  camX: number;
  /** A device frame (an inset hairline with rounded corners) on the face, for a portrait picture. */
  device: boolean;
  /** A 1px ink ring just outside the face: a keycap's outline (a picture has its own border). */
  ring: boolean;
}

/** The edge drawing of one plate: a plane in `over` with its walls, optionally the device frame on its face. */
export interface Plate {
  readonly plane: DrawingPlane;
  readonly rect: DocRect;
  readonly opts: PlateOptions;
  /** Pose it: absolute lift above the sheet, stand (rad), thickness. Writes only what changed. */
  update(f: Pick<FrameContext, 'geometry' | 'cam' | 'vp'>, lift: number, stand: number, depth: number): void;
  remove(): void;
}

export function createPlate(ctx: FamilyContext, rect: DocRect, opts: PlateOptions): Plate {
  const plane = ctx.plane({ layer: 'over', kind: 'div', rect });
  const el = plane.el as HTMLElement;
  el.classList.add('fly-plate');
  el.style.display = 'none';
  const doc = el.ownerDocument;
  const { w, h } = rect;
  const id = hatchId(ctx, opts.rtl);
  const walls = new Map<WallSide, HTMLElement>();
  for (const side of visibleSides(rect, opts.camX)) {
    const wall = doc.createElement('div');
    wall.className = 'fly-plate-wall';
    wall.setAttribute('data-wall', side);
    wall.style.width = px(wallLength(side, w, h));
    if (isShaded(side, opts.rtl)) {
      const hs = doc.createElementNS(SVG_NS, 'svg');
      hs.setAttribute('class', 'fly-plate-hatch');
      const r = doc.createElementNS(SVG_NS, 'rect');
      r.setAttribute('width', '100%');
      r.setAttribute('height', '100%');
      r.setAttribute('fill', `url(#${id})`);
      hs.appendChild(r);
      wall.appendChild(hs);
    }
    el.appendChild(wall);
    walls.set(side, wall);
  }
  let ring: HTMLElement | null = null;
  if (opts.ring) {
    ring = doc.createElement('div');
    ring.className = 'fly-plate-ring';
    ring.style.width = px(w + 2);
    ring.style.height = px(h + 2);
    el.appendChild(ring);
  }
  let frame: SVGSVGElement | null = null;
  if (opts.device) {
    const g = deviceFrame(w, h);
    frame = doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement;
    frame.setAttribute('class', 'fly-plate-frame');
    frame.style.width = px(w);
    frame.style.height = px(h);
    const r = doc.createElementNS(SVG_NS, 'rect');
    r.setAttribute('x', String(g.x));
    r.setAttribute('y', String(g.y));
    r.setAttribute('width', String(g.w));
    r.setAttribute('height', String(g.h));
    r.setAttribute('rx', String(g.r));
    r.setAttribute('ry', String(g.r));
    frame.appendChild(r);
    el.appendChild(frame);
  }
  let lastDepth = -1;
  let lastMatrix = '';
  const plate: Plate = {
    plane,
    rect,
    opts,
    update(f, lift, stand, depth) {
      const shown = depth > MIN_SHOWN;
      el.style.display = shown ? '' : 'none';
      if (!shown) {
        lastDepth = -1;
        return;
      }
      if (depth !== lastDepth) {
        lastDepth = depth;
        for (const [side, wall] of walls) {
          wall.style.height = px(depth);
          wall.style.transform = wallMatrix(side, w, h, depth);
        }
        if (frame) frame.style.transform = `translate3d(0,0,${px(depth)})`;
        if (ring) ring.style.transform = `translate3d(-1px,-1px,${px(depth)})`;
      }
      const pose = { lift, stand, yaw: 0, raise: 0 };
      plane.setPose(pose);
      // The engine writes drawing planes before the families run; writing the same matrix here keeps the edge on the
      // face in the frame the face moved in, and the engine's own next write is identical.
      const m = f.geometry.planeMatrix(plane.rect, pose, f.cam, f.vp);
      if (m !== lastMatrix) {
        el.style.transform = m;
        lastMatrix = m;
      }
    },
    remove() {
      plane.remove();
    },
  };
  return plate;
}

// ── The posed set ───────────────────────────────────────────────────────────────────────────────────────────────────

export interface PosedConfig {
  /** The elements to pose, inside a row. */
  selector: string;
  /** At most this many at once, nearest the focus row first. */
  cap: number;
  /** Draw the device frame for a portrait picture. */
  device: boolean;
  /** Draw the keycap's ring. */
  ring: boolean;
  /** Re-scan no more often than this, ms. */
  rescanMs?: number;
}

export interface Posed {
  readonly el: HTMLElement;
  readonly row: Plane;
  readonly rect: DocRect;
  /** The bottom of whatever the row holds above the element, document px (the row's top when nothing): the prop's ceiling. */
  readonly ceiling: number;
  readonly child: ChildPlane;
  readonly plate: Plate;
  /** The last local matrix written ('' when flat), so an unchanged pose writes nothing. */
  last: string;
  lastLift: number;
  /** The family's own per-element state (the keycap's press spring). */
  state: Record<string, number>;
}

interface Found extends Pickable {
  el: HTMLElement;
  row: Plane;
  rect: DocRect;
  ceiling: number;
}

const sameRect = (a: DocRect, b: DocRect): boolean => a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;

function readRect(el: HTMLElement, win: Window): DocRect | null {
  const r = el.getBoundingClientRect();
  if (r.width < 12 || r.height < 12) return null;
  return { x: r.left + win.scrollX, y: r.top + win.scrollY, w: r.width, h: r.height };
}

/** True when nothing between the element and its row groups the subtree (so a 3D pose survives to the row). */
function chainStaysSolid(el: HTMLElement, row: HTMLElement, win: Window): boolean {
  for (let node = el.parentElement; node && node !== row; node = node.parentElement) {
    if (node.hasAttribute('hidden') || node.getAttribute('aria-hidden') === 'true') return false;
    if (node.getAttribute('data-fly') === 'none') return false;
    const cs = win.getComputedStyle(node);
    if (
      groupsSubtree({
        overflowX: cs.overflowX,
        overflowY: cs.overflowY,
        opacity: cs.opacity,
        filter: cs.filter,
        clipPath: cs.clipPath,
        contain: cs.contain,
        mixBlendMode: cs.mixBlendMode,
        maskImage: cs.maskImage,
        backdropFilter: cs.getPropertyValue('backdrop-filter'),
      })
    ) {
      return false;
    }
  }
  return true;
}

/**
 * What the row holds directly above `el`: the lowest bottom edge among the previous siblings of `el` and of each ancestor
 * up to the row, above `el`'s top; the row's own top when there is none. Read in the read phase.
 */
function ceilingOf(el: HTMLElement, row: Plane, rect: DocRect, win: Window): number {
  let best = row.rect.y;
  for (let node: HTMLElement | null = el; node && node !== row.el; node = node.parentElement) {
    const prev = node.previousElementSibling as HTMLElement | null;
    if (!prev) continue;
    const r = prev.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    const bottom = r.bottom + win.scrollY;
    if (bottom <= rect.y + 0.5 && bottom > best) best = bottom;
  }
  return best;
}

export class PosedSet {
  readonly items = new Map<HTMLElement, Posed>();
  private pending: Found[] | null = null;
  private sig = '';
  private scanAt = -Infinity;
  private dirty = false;
  private disposed = false;

  constructor(
    private readonly ctx: FamilyContext,
    private readonly cfg: PosedConfig,
  ) {}

  /** A full layout pass: look again now. */
  relayout(f: FrameContext): void {
    this.sig = '';
    this.request(f, true);
  }

  /** Every frame: re-scan when the window's rows or the focus row changed (throttled), and report whether to wait. */
  watch(f: FrameContext): boolean {
    this.request(f, false);
    return this.dirty;
  }

  private signature(f: FrameContext): string {
    const first = f.planes[0];
    const last = f.planes[f.planes.length - 1];
    let focus = -1;
    let best = Infinity;
    for (const p of f.planes) {
      const d = Math.abs(p.rect.y + p.rect.h / 2 - f.cam.focusY);
      if (d < best) {
        best = d;
        focus = p.id;
      }
    }
    return `${f.planes.length}:${first ? first.id : -1}:${last ? last.id : -1}:${focus}:${f.vp.rtl ? 1 : 0}:${f.vp.w}:${f.tier}`;
  }

  private request(f: FrameContext, force: boolean): void {
    const sig = this.signature(f);
    if (sig === this.sig && !this.dirty) return;
    if (!force && f.now - this.scanAt < (this.cfg.rescanMs ?? 200)) {
      this.dirty = true;
      return;
    }
    this.sig = sig;
    this.scanAt = f.now;
    this.dirty = false;
    const planes = f.planes;
    const focusY = f.cam.focusY;
    this.ctx.measure(() => {
      if (!this.disposed) this.pending = this.scan(planes, focusY);
    });
  }

  /** In the read phase, with the page flat. */
  private scan(planes: readonly Plane[], focusY: number): Found[] {
    const found: Found[] = [];
    for (const row of planes) {
      if (!HOST_KINDS.has(row.kind)) continue;
      const win = row.el.ownerDocument.defaultView;
      if (!win) continue;
      for (const el of Array.from(row.el.querySelectorAll<HTMLElement>(this.cfg.selector))) {
        const rect = readRect(el, win);
        if (!rect) continue;
        if (!chainStaysSolid(el, row.el, win)) continue;
        found.push({
          el,
          row,
          rect,
          ceiling: ceilingOf(el, row, rect, win),
          centre: row.rect.y + row.rect.h / 2,
          top: rect.y,
        });
      }
    }
    return pickNearest(found, focusY, this.cfg.cap);
  }

  /** Take the scan's result (in the write phase, where `ctx.child` works) and drop what left the window. */
  sync(f: FrameContext, rtl: boolean, camX: number): void {
    const live = new Set<Plane>(f.planes);
    const pending = this.pending;
    this.pending = null;
    if (pending) {
      const want = new Set(pending.map((p) => p.el));
      for (const [el, item] of [...this.items]) if (!want.has(el)) this.drop(el, item);
      for (const p of pending) {
        const had = this.items.get(p.el);
        if (
          had &&
          had.row === p.row &&
          sameRect(had.rect, p.rect) &&
          had.ceiling === p.ceiling &&
          had.plate.opts.rtl === rtl
        ) {
          if (had.plate.opts.camX === camX) continue;
        }
        if (had) this.drop(p.el, had);
        const child = this.ctx.child(p.el, p.row);
        if (!child) continue;
        const plate = createPlate(this.ctx, p.rect, {
          rtl,
          camX,
          device: this.cfg.device && isPortrait(p.rect),
          ring: this.cfg.ring,
        });
        this.items.set(p.el, {
          el: p.el,
          row: p.row,
          rect: p.rect,
          ceiling: p.ceiling,
          child,
          plate,
          last: '',
          lastLift: NaN,
          state: {},
        });
      }
    }
    for (const [el, item] of [...this.items]) if (!live.has(item.row)) this.drop(el, item);
  }

  /**
   * Pose one element: its lift off the row, its stand and its thickness, all already scaled by the camera's rise. Writes
   * only when something changed; a rise of 0 gives the page back as it was.
   */
  pose(f: FrameContext, item: Posed, lift: number, stand: number, depth: number): void {
    const flat = depth <= 0 && lift <= 0 && stand === 0;
    const m = flat ? '' : tiltMatrix(item.rect.h, lift, stand, depth);
    const rowLift = item.row.pose.lift;
    if (m === item.last && rowLift === item.lastLift) return;
    item.last = m;
    item.lastLift = rowLift;
    item.child.setLocal(flat ? null : m);
    item.plate.update(f, rowLift + lift, stand, flat ? 0 : depth);
  }

  private drop(el: HTMLElement, item: Posed): void {
    this.items.delete(el);
    item.child.release();
    item.plate.remove();
  }

  dispose(): void {
    this.disposed = true;
    for (const [el, item] of [...this.items]) this.drop(el, item);
    this.pending = null;
  }
}
