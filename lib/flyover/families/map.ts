/**
 * The map at the top and the exponential plot (Sprint 16, 15, FR-2; REF-F35, F27, E21, E13): two drawings in the lanes
 * beside the head of the page.
 *
 * The map lays out what the page holds in 3D: a hub for each kind of item loaded (posts, games, apps, articles,
 * studies), a 10 px square at the top of a 24 px stem over a ground ring whose radius grows with the count, and the
 * items as dots around their hub, a row that already shows a picture as a 20 × 14 px thumbnail card (the row's own image,
 * at the variant the row loaded: no new request; none under the browser's data saver). Hubs cluster around a centre with
 * a gentle spring drift on the ambient clock, and hubs and items are pulled and sprung back like the station graphs'.
 *
 * The plot lies on the sheet beside it: `y = eˣ` with `2ˣ` and `3ˣ` for comparison, and on `eˣ` the nodes 01–11, each
 * tied by a hairline to one of the page's first eleven rows in order. It names nothing the page does not already show;
 * nothing is fetched. A row's kind is the kicker the row itself prints (read once per element: never a post's text).
 * Room is a margin slot (P-7): where `reserve` says no there is no map, and on a phone, whose lanes are a gutter, there
 * is none. It publishes its hubs and items with `ctx.share('nodes', …)` on every layout.
 */
import type {
  DocRect,
  MarginRequest,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  MarginSlot,
  Plane,
} from '../types';
import {
  PLOT_BASES,
  authorOf,
  clampPull,
  forgetNodes,
  hash32,
  kickSpring,
  liftedCover,
  localJacobian,
  mayReseat,
  newSpring,
  onBothSides,
  refine,
  seat,
  nextPatternId,
  numeral,
  packDots,
  pathOf,
  plotCurve,
  plotNodes,
  publishNodes,
  pullRegion,
  r1,
  springRest,
  springSettled,
  springStep,
  stemOffset,
  svgEl,
  thumbnailsAllowed,
  tieRows,
  type Pt,
  type SeatMemo,
  type SharedNode,
  type Spring,
} from './graph-math';
import { createGuard, type MarkGuard } from './mark-guard';
import { firstStrongDirection, fitText } from './mark-text';

/** Margin priorities: the map above the plot, both over the callouts (50) and under the rulers that hug the strip (90). */
export const MAP_PRIORITY = 62;
export const PLOT_PRIORITY = 61;
/** The room each asks for, px, and the least it can use. */
export const MAP_W = 250;
export const MAP_H = 220;
export const MAP_MIN_W = 140;
export const PLOT_W = 220;
export const PLOT_H = 200;
export const PLOT_MIN_W = 150;
/**
 * The rows below the strip's top the head's drawings try, in turn. At 1280 the margin column's search and lists fill
 * its first 280 px and the sidebar is a column, so the map and the plot are seen in the margin column below the lists
 * (and the far field beside it): the search walks down the head until a room keeps clear of chrome.
 */
export const HEAD_STEPS: readonly number[] = [0, 80, 160, 240, 320, 400, 480];
/** The map's sizes, in turn: [w, h, least w]. */
export const MAP_SIZES: ReadonlyArray<readonly [number, number, number]> = [
  [MAP_W, MAP_H, 190],
  [200, 180, MAP_MIN_W],
  [170, 160, MAP_MIN_W],
  [150, 150, MAP_MIN_W],
];
/** The plot's sizes, in turn: [w, h, least w]. */
export const PLOT_SIZES: ReadonlyArray<readonly [number, number, number]> = [
  [PLOT_W, PLOT_H, PLOT_MIN_W],
  [180, 160, PLOT_MIN_W],
  [PLOT_MIN_W, PLOT_MIN_W, PLOT_MIN_W],
];
/** The hub's side, the stem's height, the thumbnail card and the ring's bounds, px. */
export const HUB_SIDE = 10;
export const STEM = 24;
export const THUMB_W = 20;
export const THUMB_H = 14;
export const RING_MIN = 14;
export const RING_MAX = 40;
/** Most hubs and items one map draws (the page's 60-node budget: 3 graphs of 13 and these 21). */
export const MAP_MAX_HUBS = 5;
export const MAP_MAX_ITEMS = 16;
const TITLE_H = 22;
const NAME_H = 16;
const NAME_SIZE = 12;
const ITEM_R = 2.5;
const HIT_HUB = 10;
const HIT_ITEM = 9;
const HIT_R_COARSE = 14;
/** The tie hairlines reach no further than this below the plot, px. */
const TIE_REACH = 8000;
const DRIFT_AMP = 3;

// ── What a row is ───────────────────────────────────────────────────────────────────────────────────────────────────

export interface RowFacts {
  id: number;
  y: number;
  x: number;
  w: number;
  h: number;
  /** The kind's own name as the row prints it, or the label for a person's post. */
  kind: string;
  /** The row's own picture, as the row loaded it, or null. */
  thumb: string | null;
}

/** What the probe reads of an element: structure and an image's address, never text but a kicker's. */
export interface ProbeEl {
  querySelector(selector: string): ProbeEl | null;
  querySelectorAll(selector: string): Iterable<ProbeEl>;
  closest?(selector: string): unknown;
  getAttribute(name: string): string | null;
  textContent: string | null;
  currentSrc?: string;
}

/**
 * The kind a row prints and the picture it shows. A person's post (an author-name slot) is `rmhark`; a card with a
 * heading and a kicker above it is whatever the kicker says (already translated by the row); anything else is not a
 * kind of item. The picture is the row's first image outside an avatar, by the address the row's own element loaded.
 */
export function probeRow(el: ProbeEl, rmhark: string): { kind: string; thumb: string | null } | null {
  let kind: string | null = null;
  if (authorOf(el) !== null) kind = rmhark;
  else if (el.querySelector('h3')) {
    const kicker = (el.querySelector('span.t-meta')?.textContent ?? '').trim().replace(/\s+/g, ' ');
    if (kicker !== '') kind = kicker.slice(0, 40);
  }
  if (kind === null) return null;
  let thumb: string | null = null;
  for (const img of el.querySelectorAll('img')) {
    if (img.closest?.("[data-slot='avatar']")) continue;
    const src = img.currentSrc || img.getAttribute('src') || '';
    if (src === '' || src.startsWith('data:')) continue;
    thumb = src;
    break;
  }
  return { kind, thumb };
}

// ── The map's layout ────────────────────────────────────────────────────────────────────────────────────────────────

export interface MapItem {
  id: number;
  thumb: string | null;
}
export interface MapHub {
  key: string;
  label: string;
  /** Every item of this kind the page holds, drawn or not. */
  count: number;
  items: MapItem[];
}

/** A ring's radius for a count: it grows with the square root, between its bounds. */
export function ringRadius(count: number): number {
  return Math.min(RING_MAX, RING_MIN + 5 * Math.sqrt(Math.max(0, count)));
}

/**
 * The kinds the rows make, most numerous first (the order of first appearance breaks ties), at most `maxHubs`; each keeps
 * its true count, and the items drawn are the first of each in page order, `maxItems` over all.
 */
export function groupKinds(rows: readonly RowFacts[], maxHubs = MAP_MAX_HUBS, maxItems = MAP_MAX_ITEMS): MapHub[] {
  const byKind = new Map<string, { first: number; rows: RowFacts[] }>();
  const sorted = [...rows].sort((a, b) => a.y - b.y);
  sorted.forEach((row, i) => {
    const rec = byKind.get(row.kind) ?? { first: i, rows: [] };
    rec.rows.push(row);
    byKind.set(row.kind, rec);
  });
  const hubs = [...byKind.entries()]
    .sort((a, b) => b[1].rows.length - a[1].rows.length || a[1].first - b[1].first)
    .slice(0, maxHubs);
  const each = Math.max(1, Math.floor(maxItems / Math.max(1, hubs.length)));
  return hubs.map(([label, rec]) => ({
    key: `kind:${label}`,
    label,
    count: rec.rows.length,
    items: rec.rows.slice(0, each).map((r) => ({ id: r.id, thumb: r.thumb })),
  }));
}

export interface MapLayout {
  /** Hubs and items in plane px (the lifted plane's own), with the ground ring's radius. */
  hubs: Array<{
    hub: MapHub;
    x: number;
    y: number;
    ring: number;
    items: Array<{ item: MapItem; dx: number; dy: number }>;
  }>;
  w: number;
  h: number;
}

/** Hubs on a circle around the centre of the box under its title (one alone in the middle), items packed in each ring. */
export function layoutMap(hubs: readonly MapHub[], w: number, h: number): MapLayout {
  const n = hubs.length;
  const cx = w / 2;
  const cy = TITLE_H + (h - TITLE_H - NAME_H) / 2;
  const half = Math.max(20, Math.min(w, h - TITLE_H - NAME_H) / 2);
  const around = n <= 1 ? 0 : half * 0.55;
  const room = n <= 1 ? half - 4 : Math.min(half - around - 4, around * Math.sin(Math.PI / n) * 0.95);
  const out: MapLayout['hubs'] = hubs.map((hub, i) => {
    const angle = -Math.PI / 2 + (i * Math.PI * 2) / Math.max(1, n);
    const ring = Math.max(HUB_SIDE + 4, Math.min(ringRadius(hub.count), room));
    const homes = packDots(hub.items.length, hash32(hub.key), ring - 4, (p) => Math.hypot(p.x, p.y) < HUB_SIDE + 3);
    return {
      hub,
      x: cx + Math.cos(angle) * around,
      y: cy + Math.sin(angle) * around,
      ring,
      items: hub.items.map((item, k) => ({ item, dx: (homes[k] as Pt).x, dy: (homes[k] as Pt).y })),
    };
  });
  return { hubs: out, w, h };
}

/** A hub's gentle drift on the ambient clock, px: its own phase, a few px. */
export function driftOf(index: number, time: number): Pt {
  return {
    x: Math.sin(time * 0.55 + index * 1.7) * DRIFT_AMP,
    y: Math.cos(time * 0.43 + index * 2.3) * DRIFT_AMP,
  };
}

/** The plot's tie lines: node index and the row's outer edge (the strip's near side), document px. */
export function tiePoints(
  rows: ReadonlyArray<{ y: number; x: number; w: number; h: number }>,
  side: 'left' | 'right',
): Array<{ node: number; x: number; y: number }> {
  return tieRows(rows).map(({ node, row }) => ({
    node,
    x: side === 'left' ? row.x - 2 : row.x + row.w + 2,
    y: row.y + Math.min(14, row.h / 2),
  }));
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface NodeRec {
  home: Pt;
  spring: Spring;
  hot: boolean;
  dragging: boolean;
  el: SVGElement | HTMLElement | null;
  off: (() => void) | null;
  rowId: number;
  hub: number;
  thumb: string | null;
}
interface HubRec extends NodeRec {
  ring: number;
  name: string;
  stem: SVGElement | null;
  items: NodeRec[];
}
interface MapRec {
  slot: MarginSlot | null;
  /** The height of the map's box (its room is taller by what the stems' lift reaches). */
  boxH: number;
  box: DocRect;
  hubs: HubRec[];
  lift: number;
  rise: number;
  ground: DrawingPlane | null;
  top: DrawingPlane | null;
  overlay: SVGElement | null;
  signature: string;
  hidden: boolean;
  seen: string;
}
interface PlotRec {
  slot: MarginSlot | null;
  box: DocRect;
  plane: DrawingPlane | null;
  ties: DrawingPlane | null;
  signature: string;
  hidden: boolean;
}

let ctx: FamilyContext | null = null;
let lastF: FrameContext | null = null;
let guard: MarkGuard | null = null;
let rmharkLabel = 'Rmhark';
let title = 'On this page';
let map: MapRec = fresh();
let plot: PlotRec = freshPlot();
let rows: RowFacts[] = [];
let hubsNow: MapHub[] = [];
/** Where (scroll, chrome sample) the head last looked for room. */
let memo: SeatMemo | null = null;
let tied: Plane[] = [];
const kindCache = new WeakMap<object, { kind: string; thumb: string | null } | null>();

function fresh(): MapRec {
  return {
    slot: null,
    boxH: MAP_H,
    box: { x: 0, y: 0, w: 0, h: 0 },
    hubs: [],
    lift: 0,
    rise: -1,
    ground: null,
    top: null,
    overlay: null,
    signature: '',
    hidden: false,
    seen: '',
  };
}
function freshPlot(): PlotRec {
  return {
    slot: null,
    box: { x: 0, y: 0, w: 0, h: 0 },
    plane: null,
    ties: null,
    signature: '',
    hidden: false,
  };
}

function dropMap(): void {
  for (const h of map.hubs) {
    h.off?.();
    for (const it of h.items) it.off?.();
  }
  map.hubs = [];
  map.ground?.remove();
  map.top?.remove();
  map.ground = null;
  map.top = null;
  map.overlay = null;
  map.seen = '';
}
function dropPlot(): void {
  plot.plane?.remove();
  plot.ties?.remove();
  plot.plane = null;
  plot.ties = null;
}

const physical = (f: FrameContext, box: DocRect): 'left' | 'right' =>
  box.x + box.w / 2 < (f.strip.left + f.strip.right) / 2 ? 'left' : 'right';

function screenOf(node: NodeRec, near?: Pt): Pt | null {
  const f = lastF;
  if (!f || map.hidden || !map.top) return null;
  const drift = driftOf(node.hub, f.time);
  const p = f.geometry.project(
    map.box.x + node.home.x + node.spring.x + drift.x,
    map.box.y + node.home.y + node.spring.y + drift.y,
    map.lift,
    f.cam,
    f.vp,
  );
  return p.visible
    ? refine({ x: p.x, y: p.y }, near, node.el as unknown as { getBoundingClientRect?(): DOMRect } | null)
    : null;
}

function scrollToRow(rowId: number): void {
  const f = lastF;
  if (!f || typeof window === 'undefined') return;
  const plane = f.planes.find((p) => p.id === rowId);
  if (!plane) return;
  const glide = ctx?.read<{ active?: () => boolean; to?: (y: number) => boolean }>('glide');
  const smooth = typeof glide?.active === 'function' && glide.active();
  const top = Math.max(0, plane.rect.y + plane.rect.h / 2 - f.vp.h / 2);
  // 19's glide moves it with its own curve when it may run; otherwise it is instant.
  if (smooth && glide?.to?.(top)) return;
  window.scrollTo({ top, behavior: smooth ? 'smooth' : 'auto' });
}

function region(c: FamilyContext, id: string, node: NodeRec, item: boolean, reach: () => number, target: () => number) {
  return pullRegion({
    id,
    spring: node.spring,
    screen: (near) => screenOf(node, near),
    radius: () => (lastF?.vp.coarse ? HIT_R_COARSE : item ? HIT_ITEM : HIT_HUB),
    reach,
    jacobian: () => {
      const fr = lastF;
      if (!fr) return null;
      return localJacobian(
        (x, y, lift) => fr.geometry.project(x, y, lift, fr.cam, fr.vp),
        map.box.x + node.home.x,
        map.box.y + node.home.y,
        map.lift,
      );
    },
    onHover(inside) {
      node.hot = inside || node.dragging;
      if (inside && !node.dragging) kickSpring(node.spring, node.home.x || 1, node.home.y || 1);
      map.seen = '';
      c.request('physics');
    },
    onClick: () => scrollToRow(target()),
    wake: () => {
      map.seen = '';
      c.request('physics');
    },
    setDragging(dragging) {
      node.dragging = dragging;
      node.hot = dragging || node.hot;
      map.seen = '';
    },
  });
}

function buildMap(c: FamilyContext, f: FrameContext, layout: MapLayout): void {
  const box = map.box;
  map.ground = c.plane({ layer: 'under', kind: 'svg', rect: box });
  map.top = c.plane({ layer: 'margin', kind: 'div', rect: box, billboard: true });
  const ground = map.ground.el as unknown as SVGElement;
  ground.setAttribute('class', 'fly-plane fly-mg');
  const top = map.top.el as unknown as HTMLElement;
  top.setAttribute('class', 'fly-plane fly-mp');
  const doc = top.ownerDocument;
  const svg = svgEl(doc, 'svg', { class: 'fly-mp-svg', width: box.w, height: box.h, 'aria-hidden': 'true' });
  map.overlay = svg;
  top.appendChild(svg);
  // The title stands at the page's start side, in its own direction (a label may be in the other script).
  const titleDir = firstStrongDirection(title);
  const heading = svgEl(doc, 'text', {
    class: 'fly-mp-title',
    x: f.vp.rtl ? r1(box.w - 4) : 4,
    y: 14,
    direction: titleDir,
    'text-anchor': (titleDir === 'rtl') === f.vp.rtl ? 'start' : 'end',
  });
  heading.textContent = title;
  svg.appendChild(heading);
  const allowThumbs = thumbnailsAllowed(typeof navigator === 'undefined' ? undefined : (navigator as never));
  map.hubs = layout.hubs.map((lh, hi) => {
    const hubRec: HubRec = {
      home: { x: lh.x, y: lh.y },
      spring: newSpring(),
      hot: false,
      dragging: false,
      el: null,
      off: null,
      rowId: lh.hub.items[0]?.id ?? -1,
      hub: hi,
      thumb: null,
      ring: lh.ring,
      name: fitText(
        `${lh.hub.label} ${c.format.number(lh.hub.count)}`,
        Math.max(40, lh.ring * 2 + 40),
        NAME_SIZE,
        true,
      ),
      stem: null,
      items: [],
    };
    // Ground: the ring, hatched, and the kind's name under it, flat on the sheet.
    const patternId = nextPatternId('fly-mh');
    const defs = svgEl(doc, 'defs');
    const pattern = svgEl(doc, 'pattern', {
      id: patternId,
      width: 6,
      height: 6,
      patternUnits: 'userSpaceOnUse',
      patternTransform: 'rotate(45)',
    });
    pattern.appendChild(svgEl(doc, 'line', { class: 'fly-gf-hatch', x1: 0, y1: 0, x2: 0, y2: 6 }));
    defs.appendChild(pattern);
    ground.appendChild(defs);
    ground.appendChild(
      svgEl(doc, 'circle', {
        class: 'fly-gf-disc',
        cx: r1(lh.x),
        cy: r1(lh.y),
        r: r1(lh.ring),
        fill: `url(#${patternId})`,
      }),
    );
    ground.appendChild(svgEl(doc, 'circle', { class: 'fly-gf-ring', cx: r1(lh.x), cy: r1(lh.y), r: r1(lh.ring) }));
    const name = svgEl(doc, 'text', {
      class: 'fly-mp-name',
      x: r1(lh.x),
      y: r1(lh.y + lh.ring + 13),
      direction: firstStrongDirection(hubRec.name),
      'text-anchor': 'middle',
    });
    name.textContent = hubRec.name;
    ground.appendChild(name);
    hubRec.stem = svgEl(doc, 'line', { class: 'fly-mp-stem' });
    svg.appendChild(hubRec.stem);
    hubRec.items = lh.items.map(({ item, dx, dy }) => ({
      home: { x: lh.x + dx, y: lh.y + dy },
      spring: newSpring(),
      hot: false,
      dragging: false,
      el: null,
      off: null,
      rowId: item.id,
      hub: hi,
      thumb: allowThumbs ? item.thumb : null,
    }));
    return hubRec;
  });
  // Items over the stems, hubs over both.
  for (const h of map.hubs) {
    for (const it of h.items) {
      if (it.thumb) {
        const img = doc.createElement('img');
        img.className = 'fly-mp-thumb';
        img.setAttribute('alt', '');
        img.setAttribute('loading', 'lazy');
        img.setAttribute('decoding', 'async');
        img.setAttribute('src', it.thumb);
        img.setAttribute('width', String(THUMB_W));
        img.setAttribute('height', String(THUMB_H));
        img.addEventListener('error', () => {
          img.style.display = 'none';
        });
        top.appendChild(img);
        it.el = img;
      } else {
        it.el = svgEl(doc, 'circle', { class: 'fly-mp-item', r: ITEM_R });
        svg.appendChild(it.el as SVGElement);
      }
    }
  }
  for (const h of map.hubs) {
    h.el = svgEl(doc, 'rect', { class: 'fly-mp-hub', width: HUB_SIDE, height: HUB_SIDE });
    svg.appendChild(h.el as SVGElement);
  }
  map.hubs.forEach((h, hi) => {
    h.off = c.hit.add(
      region(
        c,
        `map:hub:${hi}`,
        h,
        false,
        () => Math.max(40, h.ring),
        () => h.rowId,
      ),
    );
    h.items.forEach((it, k) => {
      it.off = c.hit.add(
        region(
          c,
          `map:item:${hi}:${k}`,
          it,
          true,
          () => Math.max(40, h.ring),
          () => it.rowId,
        ),
      );
    });
  });
  map.rise = -1;
  map.seen = '';
  map.hidden = false;
}

function placeMap(f: FrameContext): void {
  for (let i = 0; i < map.hubs.length; i += 1) {
    const h = map.hubs[i] as HubRec;
    // The drift is a function of the ambient clock added on top of the springs: it costs no physics frame.
    const drift = driftOf(i, f.time);
    const hx = h.home.x + h.spring.x + drift.x;
    const hy = h.home.y + h.spring.y + drift.y;
    const hubEl = h.el as SVGElement;
    hubEl.setAttribute('x', String(r1(hx - HUB_SIDE / 2)));
    hubEl.setAttribute('y', String(r1(hy - HUB_SIDE / 2)));
    hubEl.setAttribute('class', h.hot ? 'fly-mp-hub fly-mp-hot' : 'fly-mp-hub');
    // The stem: from the hub down to the ground ring's centre, seen from here (the foot is the ring's, not the hub's).
    const foot = stemFoot(h, f);
    h.stem?.setAttribute('x1', String(r1(hx)));
    h.stem?.setAttribute('y1', String(r1(hy + HUB_SIDE / 2)));
    h.stem?.setAttribute('x2', String(r1(foot.x)));
    h.stem?.setAttribute('y2', String(r1(foot.y)));
    for (const it of h.items) {
      const x = it.home.x + it.spring.x + drift.x;
      const y = it.home.y + it.spring.y + drift.y;
      const el = it.el;
      if (!el) continue;
      if (it.thumb) {
        (el as HTMLElement).style.transform = `translate(${r1(x - THUMB_W / 2)}px, ${r1(y - THUMB_H / 2)}px)`;
        (el as HTMLElement).className = it.hot ? 'fly-mp-thumb fly-mp-hot' : 'fly-mp-thumb';
      } else {
        el.setAttribute('cx', String(r1(x)));
        el.setAttribute('cy', String(r1(y)));
        el.setAttribute('class', it.hot ? 'fly-mp-item fly-mp-hot' : 'fly-mp-item');
      }
    }
  }
}

const feet = new WeakMap<HubRec, { key: string; foot: Pt }>();
function stemFoot(h: HubRec, f: FrameContext): Pt {
  const key = `${f.vp.scrollY}|${f.vp.w}|${f.vp.h}|${map.lift}|${f.cam.progress}`;
  const cached = feet.get(h);
  if (cached && cached.key === key) return cached.foot;
  const off = stemOffset(
    (x, y, lift) => f.geometry.project(x, y, lift, f.cam, f.vp),
    map.box.x + h.home.x,
    map.box.y + h.home.y,
    map.lift,
  );
  // At rest the stem ends under the hub's home; its foot is where the ring's centre is seen from the lifted plane.
  const foot = { x: h.home.x + off.x, y: h.home.y + off.y };
  feet.set(h, { key, foot });
  return foot;
}

/** Steps the hubs' and items' springs (an item follows its hub's pull): true while any is moving or held. */
function stepMap(dt: number): boolean {
  let moving = false;
  for (const h of map.hubs) {
    if (h.dragging) moving = true;
    else if (springSettled(h.spring)) {
      if (h.spring.x !== 0 || h.spring.y !== 0 || h.spring.vx !== 0 || h.spring.vy !== 0) springRest(h.spring);
    } else {
      springStep(h.spring, 0, 0, dt);
      const to = clampPull(h.spring.x, h.spring.y, RING_MAX * 1.5);
      h.spring.x = to.x;
      h.spring.y = to.y;
      moving = true;
    }
    for (const it of h.items) {
      if (it.dragging) {
        moving = true;
        continue;
      }
      const tx = h.spring.x;
      const ty = h.spring.y;
      if (springSettled(it.spring, tx, ty)) {
        if (it.spring.x !== tx || it.spring.y !== ty || it.spring.vx !== 0 || it.spring.vy !== 0) {
          springRest(it.spring, tx, ty);
        }
        continue;
      }
      springStep(it.spring, tx, ty, dt);
      moving = true;
    }
  }
  return moving;
}

function nodesOf(): SharedNode[] {
  const out: SharedNode[] = [];
  if (!map.top || map.hidden) return out;
  map.hubs.forEach((h, i) => {
    out.push({ id: `map:hub:${i}`, x: map.box.x + h.home.x, y: map.box.y + h.home.y, r: HUB_SIDE / 2, kind: 'hub' });
    h.items.forEach((it, k) =>
      out.push({
        id: `map:item:${i}:${k}`,
        x: map.box.x + it.home.x,
        y: map.box.y + it.home.y,
        r: ITEM_R,
        kind: 'item',
      }),
    );
  });
  return out;
}

function buildPlot(c: FamilyContext): void {
  const rect = plot.slot?.rect;
  if (!rect || rect.w < PLOT_MIN_W) return;
  plot.box = { x: rect.x, y: rect.y, w: rect.w, h: Math.max(rect.h, 120) };
  const box = plot.box;
  plot.plane = c.plane({ layer: 'margin', kind: 'svg', rect: box });
  const svg = plot.plane.el as unknown as SVGElement;
  svg.setAttribute('class', 'fly-plane fly-pl');
  const doc = svg.ownerDocument;
  const pad = 8;
  const w = box.w - 2 * pad;
  const h = box.h - 2 * pad - 6;
  const at = (p: Pt): Pt => ({ x: pad + p.x, y: pad + p.y });
  svg.appendChild(
    svgEl(doc, 'path', { class: 'fly-pl-axis', d: `M${pad} ${pad + h}H${pad + w}M${pad} ${pad}V${pad + h}` }),
  );
  for (const { id, base } of PLOT_BASES) {
    const pts = plotCurve(base, w, h).map(at);
    svg.appendChild(
      svgEl(doc, 'path', { class: id === 'e' ? 'fly-pl-curve fly-pl-main' : 'fly-pl-curve', d: pathOf(pts) }),
    );
    const end = pts[pts.length - 1] as Pt;
    const name = svgEl(doc, 'text', {
      class: 'fly-pl-name',
      x: r1(end.x - 4),
      y: r1(end.y + 14),
      direction: 'ltr',
      'text-anchor': 'end',
    });
    // Symbols, not words: not translated.
    name.textContent = id === 'e' ? 'eˣ' : `${id}ˣ`;
    svg.appendChild(name);
  }
  const nodes = plotNodes(w, h).map(at);
  nodes.forEach((p, i) => {
    svg.appendChild(
      svgEl(doc, 'rect', { class: 'fly-pl-node', x: r1(p.x - 1.5), y: r1(p.y - 1.5), width: 3, height: 3 }),
    );
    const num = svgEl(doc, 'text', {
      class: 'fly-pl-num',
      x: r1(p.x),
      y: r1(p.y - 6),
      direction: 'ltr',
      'text-anchor': 'middle',
    });
    num.textContent = numeral(i + 1, (n) => c.format.number(n));
    svg.appendChild(num);
  });
}

function buildTies(c: FamilyContext, f: FrameContext): void {
  plot.ties?.remove();
  plot.ties = null;
  if (!plot.plane || tied.length === 0) return;
  const side = physical(f, plot.box);
  const pad = 8;
  const w = plot.box.w - 2 * pad;
  const h = plot.box.h - 2 * pad - 6;
  const nodes = plotNodes(w, h).map((p) => ({ x: plot.box.x + pad + p.x, y: plot.box.y + pad + p.y }));
  const ends = tiePoints(
    tied.map((p) => p.rect),
    side,
  );
  if (ends.length === 0) return;
  const xs = [...nodes.map((n) => n.x), ...ends.map((e) => e.x)];
  const ys = [...nodes.map((n) => n.y), ...ends.map((e) => e.y)];
  const x0 = Math.floor(Math.min(...xs)) - 2;
  const y0 = Math.floor(Math.min(...ys)) - 2;
  const rect = {
    x: x0,
    y: y0,
    w: Math.ceil(Math.max(...xs)) - x0 + 2,
    h: Math.min(TIE_REACH, Math.ceil(Math.max(...ys)) - y0 + 2),
  };
  plot.ties = c.plane({ layer: 'under', kind: 'svg', rect });
  const svg = plot.ties.el as unknown as SVGElement;
  svg.setAttribute('class', 'fly-plane fly-pt');
  const doc = svg.ownerDocument;
  const d = ends
    .map((e) => {
      const n = nodes[e.node];
      return n ? `M${r1(n.x - rect.x)} ${r1(n.y - rect.y)}L${r1(e.x - rect.x)} ${r1(e.y - rect.y)}` : '';
    })
    .join('');
  svg.appendChild(svgEl(doc, 'path', { class: 'fly-pt-line', d }));
}

function readRows(f: FrameContext): RowFacts[] {
  const out: RowFacts[] = [];
  for (const p of f.planes) {
    if (p.kind !== 'row' || p.rect.h <= 0) continue;
    // Kinds do not change with a row; its picture may arrive late, so a miss is asked again.
    let facts = kindCache.get(p.el);
    if (facts === undefined || (facts !== null && facts.thumb === null)) {
      facts = probeRow(p.el as unknown as ProbeEl, rmharkLabel);
      kindCache.set(p.el, facts);
    }
    if (!facts) continue;
    out.push({ id: p.id, y: p.rect.y, x: p.rect.x, w: p.rect.w, h: p.rect.h, kind: facts.kind, thumb: facts.thumb });
  }
  return out;
}

/** One head ask: `dy` below the strip's top, of one size, on one side. */
function headAsk(
  f: FrameContext,
  dy: number,
  [w, h, minW]: readonly [number, number, number],
  side: 'start' | 'end',
  priority: number,
  lift = 0,
): MarginRequest {
  const y = Math.round(f.strip.top + dy);
  // A lifted drawing's room is taller than its box by the rows its lift is seen over (the box is the room's lower
  // part, `mapBox`), so no other drawing's room lies under it.
  const project = (x: number, yy: number, l: number): Pt => f.geometry.project(x, yy, l, f.cam, f.vp);
  const up = lift > 0 ? Math.max(0, Math.round(y - liftedCover(project, { x: f.strip.right, y, w, h }, lift).y)) : 0;
  return { family: 'map', side, y: y - up, h: h + up, w, minW, priority };
}

/** The height of the map size whose width is `w`. */
const sizeH = (w: number): number => MAP_SIZES.find((sz) => sz[0] === w)?.[1] ?? MAP_H;

/** The map's box in its room: the room's lower `mapH` px (the rows above are what the stems' lift reaches into). */
function mapBox(rect: DocRect): DocRect {
  const h = Math.max(Math.min(rect.h, map.boxH), 140);
  return { x: rect.x, y: rect.y + Math.max(0, rect.h - h), w: rect.w, h };
}

/**
 * The head's rooms, the map and the plot together: down the head (`HEAD_STEPS`), on the margin column's side first, the
 * first map room (largest size first) for which a plot room is granted beside it or further down, both clear of chrome
 * and whole on the screen; where none holds both, the map alone, then the plot alone wherever it fits. Every slot
 * tried and refused is given back (`seat`).
 */
function seatHead(c: FamilyContext, f: FrameContext): void {
  map.slot?.release();
  plot.slot?.release();
  map.slot = null;
  plot.slot = null;
  memo = { scrollY: f.vp.scrollY, chrome: guard?.count() ?? 0 };
  // Seated for the full lift, whatever the camera's rise now (a room found during the lift holds once it is up).
  const liftNow = STEM;
  const mapClear = (r: DocRect, ask: MarginRequest): boolean => {
    if (r.w < MAP_MIN_W) return false;
    const h = sizeH(ask.w);
    return !clash('map:try', f, { x: r.x, y: r.y + Math.max(0, r.h - h), w: r.w, h }, STEM, true, true);
  };
  const plotClear = (r: DocRect): boolean => r.w >= PLOT_MIN_W && !clash('plot:try', f, r, 0, true);
  for (const side of ['end', 'start'] as const) {
    for (const size of MAP_SIZES) {
      for (const dy of HEAD_STEPS) {
        const m = seat(c, [headAsk(f, dy, size, side, MAP_PRIORITY, liftNow)], mapClear);
        if (!m) continue;
        const below = HEAD_STEPS.filter((d) => d >= dy);
        const p = seat(
          c,
          below.flatMap((d) => PLOT_SIZES.map((ps) => headAsk(f, d, ps, side, PLOT_PRIORITY))),
          plotClear,
        );
        if (p) {
          map.slot = m.slot;
          map.boxH = size[1];
          plot.slot = p.slot;
          return;
        }
        m.slot.release();
      }
    }
  }
  const asks = (sizes: typeof MAP_SIZES, priority: number, lift: number): MarginRequest[] =>
    onBothSides(HEAD_STEPS.flatMap((dy) => sizes.map((size) => headAsk(f, dy, size, 'end', priority, lift))));
  const m = seat(c, asks(MAP_SIZES, MAP_PRIORITY, liftNow), mapClear);
  map.slot = m?.slot ?? null;
  if (m) map.boxH = sizeH(m.ask.w);
  plot.slot = seat(c, asks(PLOT_SIZES, PLOT_PRIORITY, 0), plotClear)?.slot ?? null;
}

function sync(c: FamilyContext, f: FrameContext): void {
  if (f.vp.phone) {
    dropMap();
    dropPlot();
    map.slot?.release();
    plot.slot?.release();
    map = fresh();
    plot = freshPlot();
    forgetNodes(c, 'map');
    return;
  }
  rows = readRows(f);
  hubsNow = rows.length === 0 ? [] : groupKinds(rows);
  const hubs = hubsNow;
  const first = [...rows].sort((a, b) => a.y - b.y).slice(0, 11);
  tied = first.map((r) => f.planes.find((p) => p.id === r.id)).filter((p): p is Plane => p !== undefined);
  if (hubs.length > 0) {
    if (!map.slot || map.slot.rect.w <= 0 || !plot.slot || plot.slot.rect.w <= 0) seatHead(c, f);
  } else {
    map.slot?.release();
    plot.slot?.release();
    map.slot = null;
    plot.slot = null;
  }
  realize(c, f);
}

/** Builds (or rebuilds, when its room moved or what it shows changed) the map and the plot in their rooms. */
function realize(c: FamilyContext, f: FrameContext): void {
  const hubs = hubsNow;
  const mrect = map.slot?.rect;
  const mbox = mrect && mrect.w >= MAP_MIN_W ? mapBox(mrect) : null;
  const signature = `${hubs.map((h) => `${h.key}:${h.count}:${h.items.map((i) => `${i.id}${i.thumb ?? ''}`).join(',')}`).join('|')}`;
  if (
    map.top &&
    (!mbox || mbox.x !== map.box.x || mbox.y !== map.box.y || mbox.w !== map.box.w || signature !== map.signature)
  ) {
    dropMap();
  }
  if (!map.top && mbox && hubs.length > 0) {
    map.box = mbox;
    map.signature = signature;
    buildMap(c, f, layoutMap(hubs, map.box.w, map.box.h));
  }
  const prect = plot.slot?.rect;
  const tieSig = `${tied.map((p) => `${p.id}@${Math.round(p.rect.y)}x${Math.round(p.rect.x)}`).join(',')}|${prect?.x}|${prect?.y}|${prect?.w}`;
  if (plot.plane && (!prect || prect.x !== plot.box.x || prect.y !== plot.box.y || prect.w !== plot.box.w)) dropPlot();
  if (!plot.plane && prect && prect.w >= PLOT_MIN_W && hubs.length > 0) {
    buildPlot(c);
    plot.signature = '';
  }
  if (plot.plane && plot.signature !== tieSig) {
    plot.signature = tieSig;
    buildTies(c, f);
  }
  publishNodes(c, 'map', nodesOf());
}

/**
 * True when the drawing's projection, lifted by `lift` as it is drawn, would reach under chrome (P-7); with `edges`,
 * also when the viewport's side would cut it (a new room is chosen whole on the screen).
 */
function clash(id: string, f: FrameContext, box: DocRect, lift: number, edges = false, full = false): boolean {
  if (!guard) return false;
  const l = full ? lift : lift * Math.max(0, f.cam.rise);
  const cover = liftedCover((x, y, ll) => f.geometry.project(x, y, ll, f.cam, f.vp), box, l);
  return guard.blocked(id, f, { x: cover.x - 8, y: cover.y, w: cover.w + 16, h: cover.h }, edges);
}

function hide(planes: Array<DrawingPlane | null>, hidden: boolean): void {
  for (const p of planes) if (p) (p.el as unknown as HTMLElement).style.display = hidden ? 'none' : '';
}

export const family: DrawingFamily = {
  id: 'map',
  minTier: 2,
  // The ambient clock drifts the hubs, so it is wanted only while the map is drawn and seen: elsewhere on the page (and
  // on a phone, which has no map) nothing of it is pending at rest (R5). The engine re-reads this after every frame.
  get ambient(): boolean {
    return map.top !== null && !map.hidden;
  },
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    rmharkLabel = c.labels['graphs-kind-rmhark'] ?? 'Rmhark';
    title = c.labels['graphs-map-title'] ?? 'On this page';
    map = fresh();
    plot = freshPlot();
    memo = null;
  },
  layout(f) {
    const c = ctx;
    if (!c) return;
    lastF = f;
    guard?.sample(f.vp.h);
    sync(c, f);
  },
  frame(f) {
    const c = ctx;
    if (!c) return false;
    lastF = f;
    let moving = false;
    const risen = f.cam.rise > 0;
    const scrollY = f.vp.scrollY;
    const chrome = guard?.count() ?? 0;
    let moved = false;
    // Chrome stays chrome as the eye sees it (P-7): a drawing that would reach under the margin column's lists or dock
    // (or that found no room) looks for other room, at most once per RESEAT_PX of scroll; none, it is not shown.
    if (hubsNow.length > 0 && !f.vp.phone) {
      const mapClash = map.slot !== null && map.top !== null && clash('map', f, map.box, STEM);
      const plotClash = plot.slot !== null && plot.plane !== null && clash('plot', f, plot.box, 0);
      // A room lost to a higher priority looks again at once; a clash or a room never found, once per RESEAT_PX.
      const lost =
        (map.slot !== null && map.slot.rect.w < MAP_MIN_W) || (plot.slot !== null && plot.slot.rect.w < PLOT_MIN_W);
      const roomless = !map.slot || !plot.slot;
      if (lost || ((mapClash || plotClash || roomless) && mayReseat(memo, scrollY, chrome))) {
        seatHead(c, f);
        moved = true;
      }
      if (moved) realize(c, f);
    }
    if (map.top) {
      const gone = !map.slot || map.slot.rect.w < MAP_MIN_W || !risen || clash('map', f, map.box, STEM);
      if (gone !== map.hidden) {
        map.hidden = gone;
        hide([map.ground, map.top], gone);
      }
      if (!gone) {
        const lift = STEM * f.cam.rise;
        if (map.rise !== f.cam.rise) {
          map.rise = f.cam.rise;
          map.lift = lift;
          map.top.setPose({ lift });
          const o = String(Math.min(1, Math.max(0, f.cam.rise)));
          (map.top.el as unknown as HTMLElement).style.opacity = o;
          (map.ground?.el as unknown as HTMLElement | undefined)?.style.setProperty('opacity', o);
          map.seen = '';
        }
        const spring = stepMap(f.dt);
        if (spring) moving = true;
        const key = `${f.time}|${f.vp.scrollY}|${f.vp.w}|${f.vp.h}|${map.rise}`;
        if (spring || map.seen !== key) {
          placeMap(f);
          map.seen = key;
        }
      }
    }
    if (plot.plane) {
      const gone = !plot.slot || plot.slot.rect.w < PLOT_MIN_W || !risen || clash('plot', f, plot.box, 0);
      if (gone !== plot.hidden) {
        plot.hidden = gone;
        hide([plot.plane, plot.ties], gone);
      }
      const o = String(Math.min(1, Math.max(0, f.cam.rise)));
      (plot.plane.el as unknown as HTMLElement).style.opacity = o;
      (plot.ties?.el as unknown as HTMLElement | undefined)?.style.setProperty('opacity', o);
    }
    // Only the springs keep frames coming; the drift moves on the scheduler's ambient ticks alone.
    return moving;
  },
  unmount() {
    dropMap();
    dropPlot();
    map.slot?.release();
    plot.slot?.release();
    if (ctx) forgetNodes(ctx, 'map');
    map = fresh();
    plot = freshPlot();
    rows = [];
    hubsNow = [];
    memo = null;
    tied = [];
    ctx = null;
    lastF = null;
    guard = null;
  },
};
