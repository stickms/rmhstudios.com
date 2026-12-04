/**
 * The run-out (Sprint 16, feature 19, FR-3; reference REF-F39, E26): glide, the spacer at the end of an ended list and
 * the platform drawn on the sheet below the last row.
 *
 * The family is the one place the feature meets the engine: `mount` attaches the wheel, click and stop listeners
 * (`../glide`) and `frame` runs the glide's step and eases the spacer (`../runout`). Both are tier-independent
 * (`minTier` 0), and neither keeps a frame going once it has settled: a glide returns `false` when it ends, and the
 * spacer when it has reached its target, so nothing of this feature is pending at rest.
 *
 * The platform, engraved in ink (R1) and drawn only while the spacer is open:
 *  - a dimension line across the strip's full width with an end tick at each side and the label "page W = {{w}} px"
 *    (the strip's real width, in the locale's digits) set into a gap in the line;
 *  - a raised pad (a slab with four walls, the shaded ones hatched, a 1px ring at the top) `PAD_DEPTH_VH` of the
 *    viewport deep, or as deep as the run-out has room for, and, flaring from its sides to the strip's edges, two
 *    hatched wings;
 *  - a resting bead on the pad (feature 22's ball): an ink node with satellites on hairlines, standing still.
 *
 * Everything is a posed drawing plane in `under` (the bead in `over`): nothing is placed in screen space (P-5). Wings and
 * bead are left out where they would meet chrome (P-7). The pad's top face and a `div` in the tail's `hud` layer are
 * handed to `runout.onPad` for feature 22's start bar (the drawing layers are inert; only `hud` takes real buttons).
 */
import { kickGlobe } from '../globe';
import { attachGlide, type GlideHandle } from '../glide';
import {
  createSpacer,
  documentChanged,
  fill,
  KICK_MAX_VH,
  KICK_MIN,
  labelWidth,
  overscrollPx,
  padDown,
  padUp,
  PAD_LIFT,
  platformGeometry,
  runoutHeight,
  runoutWanted,
  easeToward,
  trimWing,
  wingShare,
  DIM_TICK,
  WING_HATCH,
  type Platform,
  type Spacer,
} from '../runout';
import type { DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, Pose } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { isShaded, visibleSides, wallLength, wallMatrix, type WallSide } from './slabs';

const SVG_NS = 'http://www.w3.org/2000/svg';
const REST: Pose = { lift: 0, stand: 0, yaw: 0, raise: 0 };
/** The bead's box, px, and the satellites around it. */
export const BEAD_BOX = 44;
export const BEAD_RADIUS = 6;
export const SAT_RADIUS = 2.5;
export const SAT_DISTANCE = 15;
/** The dimension plane's height, px. */
const DIM_H = 24;
/** A change of opacity smaller than this is not written. */
const FADE_STEP = 0.02;

interface Drawn {
  key: string;
  planes: DrawingPlane[];
  /** The planes that fade in with the spacer (not the pad's top face or the hud: those carry no ink). */
  inked: HTMLElement[];
  opacity: number;
}

let ctx: FamilyContext | null = null;
let handle: GlideHandle | null = null;
let spacer: Spacer | null = null;
let guard: MarkGuard | null = null;
let drawn: Drawn | null = null;
let open = false;
let peak = 0;
let invalidated = 0;
let hatchSeq = 0;

// ── The platform ────────────────────────────────────────────────────────────────────────────────────────────────────

function svgEl<K extends string>(doc: Document, tag: K, attrs: Record<string, string>): SVGElement {
  const el = doc.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
}

const n = (v: number): string => String(Math.round(v * 100) / 100);

/** The 1px diagonal hatch the wings and the shaded walls are filled with, as a pattern defined in the svg that uses it. */
function hatchDefs(doc: Document, svg: SVGElement): string {
  const id = `fly-ro-hatch-${++hatchSeq}`;
  const defs = svgEl(doc, 'defs', {});
  const pattern = svgEl(doc, 'pattern', {
    id,
    patternUnits: 'userSpaceOnUse',
    width: String(WING_HATCH),
    height: String(WING_HATCH),
  });
  const line = svgEl(doc, 'line', {
    class: 'fly-ro-hatch-line',
    x1: '0.5',
    y1: '0',
    x2: '0.5',
    y2: String(WING_HATCH),
  });
  pattern.appendChild(line);
  defs.appendChild(pattern);
  svg.appendChild(defs);
  return id;
}

/** The posed plane straight away: the engine poses drawing planes before the families run, so a new one would stand flat for a frame. */
function pose(plane: DrawingPlane, f: FrameContext, p: Partial<Pose> = {}): void {
  (plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(plane.rect, { ...REST, ...p }, f.cam, f.vp);
}

function dimension(c: FamilyContext, f: FrameContext, geo: Platform, label: string): DrawingPlane {
  const w = geo.dim.x1 - geo.dim.x0;
  const rect: DocRect = { x: geo.dim.x0, y: geo.dim.y - DIM_H / 2, w, h: DIM_H };
  const plane = c.plane({ layer: 'under', kind: 'svg', rect });
  const el = plane.el as unknown as SVGElement;
  const doc = el.ownerDocument;
  el.setAttribute('class', 'fly-plane fly-ro-dim');
  const mid = DIM_H / 2;
  const gap = Math.min(w - 16, labelWidth(label));
  const a = Math.max(0.5, w / 2 - gap / 2);
  const b = Math.min(w - 0.5, w / 2 + gap / 2);
  const path = (d: string): void => {
    el.appendChild(svgEl(doc, 'path', { class: 'fly-ro-dim-line', d }));
  };
  path(`M0.5 ${mid}H${n(a)}M${n(b)} ${mid}H${n(w - 0.5)}`);
  path(`M0.5 ${mid - DIM_TICK}V${mid + DIM_TICK}M${n(w - 0.5)} ${mid - DIM_TICK}V${mid + DIM_TICK}`);
  const text = svgEl(doc, 'text', { class: 'fly-ro-label', x: n(w / 2), y: String(mid) });
  text.textContent = label;
  el.appendChild(text);
  pose(plane, f);
  return plane;
}

/** The two wings as one plane; `shares` is how much of each (physical left, right) is drawn, 0 for none. */
function wings(c: FamilyContext, f: FrameContext, geo: Platform, shares: readonly [number, number]): DrawingPlane {
  const { rect: whole, pad } = geo;
  const rect: DocRect = { x: whole.x, y: pad.y, w: whole.w, h: pad.h };
  const plane = c.plane({ layer: 'under', kind: 'svg', rect });
  const el = plane.el as unknown as SVGElement;
  const doc = el.ownerDocument;
  el.setAttribute('class', 'fly-plane fly-ro-wings');
  const id = hatchDefs(doc, el);
  const wing = geo.wings[0].w;
  const h = rect.h;
  const W = rect.w;
  const [sl, sr] = shares;
  const shapes: string[] = [];
  // A ramp from the pad's side, at the pad's height, down to the sheet at its outer end.
  if (sl > 0) shapes.push(`${n(wing)},0.5 ${n(wing)},${n(h - 0.5)} ${n(wing - sl * wing + 0.5)},${n(h - 0.5)}`);
  if (sr > 0)
    shapes.push(`${n(W - wing)},0.5 ${n(W - wing)},${n(h - 0.5)} ${n(W - wing + sr * wing - 0.5)},${n(h - 0.5)}`);
  for (const points of shapes) {
    el.appendChild(svgEl(doc, 'polygon', { class: 'fly-ro-wing', points, fill: `url(#${id})` }));
  }
  pose(plane, f);
  return plane;
}

/**
 * How much of each wing can be drawn without meeting chrome (P-7), judged where the platform is seen closest and
 * widest: from the end of the run-out, the camera's resting place on it.
 */
function wingShares(f: FrameContext, geo: Platform): [number, number] {
  const g = guard;
  if (!g) return [1, 1];
  const vp = { ...f.vp, scrollY: Math.max(0, geo.rect.y + geo.rect.h - f.vp.h) };
  const rest: FrameContext = { ...f, vp, cam: f.geometry.camera(vp, f.cam.progress) };
  const share = (side: 'left' | 'right', wing: DocRect): number =>
    wingShare((s) => g.blocked(`wing-${side}-${s}`, rest, trimWing(wing, side, s)));
  return [share('left', geo.wings[0]), share('right', geo.wings[1])];
}

function padPlane(c: FamilyContext, f: FrameContext, geo: Platform): DrawingPlane {
  const plane = c.plane({ layer: 'under', kind: 'div', rect: geo.pad });
  const el = plane.el as HTMLElement;
  const doc = el.ownerDocument;
  el.classList.add('fly-ro-pad');
  const { w, h } = geo.pad;
  const sides: WallSide[] = visibleSides(geo.pad, f.vp.w / 2);
  for (const side of sides) {
    const wall = doc.createElement('div');
    wall.className = 'fly-ro-wall';
    wall.setAttribute('data-wall', side);
    wall.style.width = `${n(wallLength(side, w, h))}px`;
    wall.style.height = `${PAD_LIFT}px`;
    wall.style.transform = wallMatrix(side, w, h, PAD_LIFT);
    if (isShaded(side, f.vp.rtl)) {
      const hatch = svgEl(doc, 'svg', { class: 'fly-ro-wall-hatch' });
      const id = hatchDefs(doc, hatch);
      hatch.appendChild(svgEl(doc, 'rect', { width: '100%', height: '100%', fill: `url(#${id})` }));
      wall.appendChild(hatch);
    }
    el.appendChild(wall);
  }
  const ring = doc.createElement('div');
  ring.className = 'fly-ro-ring';
  ring.style.width = `${n(w + 2)}px`;
  ring.style.height = `${n(h + 2)}px`;
  ring.style.transform = `translate3d(0,0,${PAD_LIFT}px)`;
  el.appendChild(ring);
  pose(plane, f);
  return plane;
}

function bead(c: FamilyContext, f: FrameContext, geo: Platform): DrawingPlane | null {
  const { pad } = geo;
  // On the pad's start side, clear of the globe's lane on a phone and of the middle where the start bar stands.
  const cx = pad.x + pad.w * (f.vp.rtl ? 0.75 : 0.25);
  const rect: DocRect = { x: cx - BEAD_BOX / 2, y: pad.y + pad.h / 2 - BEAD_BOX / 2, w: BEAD_BOX, h: BEAD_BOX };
  if (pad.h < BEAD_BOX || pad.w < BEAD_BOX * 2) return null;
  if (guard?.blocked('bead', f, rect)) return null;
  const plane = c.plane({ layer: 'over', kind: 'svg', rect, pose: { lift: PAD_LIFT } });
  const el = plane.el as unknown as SVGElement;
  const doc = el.ownerDocument;
  el.setAttribute('class', 'fly-plane fly-ro-bead');
  const m = BEAD_BOX / 2;
  const sats = [-90, 30, 150];
  for (const deg of sats) {
    const a = (deg * Math.PI) / 180;
    const x = m + Math.cos(a) * SAT_DISTANCE;
    const y = m + Math.sin(a) * SAT_DISTANCE;
    el.appendChild(svgEl(doc, 'line', { class: 'fly-ro-spoke', x1: n(m), y1: n(m), x2: n(x), y2: n(y) }));
    el.appendChild(svgEl(doc, 'circle', { class: 'fly-ro-sat', cx: n(x), cy: n(y), r: String(SAT_RADIUS) }));
  }
  el.appendChild(svgEl(doc, 'circle', { class: 'fly-ro-core', cx: n(m), cy: n(m), r: String(BEAD_RADIUS) }));
  pose(plane, f, { lift: PAD_LIFT });
  return plane;
}

function clear(): void {
  if (!drawn) return;
  padDown();
  for (const p of drawn.planes) p.remove();
  drawn = null;
}

function build(c: FamilyContext, f: FrameContext, geo: Platform, key: string): void {
  clear();
  const width = Math.round(geo.rect.w);
  const label = fill(c.labels['runout-page-width'] ?? 'page W = {{w}} px', { w: c.format.number(width) });
  const planes: DrawingPlane[] = [];
  const inked: HTMLElement[] = [];
  const add = (p: DrawingPlane | null, ink = true): DrawingPlane | null => {
    if (!p) return null;
    planes.push(p);
    if (ink) inked.push(p.el as HTMLElement);
    return p;
  };
  add(dimension(c, f, geo, label));
  if (geo.pad.h > 0) {
    // The wings come in from the strip's edges as far as they must not to meet chrome (P-7).
    const shares = wingShares(f, geo);
    if (shares[0] > 0 || shares[1] > 0) add(wings(c, f, geo, shares));
    // The pad's own element is a 3D context (`preserve-3d`), which an opacity on it would flatten: its walls and ring fade.
    const pad = add(padPlane(c, f, geo), false);
    if (pad) for (const part of Array.from((pad.el as HTMLElement).children)) inked.push(part as HTMLElement);
    add(bead(c, f, geo));
  }
  const top = c.plane({ layer: 'under', kind: 'div', rect: geo.pad, pose: { lift: PAD_LIFT } });
  const hud = c.plane({ layer: 'hud', kind: 'div', rect: geo.pad, pose: { lift: PAD_LIFT } });
  (top.el as HTMLElement).classList.add('fly-ro-top');
  (hud.el as HTMLElement).classList.add('fly-ro-hud');
  pose(top, f, { lift: PAD_LIFT });
  pose(hud, f, { lift: PAD_LIFT });
  add(top, false);
  add(hud, false);
  drawn = { key, planes, inked, opacity: -1 };
  padUp({ plane: top, hud, ctx: c }, geo.rect);
}

function fade(o: number): void {
  if (!drawn) return;
  const next = Math.min(1, Math.max(0, o));
  if (next === drawn.opacity) return;
  if (Math.abs(next - drawn.opacity) < FADE_STEP && next !== 0 && next !== 1) return;
  drawn.opacity = next;
  for (const el of drawn.inked) el.style.opacity = next >= 1 ? '' : String(Math.round(next * 100) / 100);
}

function platform(c: FamilyContext, f: FrameContext, sp: Spacer): void {
  const room = runoutHeight(f.vp.h);
  if (sp.height <= 0 || !Number.isFinite(sp.top) || room <= 0 || f.strip.right - f.strip.left <= 0) {
    clear();
    return;
  }
  const geo = platformGeometry({ top: sp.top, left: f.strip.left, right: f.strip.right, h: f.vp.h });
  const key = [
    geo.rect.x,
    geo.rect.y,
    geo.rect.w,
    geo.rect.h,
    f.vp.rtl,
    f.vp.w,
    c.labels['runout-page-width'] ?? '',
  ].join('|');
  if (!drawn || drawn.key !== key) build(c, f, geo, key);
  fade(sp.height / room);
}

// ── The frame ───────────────────────────────────────────────────────────────────────────────────────────────────────

/** The spacer's step and the platform; true while the spacer is still moving. */
function runout(c: FamilyContext, f: FrameContext, sp: Spacer): boolean {
  const room = runoutHeight(f.vp.h);
  open = runoutWanted({ ended: sp.ended, endTop: sp.top, scrollY: f.vp.scrollY, h: f.vp.h, open });
  const target = open ? room : 0;
  let moving = false;
  if (sp.height !== target) {
    const next = easeToward(sp.height, target, f.dt > 0 ? f.dt : 1 / 60);
    sp.set(next);
    moving = next !== target;
    // The document is taller or shorter: the engine measures it again (never on every px of the ease).
    if (Math.abs(next - invalidated) >= 8 || next === target) {
      invalidated = next;
      documentChanged();
    }
  }
  platform(c, f, sp);
  // The globe feels the release: it turns a little as the reader comes back off the platform.
  const over = overscrollPx(f.vp.scrollY, f.vp.h, sp.top, sp.height);
  if (over > peak) peak = over;
  if (over < 1) {
    if (peak >= KICK_MIN) kickGlobe(-Math.min(peak, KICK_MAX_VH * f.vp.h));
    peak = 0;
  }
  return moving;
}

export const family: DrawingFamily = {
  id: 'runout',
  minTier: 0,
  mount(c) {
    ctx = c;
    const win = window;
    const doc = document;
    guard = createGuard(c, doc);
    spacer = createSpacer(doc, c.labels['runout-end'] ?? 'End of the list');
    handle = attachGlide({
      win,
      doc,
      request: () => c.request('scroll'),
      state: () => c.state(),
      onState: (fn) => c.on('state', fn),
    });
    // 15's click-to-scroll (FR-3: "smooth only if 19's glide is active") reads this: `active()` is whether the glide
    // may run now (the flyover active, a fine pointer, no dialog), and `to(y)` glides there with the in-page link's
    // curve, so the two never run side by side (a later wheel, key or press ends it like any glide).
    c.share('glide', {
      active: () => handle?.glide.enabled ?? false,
      to: (y: number) => handle?.glide.to(y) ?? false,
    });
  },
  layout(f) {
    const c = ctx;
    const sp = spacer;
    if (!c || !sp) return;
    guard?.sample(f.vp.h);
    // Where the page ends and whether the list has ended are read flat, in the next frame's read phase.
    c.measure(() => {
      sp.sample(window.scrollY);
    });
  },
  frame(f) {
    const c = ctx;
    const sp = spacer;
    if (!c || !sp) return false;
    let keep = handle?.frame(f.now, f.vp.scrollY) ?? false;
    if (runout(c, f, sp)) keep = true;
    return keep;
  },
  unmount() {
    handle?.detach();
    handle = null;
    clear();
    const had = spacer?.remove() ?? false;
    spacer = null;
    guard = null;
    ctx = null;
    open = false;
    peak = 0;
    invalidated = 0;
    if (had) {
      // The document is shorter again: keep the reader inside it (the browser would clamp it too, at its next layout; this does it in the same breath).
      const max = Math.max(0, document.documentElement.scrollHeight - window.innerHeight);
      if (window.scrollY > max) window.scrollTo({ top: max, left: window.scrollX, behavior: 'instant' });
    }
  },
};
