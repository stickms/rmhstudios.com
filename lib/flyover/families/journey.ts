/**
 * The journey lines (Sprint 16, feature 09; REF-F37, E23; plan §The globe).
 *
 * On a desktop the sidebar's current section is tied to the scene: from a 4 px dot on the sidebar's rule, level with the
 * current section's word, curved hairlines fan out across the sheet to the start of every band and station in the
 * window, each ending in a 3 px ring on the strip's edge; the line to the band at the reading row is drawn in the ink,
 * the others in the muted ink. They lie on the sheet in the `margin` layer, as short tiles of it, so they follow its
 * bend. The sidebar is flat chrome and the sheet is seen in perspective, so the dot's place on the sheet is found by
 * inverting `geometry.project` for the rule's viewport point (the sheet runs on without end past the strip, V-17), and
 * the dot and the rings are ellipses that look round in the viewport wherever the sheet is foreshortened.
 *
 * The same family carries the globe's half of the flyover (`../globe.ts`): the keep-out around the docked globe, the
 * follow of its open state and the kick, on a phone as well as a desktop. On a phone it draws nothing.
 *
 * Drawing is pure geometry (`fanTargets`, `fanPaths`, `docYAtViewportY`), tested on synthetic planes in node. The page is
 * read only through `ctx.measure` (the engine's read phase) and the sidebar's own box; a frame writes attributes only.
 */
import { DESKTOP_MIN_W, installGlobe, type Box, type GlobeEnv, pageGlobeEnv } from '../globe';
import type {
  Band,
  Camera,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  Geometry,
  Ink,
  MarginSlot,
  Plane,
  Viewport,
} from '../types';

const SVG_NS = 'http://www.w3.org/2000/svg';
/** The dot on the rule, the ring at a band's start: diameters in px. */
export const DOT_D = 4;
export const RING_D = 3;
/** The most lines in the fan. */
export const FAN_MAX = 12;
/** The height of one tile of the sheet the lines are drawn on, doc px. */
export const TILE_H = 256;
/** The lane reserved beside the strip so no other family claims the gutter the fan crosses, px (the desktop gutter is 48). */
const LANE_W = 48;
const LANE_MIN_W = 16;
/** Targets closer than this in the document are one target, px. */
const MERGE_PX = 2;
/** Room around the lines inside a tile, so a ring or the dot is never clipped by the tile's edge, px. */
const PAD = 4;
/** The least magnification a mark is counter-scaled by (a sheet seen edge-on would otherwise blow it up), viewport px per px. */
const MIN_SCALE = 0.2;
/** How far past the strip's edge, in viewport widths, the tiles reach to hold the dot on the sidebar's rule. */
const REACH = 1.25;

/** How much the sheet is magnified at a point: viewport px per document px, across and down. */
export interface Scale {
  sx: number;
  sy: number;
}

export interface FanTarget extends Partial<Scale> {
  /** The document row the line ends at. */
  y: number;
  /** Index into bands, -1 for a station that is in no band. */
  band: number;
}

/** What the page says about the sidebar, read once per layout pass. */
export interface SidebarRead {
  /** The current section's word, viewport px; null when no section is current. */
  link: Box | null;
  /** The viewport x of the sidebar's rule, the edge toward the page. */
  rule: number;
}

export interface JourneyEnv extends GlobeEnv {
  /** The sidebar's current section, or null when the sidebar is not displayed. */
  sidebar(): SidebarRead | null;
}

export function pageJourneyEnv(): JourneyEnv {
  return {
    ...pageGlobeEnv(),
    sidebar: () => {
      const side = document.querySelector('.site-sidebar');
      if (!side) return null;
      const r = side.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) return null;
      // The rule is the page column's 1px border, just past the sidebar's cell. The dot sits against it, wholly on the
      // page's side: the sidebar's own ground (the chrome above the scene) would hide half of one centred on it.
      const rule = document.documentElement.dir === 'rtl' ? r.left - DOT_D / 2 : r.right + DOT_D / 2;
      const el = side.querySelector(".site-sidebar__link[aria-current='page']");
      if (!el) return { link: null, rule };
      const l = el.getBoundingClientRect();
      if (l.width <= 0 || l.height <= 0) return { link: null, rule };
      return {
        link: { left: l.left, top: l.top, right: l.right, bottom: l.bottom, width: l.width, height: l.height },
        rule,
      };
    },
  };
}

/** The band the reading row is in, or -1. */
export function focusBand(bands: readonly Band[], focusY: number): number {
  for (let i = 0; i < bands.length; i += 1) {
    const b = bands[i] as Band;
    if (focusY >= b.start && focusY < b.end) return i;
  }
  return -1;
}

/**
 * The document row whose projection (at x) meets viewport row `vy`: the sidebar's word is flat chrome at a fixed row of
 * the viewport, and the dot has to sit exactly there, so it is posed on the sheet where the sheet is seen at that row. A
 * bisection over the window; the projected row is increasing in the document row. Falls back to the flat answer when the
 * window does not bracket it.
 */
export function docYAtViewportY(
  geometry: Geometry,
  cam: Camera,
  vp: Viewport,
  x: number,
  vy: number,
  from = vp.scrollY - 2 * vp.h,
  to = vp.scrollY + 4 * vp.h,
): number {
  const at = (y: number): number => {
    const p = geometry.project(x, y, 0, cam, vp);
    return Number.isFinite(p.y) ? p.y : Number.NaN;
  };
  let lo = from;
  let hi = to;
  const flat = vp.scrollY + vy;
  const a = at(lo);
  const b = at(hi);
  if (!(a <= vy && b >= vy)) return flat;
  for (let i = 0; i < 40 && hi - lo > 0.05; i += 1) {
    const mid = (lo + hi) / 2;
    const m = at(mid);
    if (Number.isNaN(m)) return flat;
    if (m < vy) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

/**
 * The document x whose projection (at row `y`) meets viewport x `vx`: where the sheet, which runs on without end past the
 * strip, is under the sidebar's rule. The projected x is increasing in the document x; `from`..`to` is the search reach.
 * Falls back to `fallback` when the reach does not bracket it.
 */
export function docXAtViewportX(
  geometry: Geometry,
  cam: Camera,
  vp: Viewport,
  y: number,
  vx: number,
  from: number,
  to: number,
  fallback: number,
): number {
  const at = (x: number): number => {
    const p = geometry.project(x, y, 0, cam, vp);
    return Number.isFinite(p.x) ? p.x : Number.NaN;
  };
  let lo = from;
  let hi = to;
  const a = at(lo);
  const b = at(hi);
  if (!(a <= vx && b >= vx)) return fallback;
  for (let i = 0; i < 40 && hi - lo > 0.05; i += 1) {
    const mid = (lo + hi) / 2;
    const m = at(mid);
    if (Number.isNaN(m)) return fallback;
    if (m < vx) lo = mid;
    else hi = mid;
  }
  return (lo + hi) / 2;
}

/** The magnification of the sheet at (x, y): the projected distance of one document px across and down. */
export function scaleAt(geometry: Geometry, cam: Camera, vp: Viewport, x: number, y: number): Scale {
  const p = geometry.project(x, y, 0, cam, vp);
  const px = geometry.project(x + 1, y, 0, cam, vp);
  const py = geometry.project(x, y + 1, 0, cam, vp);
  const clamp = (v: number): number => (Number.isFinite(v) && v > MIN_SCALE ? v : MIN_SCALE);
  return { sx: clamp(Math.abs(px.x - p.x)), sy: clamp(Math.abs(py.y - p.y)) };
}

/**
 * The rows the fan ends at: every band's start and every station's top that the sheet shows inside the viewport, merged
 * when within `MERGE_PX`, the nearest `FAN_MAX` to the reading row, in document order.
 */
export function fanTargets(
  bands: readonly Band[],
  planes: readonly Plane[],
  geometry: Geometry,
  cam: Camera,
  vp: Viewport,
  x: number,
): FanTarget[] {
  const seen: FanTarget[] = [];
  const add = (y: number, band: number): void => {
    if (seen.some((t) => Math.abs(t.y - y) <= MERGE_PX)) return;
    const p = geometry.project(x, y, 0, cam, vp);
    if (!Number.isFinite(p.y) || p.y < 0 || p.y > vp.h) return;
    seen.push({ y, band, ...scaleAt(geometry, cam, vp, x, y) });
  };
  bands.forEach((b, i) => add(b.start, i));
  for (const pl of planes) if (pl.kind === 'station') add(pl.rect.y, pl.band);
  seen.sort((a, b) => Math.abs(a.y - cam.focusY) - Math.abs(b.y - cam.focusY));
  return seen.slice(0, FAN_MAX).sort((a, b) => a.y - b.y);
}

const n = (v: number): string => (Math.round(v * 10) / 10).toString();

export interface FanInput {
  /** The dot's place on the sheet (under the sidebar's rule) and the strip's edge, doc x; the fan runs from the first to the second. */
  ruleX: number;
  edgeX: number;
  /** The dot's row, doc y. */
  dotY: number;
  targets: readonly FanTarget[];
  /** The band at the reading row, -1 for none. */
  active: number;
}
export interface FanPaths {
  /** Subpaths of the lines to the other bands / to the active band. */
  lines: string;
  activeLine: string;
  rings: string;
  activeRing: string;
}

/**
 * An ellipse of diameter `d` in the viewport at (cx, cy) as a closed path (two arcs): `sx` and `sy` are the sheet's
 * magnification there, so the mark is `d` px across and down once projected.
 */
export function circlePath(cx: number, cy: number, d: number, sx = 1, sy = 1): string {
  const rx = d / 2 / sx;
  const ry = d / 2 / sy;
  return `M${n(cx - rx)} ${n(cy)}a${n(rx)} ${n(ry)} 0 1 0 ${n(2 * rx)} 0a${n(rx)} ${n(ry)} 0 1 0 ${n(-2 * rx)} 0`;
}

/**
 * The fan: a cubic Bezier from the dot to each target, leaving and arriving level (control points half way across), the
 * line stopping at the ring's edge. Mirrors by itself: `edgeX` lies on the other side of `ruleX` in a right-to-left page.
 */
export function fanPaths(input: FanInput): FanPaths {
  const out: FanPaths = { lines: '', activeLine: '', rings: '', activeRing: '' };
  const dir = input.edgeX >= input.ruleX ? 1 : -1;
  const mid = (input.ruleX + input.edgeX) / 2;
  for (const t of input.targets) {
    const on = input.active >= 0 && t.band === input.active;
    const end = input.edgeX - (dir * RING_D) / 2 / (t.sx ?? 1);
    const line = `M${n(input.ruleX)} ${n(input.dotY)}C${n(mid)} ${n(input.dotY)} ${n(mid)} ${n(t.y)} ${n(end)} ${n(t.y)}`;
    const ring = circlePath(input.edgeX, t.y, RING_D, t.sx, t.sy);
    if (on) {
      out.activeLine += line;
      out.activeRing += ring;
    } else {
      out.lines += line;
      out.rings += ring;
    }
  }
  return out;
}

/** The tile slots (row index of `TILE_H`) a span of document rows touches. */
export function tileSlots(top: number, bottom: number): number[] {
  const first = Math.floor((top - PAD) / TILE_H);
  const last = Math.floor((bottom + PAD) / TILE_H);
  const out: number[] = [];
  for (let s = Math.max(0, first); s <= last && out.length < 64; s += 1) out.push(s);
  return out;
}

interface Tile {
  plane: DrawingPlane;
  lines: Element;
  activeLine: Element;
  rings: Element;
  activeRing: Element;
  dot: Element;
  /** The geometry the tile's rect and view box were last written for. */
  placed: string;
}

export function createJourney(env: JourneyEnv = pageJourneyEnv()): DrawingFamily {
  let ctx: FamilyContext | null = null;
  let offs: Array<() => void> = [];
  const tiles = new Map<number, Tile>();
  let slot: MarginSlot | null = null;
  let side: SidebarRead | null = null;
  let dirty = true;
  let seen = '';

  function makeTile(c: FamilyContext): Tile {
    const plane = c.plane({ layer: 'margin', kind: 'svg', rect: { x: 0, y: 0, w: 1, h: 1 } });
    const svg = plane.el as unknown as Element;
    svg.setAttribute('class', 'fly-plane fly-journey');
    const doc = svg.ownerDocument;
    const mk = (cls: string, tag: 'path' | 'ellipse'): Element => {
      const el = doc.createElementNS(SVG_NS, tag);
      el.setAttribute('class', cls);
      svg.appendChild(el);
      return el;
    };
    return {
      plane,
      lines: mk('fly-journey-line', 'path'),
      activeLine: mk('fly-journey-line', 'path'),
      rings: mk('fly-journey-ring', 'path'),
      activeRing: mk('fly-journey-ring', 'path'),
      dot: mk('fly-journey-dot', 'ellipse'),
      placed: '',
    };
  }

  const show = (tile: Tile, on: boolean): void => {
    const style = (tile.plane.el as unknown as HTMLElement).style;
    const want = on ? '' : 'none';
    if (style.display !== want) style.display = want;
  };

  function hideAll(): void {
    for (const t of tiles.values()) show(t, false);
    seen = '';
  }

  /** (Re)serve the lane between the sidebar's rule and the strip. */
  function reserve(c: FamilyContext, f: FrameContext): void {
    slot?.release();
    slot = null;
    if (f.vp.w < DESKTOP_MIN_W) return;
    const h = Math.max(1, f.strip.bottom - f.strip.top);
    slot = c.margins.reserve({
      family: 'journey',
      side: 'start',
      y: f.strip.top,
      h,
      w: LANE_W,
      minW: LANE_MIN_W,
      priority: 0,
    });
  }

  function draw(c: FamilyContext, f: FrameContext, inkKey: string): void {
    const link = side?.link ?? null;
    if (!slot || slot.rect.w <= 0 || !link || !side || f.vp.w < DESKTOP_MIN_W) return hideAll();
    // The strip's edge on the sidebar's side: where the rings go. Past it the sheet runs on to the rule.
    const edgeX = f.vp.rtl ? f.strip.right : f.strip.left;
    const reach = REACH * f.vp.w;
    const far = f.vp.rtl ? edgeX + reach : edgeX - reach;
    const dotVy = (link.top + link.bottom) / 2;
    const dotY = docYAtViewportY(f.geometry, f.cam, f.vp, edgeX, dotVy);
    const flat = f.vp.rtl ? edgeX + slot.rect.w : edgeX - slot.rect.w;
    const lo = Math.min(edgeX, far);
    const hi = Math.max(edgeX, far);
    const ruleX = docXAtViewportX(f.geometry, f.cam, f.vp, dotY, side.rule, lo, hi, flat);
    const targets = fanTargets(f.bands, f.planes, f.geometry, f.cam, f.vp, edgeX);
    const active = focusBand(f.bands, f.cam.focusY);
    if (targets.length === 0) return hideAll();
    const dotScale = scaleAt(f.geometry, f.cam, f.vp, ruleX, dotY);
    const paths = fanPaths({ ruleX, edgeX, dotY, targets, active });
    let top = dotY;
    let bottom = dotY;
    for (const t of targets) {
      top = Math.min(top, t.y);
      bottom = Math.max(bottom, t.y);
    }
    const key = [
      paths.lines,
      paths.activeLine,
      paths.rings,
      paths.activeRing,
      n(dotY),
      n(ruleX),
      n(dotScale.sx),
      edgeX,
      inkKey,
    ].join('|');
    if (key === seen) return;
    seen = key;
    const ink: Ink = f.ink;
    const slots = tileSlots(top - DOT_D / dotScale.sy, bottom + DOT_D);
    const used = new Set(slots);
    const x = Math.min(edgeX, far) - PAD;
    const w = Math.abs(far - edgeX) + 2 * PAD;
    for (const s of slots) {
      let tile = tiles.get(s);
      if (!tile) {
        tile = makeTile(c);
        tiles.set(s, tile);
      }
      const placed = `${x}|${w}|${s}`;
      if (tile.placed !== placed) {
        tile.placed = placed;
        tile.plane.setRect({ x, y: s * TILE_H, w, h: TILE_H });
        // The user space of a tile is the document's: the same path data is drawn on every tile and clipped to it.
        tile.plane.el.setAttribute('viewBox', `${x} ${s * TILE_H} ${w} ${TILE_H}`);
      }
      show(tile, true);
      tile.lines.setAttribute('d', paths.lines);
      tile.lines.setAttribute('stroke', ink.muted);
      tile.activeLine.setAttribute('d', paths.activeLine);
      tile.activeLine.setAttribute('stroke', ink.text);
      tile.rings.setAttribute('d', paths.rings);
      tile.rings.setAttribute('stroke', ink.muted);
      tile.activeRing.setAttribute('d', paths.activeRing);
      tile.activeRing.setAttribute('stroke', ink.text);
      tile.dot.setAttribute('cx', n(ruleX));
      tile.dot.setAttribute('cy', n(dotY));
      tile.dot.setAttribute('rx', n(DOT_D / 2 / dotScale.sx));
      tile.dot.setAttribute('ry', n(DOT_D / 2 / dotScale.sy));
      tile.dot.setAttribute('fill', ink.text);
    }
    for (const [s, tile] of tiles) if (!used.has(s)) show(tile, false);
  }

  return {
    id: 'journey',
    minTier: 1,
    mount(c) {
      ctx = c;
      dirty = true;
      seen = '';
      offs = [
        installGlobe(c, env),
        c.on('layout', () => {
          dirty = true;
        }),
        c.on('theme', () => {
          dirty = true;
          c.request('layout');
        }),
        c.on('tier', () => {
          dirty = true;
          c.request('layout');
        }),
      ];
    },
    layout(f) {
      const c = ctx;
      if (!c) return;
      reserve(c, f);
      // The sidebar's word is read in the engine's read phase, with every pose cleared.
      c.measure(() => {
        side = env.sidebar();
        dirty = true;
        seen = '';
      });
    },
    frame(f) {
      if (!ctx) return false;
      if (f.vp.w < DESKTOP_MIN_W) {
        if (tiles.size > 0) hideAll();
        return false;
      }
      if (side === null && !dirty) return false;
      dirty = false;
      draw(ctx, f, `${f.ink.text}|${f.ink.muted}`);
      return false;
    },
    unmount() {
      for (const o of offs) o();
      offs = [];
      slot?.release();
      slot = null;
      for (const t of tiles.values()) t.plane.remove();
      tiles.clear();
      side = null;
      ctx = null;
    },
  };
}

export const family: DrawingFamily = createJourney();
