/**
 * The station graphs (Sprint 16, 15, FR-1; REF-F34, E20): over the start of each section in the window (at most three), a
 * small network hangs above the sheet: a hub carrying the section's name and one dot for each distinct author who
 * posted in it (up to twelve), joined to the hub by hairlines, on a seeded packing that is the same on every visit. The
 * graph is a table of contents: a dot clicked takes the reader to that author's first post in the section; a dot dragged
 * is pulled, and let go springs back (stiffness 150, damping 8.5), and a hover kicks it. Four dots travel the hairlines
 * toward the hub on the ambient clock. The graph floats 0.08 of the viewport's height above the sheet, with its footprint
 * hatched on the sheet below (no shadow).
 *
 * What it says is the plane's `meta.label` (an author's display name, the same text the callouts show) and the band's
 * label, and nothing of a post's text. A name is member text and is drawn with the direction of its own first strong
 * character (the SVG counterpart of `dir="auto"` and `<bdi>`; V-14: proven in the product test, so this module is not
 * listed in `USER_TEXT_RENDERERS`). A graph's room is a margin slot (P-7): where `reserve` says no there is no graph
 * until the picture changes. It reads a row element only to know whether it is a person's post (an author slot exists),
 * never its text. It publishes its nodes' document positions with `ctx.share('nodes', …)` on every layout (22 eats them).
 */
import { WINDOW_ABOVE, WINDOW_BELOW } from '../constants';
import type {
  Band,
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  MarginRequest,
  MarginSlot,
  Plane,
} from '../types';
import {
  MAX_AUTHORS,
  authorOf,
  clampPull,
  distinctAuthors,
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
  packDots,
  publishNodes,
  pullRegion,
  r1,
  springRest,
  springSettled,
  springStep,
  stationsInWindow,
  svgEl,
  trailAt,
  trailPlan,
  type Author,
  type AuthorRow,
  type Pt,
  type SeatMemo,
  type SharedNode,
  type Spring,
} from './graph-math';
import { createGuard, type MarkGuard } from './mark-guard';
import { firstStrongDirection, fitText, textWidth } from './mark-text';

/** The room a graph asks for, px, and the least it can use. */
export const GRAPH_BOX = 150;
export const GRAPH_MIN_W = 100;
/** Margin priority: above the callouts (50), under the rulers that hug the strip (90). */
export const GRAPH_PRIORITY = 60;
/** The float above the sheet, as a share of the viewport's height (E20). */
export const GRAPH_FLOAT = 0.08;
/** The hub's side, the label's strip and the dots' radii, px. */
export const HUB = 8;
const LABEL_H = 22;
const DOT_R = 3;
const HOT_R = 4;
const TRAIL_R = 1.5;
const HIT_R = 9;
const HIT_R_COARSE = 14;
const LABEL_SIZE = 12;

interface DotRec {
  author: Author;
  home: Pt;
  spring: Spring;
  hot: boolean;
  dragging: boolean;
  line: SVGElement | null;
  dot: SVGElement | null;
  off: (() => void) | null;
}
interface TrailRec {
  node: number;
  phase: number;
  el: SVGElement | null;
}
interface Graph {
  key: string;
  band: Band;
  authors: Author[];
  signature: string;
  slot: MarginSlot | null;
  /** Where (scroll, chrome sample) the graph last looked for room. */
  memo: SeatMemo | null;
  /** The side of the graph's box in its room, px (the room is taller: it holds the rows the lift reaches up into). */
  size: number;
  plane: DrawingPlane | null;
  foot: DrawingPlane | null;
  box: DocRect;
  hub: Pt;
  radius: number;
  dots: DotRec[];
  trails: TrailRec[];
  tip: SVGElement | null;
  tipRect: SVGElement | null;
  tipText: SVGElement | null;
  hidden: boolean;
  lift: number;
  rise: number;
  placed: string;
  label: string;
}

let ctx: FamilyContext | null = null;
let lastF: FrameContext | null = null;
let guard: MarkGuard | null = null;
let offs: Array<() => void> = [];
const graphs = new Map<string, Graph>();
const authored = new WeakMap<object, string | null>();

/** A person's post's author name, read once per element (never a post's text); null for a card. */
function authorName(el: HTMLElement): string | null {
  let known = authored.get(el);
  if (known === undefined) {
    known = typeof el.querySelector === 'function' ? authorOf(el) : null;
    authored.set(el, known);
  }
  return known;
}

/** The unique key of a band: its id, and which of the same-named bands it is. */
function keyOf(bands: readonly Band[], i: number): string {
  const band = bands[i] as Band;
  let n = 0;
  for (let k = 0; k < i; k += 1) if ((bands[k] as Band).id === band.id) n += 1;
  return `${band.id}#${n}`;
}

/** The hub's label: the band's name, kept to the graph's width. */
export function hubLabel(label: string, width: number): string {
  return fitText(label.trim(), Math.max(20, width - 8), LABEL_SIZE, true);
}

/** Where the dots go: a seeded packing around the hub that leaves the hub and its label clear. */
export function dotHomes(count: number, key: string, radius: number, labelW: number): Pt[] {
  const halfW = labelW / 2 + 6;
  return packDots(count, hash32(key), Math.max(20, radius - DOT_R - 1), (p) => {
    if (Math.hypot(p.x, p.y) < HUB + 8) return true;
    return Math.abs(p.x) < halfW && p.y > 0 && p.y < LABEL_H + 6;
  });
}

function geometryOf(box: DocRect): { hub: Pt; radius: number } {
  const radius = Math.max(24, Math.min(box.w, box.h - LABEL_H) / 2 - 4);
  return { hub: { x: box.w / 2, y: (box.h - LABEL_H) / 2 + 2 }, radius };
}

function dropDots(g: Graph): void {
  for (const d of g.dots) d.off?.();
  g.dots = [];
  g.trails = [];
}

function dropPlanes(g: Graph): void {
  dropDots(g);
  g.plane?.remove();
  g.foot?.remove();
  g.plane = null;
  g.foot = null;
  g.tip = null;
  g.tipRect = null;
  g.tipText = null;
  g.placed = '';
}

function release(g: Graph): void {
  dropPlanes(g);
  g.slot?.release();
  g.slot = null;
}

function screenOf(g: Graph, d: DotRec, near?: Pt): Pt | null {
  const f = lastF;
  if (!f || g.hidden || !g.plane) return null;
  const p = f.geometry.project(
    g.box.x + g.hub.x + d.home.x + d.spring.x,
    g.box.y + g.hub.y + d.home.y + d.spring.y,
    g.lift,
    f.cam,
    f.vp,
  );
  return p.visible ? refine({ x: p.x, y: p.y }, near, d.dot) : null;
}

function scrollToRow(c: FamilyContext, rowId: number): void {
  const f = lastF;
  if (!f || typeof window === 'undefined') return;
  const plane: Plane | undefined = f.planes.find((p) => p.id === rowId);
  if (!plane) return;
  // The row's flat document box, not its posed element: `scrollIntoView` measures the transformed box, which the
  // ribbon has tilted. 19's glide (when it shares one) makes the move smooth, with its own curve; otherwise it is
  // instant, and nothing is focused: the reader is pointing, not tabbing.
  const glide = c.read<{ active?: () => boolean; to?: (y: number) => boolean }>('glide');
  const smooth = typeof glide?.active === 'function' && glide.active();
  const top = Math.max(0, plane.rect.y + plane.rect.h / 2 - f.vp.h / 2);
  if (smooth && glide?.to?.(top)) return;
  window.scrollTo({ top, behavior: smooth ? 'smooth' : 'auto' });
}

/**
 * The graph's box in its room: the room's lower `size` px. The rows above it are the ones the floating graph is seen
 * over once lifted, so another drawing's room never lies under it.
 */
function boxOf(g: Graph): DocRect | null {
  const rect = g.slot?.rect;
  if (!rect || rect.w < GRAPH_MIN_W) return null;
  const size = Math.max(g.size, GRAPH_MIN_W);
  return { x: rect.x, y: rect.y + Math.max(0, rect.h - size), w: rect.w, h: size };
}

function build(c: FamilyContext, g: Graph): void {
  const box = boxOf(g);
  if (!box) return;
  g.box = box;
  const { hub, radius } = geometryOf(g.box);
  g.hub = hub;
  g.radius = radius;
  g.label = hubLabel(g.band.label, g.box.w);
  const labelW = textWidth(g.label, LABEL_SIZE, true) + 8;
  const homes = dotHomes(g.authors.length, g.key, radius, labelW);
  g.plane = c.plane({ layer: 'margin', kind: 'svg', rect: g.box, billboard: true });
  g.foot = c.plane({ layer: 'under', kind: 'svg', rect: g.box });
  const svg = g.plane.el as unknown as SVGElement;
  svg.setAttribute('class', 'fly-plane fly-gr');
  const doc = svg.ownerDocument;
  // The footprint: a hatched disc on the sheet, the graph's shadow in lines (never a fill, never a blur).
  const foot = g.foot.el as unknown as SVGElement;
  foot.setAttribute('class', 'fly-plane fly-gf');
  const patternId = nextPatternId('fly-gh');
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
  foot.appendChild(defs);
  foot.appendChild(
    svgEl(doc, 'circle', {
      class: 'fly-gf-disc',
      cx: r1(hub.x),
      cy: r1(hub.y),
      r: r1(radius),
      fill: `url(#${patternId})`,
    }),
  );
  foot.appendChild(svgEl(doc, 'circle', { class: 'fly-gf-ring', cx: r1(hub.x), cy: r1(hub.y), r: r1(radius) }));
  // Lines first, so every dot and the hub sit over them.
  g.dots = g.authors.map((author, i) => ({
    author,
    home: homes[i] ?? { x: 0, y: 0 },
    spring: newSpring(),
    hot: false,
    dragging: false,
    line: null,
    dot: null,
    off: null,
  }));
  for (const d of g.dots) {
    d.line = svgEl(doc, 'line', { class: 'fly-gr-line' });
    svg.appendChild(d.line);
  }
  g.trails = trailPlan(g.dots.length, hash32(g.key)).map((t) => ({
    ...t,
    el: svgEl(doc, 'circle', { class: 'fly-gr-trail', r: TRAIL_R }),
  }));
  for (const t of g.trails) svg.appendChild(t.el as SVGElement);
  svg.appendChild(
    svgEl(doc, 'rect', {
      class: 'fly-gr-hub',
      x: r1(hub.x - HUB / 2),
      y: r1(hub.y - HUB / 2),
      width: HUB,
      height: HUB,
    }),
  );
  const dir = firstStrongDirection(g.label);
  const labelBoxW = Math.ceil(textWidth(g.label, LABEL_SIZE, true)) + 8;
  if (g.label !== '') {
    svg.appendChild(
      svgEl(doc, 'rect', {
        class: 'fly-gr-tag',
        x: r1(hub.x - labelBoxW / 2),
        y: r1(hub.y + HUB / 2 + 6),
        width: labelBoxW,
        height: 16,
      }),
    );
    const text = svgEl(doc, 'text', {
      class: 'fly-gr-name',
      x: r1(hub.x),
      y: r1(hub.y + HUB / 2 + 18),
      direction: dir,
      'text-anchor': 'middle',
    });
    text.textContent = g.label;
    svg.appendChild(text);
  }
  for (const d of g.dots) {
    d.dot = svgEl(doc, 'circle', { class: 'fly-gr-dot', r: DOT_R });
    svg.appendChild(d.dot);
  }
  g.tip = svgEl(doc, 'g', { class: 'fly-gr-tip', 'data-fly-gr-tip': '' });
  g.tipRect = svgEl(doc, 'rect', { class: 'fly-gr-tag', height: 16 });
  g.tipText = svgEl(doc, 'text', { class: 'fly-gr-name' });
  g.tip.appendChild(g.tipRect);
  g.tip.appendChild(g.tipText);
  (g.tip as unknown as HTMLElement).style.display = 'none';
  svg.appendChild(g.tip);
  for (const d of g.dots) {
    d.off = c.hit.add(
      pullRegion({
        id: `graphs:${g.key}:${d.author.rowId}`,
        spring: d.spring,
        screen: (near) => screenOf(g, d, near),
        radius: () => (lastF?.vp.coarse ? HIT_R_COARSE : HIT_R),
        reach: () => g.radius,
        jacobian: () => {
          const fr = lastF;
          if (!fr) return null;
          return localJacobian(
            (x, y, lift) => fr.geometry.project(x, y, lift, fr.cam, fr.vp),
            g.box.x + g.hub.x + d.home.x,
            g.box.y + g.hub.y + d.home.y,
            g.lift,
          );
        },
        onHover(inside) {
          d.hot = inside || d.dragging;
          if (inside && !d.dragging) kickSpring(d.spring, d.home.x, d.home.y);
          g.placed = '';
          c.request('physics');
        },
        onClick: () => scrollToRow(c, d.author.rowId),
        wake: () => {
          g.placed = '';
          c.request('physics');
        },
        setDragging(dragging) {
          d.dragging = dragging;
          d.hot = dragging || d.hot;
          g.placed = '';
        },
      }),
    );
  }
  g.placed = '';
  g.rise = -1;
  g.hidden = false;
}

function show(g: Graph, hidden: boolean): void {
  if (g.hidden === hidden) return;
  g.hidden = hidden;
  for (const p of [g.plane, g.foot]) if (p) (p.el as unknown as HTMLElement).style.display = hidden ? 'none' : '';
}

const dotPos = (g: Graph, d: DotRec): Pt => ({
  x: g.hub.x + d.home.x + d.spring.x,
  y: g.hub.y + d.home.y + d.spring.y,
});

/** The four trail dots, on the ambient clock: the only thing that moves while nobody touches the graph. */
function placeTrails(g: Graph, f: FrameContext): void {
  for (const t of g.trails) {
    const d = g.dots[t.node];
    if (!d || !t.el) continue;
    const p = trailAt(dotPos(g, d), g.hub, f.time, t.phase);
    t.el.setAttribute('cx', String(r1(p.x)));
    t.el.setAttribute('cy', String(r1(p.y)));
  }
}

/** Writes every moving part in plane px. */
function place(g: Graph, f: FrameContext): void {
  const hub = g.hub;
  let hotDot: DotRec | null = null;
  const pos: Pt[] = [];
  for (const d of g.dots) {
    const { x, y } = dotPos(g, d);
    pos.push({ x, y });
    d.line?.setAttribute('x1', String(r1(hub.x)));
    d.line?.setAttribute('y1', String(r1(hub.y)));
    d.line?.setAttribute('x2', String(r1(x)));
    d.line?.setAttribute('y2', String(r1(y)));
    d.dot?.setAttribute('cx', String(r1(x)));
    d.dot?.setAttribute('cy', String(r1(y)));
    d.dot?.setAttribute('r', String(d.hot ? HOT_R : DOT_R));
    d.dot?.setAttribute('class', d.hot ? 'fly-gr-dot fly-gr-hot' : 'fly-gr-dot');
    if (d.hot) hotDot = d;
  }
  placeTrails(g, f);
  const tip = g.tip as unknown as HTMLElement | null;
  if (!tip || !g.tipRect || !g.tipText) return;
  if (!hotDot) {
    tip.style.display = 'none';
    return;
  }
  const d = hotDot as DotRec;
  const dot = pos[g.dots.indexOf(d)] as Pt;
  const name = fitText(d.author.name, g.box.w - 12, LABEL_SIZE, true);
  const w = Math.ceil(textWidth(name, LABEL_SIZE, true)) + 8;
  const dir = firstStrongDirection(name);
  // Beside the dot, on the side with room, and kept inside the plane.
  const right = dot.x + 8 + w <= g.box.w - 2;
  const x0 = Math.min(Math.max(2, right ? dot.x + 8 : dot.x - 8 - w), Math.max(2, g.box.w - w - 2));
  const y0 = Math.min(Math.max(2, dot.y - 8), g.box.h - 18);
  tip.style.display = '';
  g.tipRect.setAttribute('x', String(r1(x0)));
  g.tipRect.setAttribute('y', String(r1(y0)));
  g.tipRect.setAttribute('width', String(w));
  g.tipText.setAttribute('x', String(r1(x0 + w / 2)));
  g.tipText.setAttribute('y', String(r1(y0 + 12)));
  g.tipText.setAttribute('direction', dir);
  g.tipText.setAttribute('text-anchor', 'middle');
  g.tipText.textContent = name;
}

/** Steps the graph's springs: true while any is moving or held. */
function step(g: Graph, dt: number): boolean {
  let moving = false;
  for (const d of g.dots) {
    if (d.dragging) {
      moving = true;
      continue;
    }
    if (springSettled(d.spring)) {
      if (d.spring.x !== 0 || d.spring.y !== 0 || d.spring.vx !== 0 || d.spring.vy !== 0) springRest(d.spring);
      continue;
    }
    springStep(d.spring, 0, 0, dt);
    const to = clampPull(d.spring.x, d.spring.y, g.radius);
    d.spring.x = to.x;
    d.spring.y = to.y;
    moving = true;
  }
  return moving;
}

function wanted(f: FrameContext): Array<{ key: string; band: Band; index: number }> {
  // A phone's lanes are its gutter: no room a graph of 100 px can use without covering the strip (as the map).
  if (f.vp.phone) return [];
  const lo = f.vp.scrollY - WINDOW_ABOVE * f.vp.h;
  const hi = f.vp.scrollY + WINDOW_BELOW * f.vp.h;
  const keyed = f.bands.map((band, index) => ({ key: keyOf(f.bands, index), band, index, start: band.start }));
  return stationsInWindow(keyed, lo, hi, f.vp.scrollY + f.vp.h / 2);
}

function nodesOf(): SharedNode[] {
  const out: SharedNode[] = [];
  for (const g of graphs.values()) {
    if (!g.plane || g.hidden) continue;
    out.push({ id: `graphs:${g.key}:hub`, x: g.box.x + g.hub.x, y: g.box.y + g.hub.y, r: HUB / 2, kind: 'hub' });
    for (const d of g.dots) {
      out.push({
        id: `graphs:${g.key}:${d.author.rowId}`,
        x: g.box.x + g.hub.x + d.home.x,
        y: g.box.y + g.hub.y + d.home.y,
        r: DOT_R,
        kind: 'author',
      });
    }
  }
  return out;
}

/**
 * What a graph asks the margins for, in turn: its box at the band start, then boxes further down the band (and one
 * above it), each full size and smaller, on the margin column's side first. At 1280 the sidebar is a column and the
 * margin column's lists sit at the top of the page, so the room a graph can be seen in is the margin column below its
 * lists and the far field beside the strip: the search finds the first ask there. Each room is taller than its box by
 * `reach(y, box)`, the rows the box's lift is seen over (the box is the room's lower part, `boxOf`).
 */
export function graphAsks(start: number, reach: (y: number, box: number) => number = () => 0): MarginRequest[] {
  const asks: MarginRequest[] = [];
  for (const dy of [0, GRAPH_BOX, -GRAPH_BOX, 2 * GRAPH_BOX]) {
    for (const box of [GRAPH_BOX, 120]) {
      const y = Math.round(start + dy);
      const up = Math.max(0, Math.round(reach(y, box)));
      asks.push({
        family: 'graphs',
        side: 'either',
        y: y - up,
        h: box + up,
        w: box,
        minW: GRAPH_MIN_W,
        priority: GRAPH_PRIORITY,
      });
    }
  }
  return onBothSides(asks);
}

/** The lift a graph floats at in this frame; `full`, once the camera has risen (a room is chosen for that). */
const liftOf = (f: FrameContext, full = false): number => GRAPH_FLOAT * f.vp.h * (full ? 1 : Math.max(0, f.cam.rise));

/**
 * True when a graph over `rect`, lifted as it is drawn, would reach under chrome on the screen (P-7); with `edges`, also
 * when it would be cut by the viewport's side (a new room is chosen whole on the screen; a drawn one is left to move
 * out of view as the page scrolls, as everything on the sheet does).
 */
function clashes(id: string, f: FrameContext, rect: DocRect, edges = false): boolean {
  if (!guard) return false;
  // A room being chosen (`edges`) is checked for the full lift; a drawn one for the lift it has now.
  const cover = liftedCover((x, y, lift) => f.geometry.project(x, y, lift, f.cam, f.vp), rect, liftOf(f, edges));
  return guard.blocked(id, f, { x: cover.x - 8, y: cover.y, w: cover.w + 16, h: cover.h }, edges);
}

/** Finds a graph room: the first ask the margins grant whose projection keeps clear of chrome; none, no graph. */
function seatGraph(c: FamilyContext, g: Graph, f: FrameContext): MarginSlot | null {
  g.memo = { scrollY: f.vp.scrollY, chrome: guard?.count() ?? 0 };
  const project = (x: number, y: number, lift: number): Pt => f.geometry.project(x, y, lift, f.cam, f.vp);
  const reach = (y: number, box: number): number =>
    y - liftedCover(project, { x: f.strip.right, y, w: box, h: box }, liftOf(f, true)).y;
  const got = seat(c, graphAsks(g.band.start, reach), (r, ask) => {
    if (r.w < GRAPH_MIN_W) return false;
    const size = Math.max(ask.w, GRAPH_MIN_W);
    const box = { x: r.x, y: r.y + Math.max(0, r.h - size), w: r.w, h: size };
    return !clashes(`graphs:${g.key}:try`, f, box, true);
  });
  g.slot = got?.slot ?? null;
  g.size = got ? got.ask.w : GRAPH_BOX;
  return g.slot;
}

/** The stations the window asked for when the graphs were last made: a frame that finds others makes them again. */
let seenStations = '';
const stationKeys = (f: FrameContext): string =>
  wanted(f)
    .map((w) => w.key)
    .join('|');

function sync(c: FamilyContext, f: FrameContext): void {
  seenStations = stationKeys(f);
  const rows: AuthorRow[] = f.planes
    .filter((p) => p.kind === 'row')
    .map((p) => {
      const name = authorName(p.el);
      return { id: p.id, band: p.band, label: name ?? p.meta.label, authored: name !== null, y: p.rect.y };
    });
  const want = wanted(f);
  const keep = new Set(want.map((w) => w.key));
  for (const [key, g] of graphs) {
    if (keep.has(key)) continue;
    release(g);
    graphs.delete(key);
  }
  for (const w of want) {
    const authors = distinctAuthors(rows, w.index, MAX_AUTHORS);
    const signature = `${w.band.label}|${authors.map((a) => `${a.rowId}:${a.name}`).join(',')}`;
    let g = graphs.get(w.key);
    if (g && g.signature !== signature) {
      dropPlanes(g);
      g.signature = signature;
    }
    if (!g) {
      g = {
        key: w.key,
        band: w.band,
        authors,
        signature,
        slot: null,
        memo: null,
        size: GRAPH_BOX,
        plane: null,
        foot: null,
        box: { x: 0, y: 0, w: 0, h: 0 },
        hub: { x: 0, y: 0 },
        radius: 0,
        dots: [],
        trails: [],
        tip: null,
        tipRect: null,
        tipText: null,
        hidden: false,
        lift: 0,
        rise: -1,
        placed: '',
        label: '',
      };
      graphs.set(w.key, g);
    }
    g.band = w.band;
    g.authors = authors;
    if (authors.length === 0) {
      // Nobody posted in this section: no graph (a hub alone says nothing).
      if (g.slot) release(g);
      continue;
    }
    if (!g.slot || g.slot.rect.w <= 0) {
      g.slot?.release();
      g.slot = null;
      seatGraph(c, g, f);
    }
    const box = boxOf(g);
    if (g.plane && box && (box.x !== g.box.x || box.y !== g.box.y || box.w !== g.box.w)) dropPlanes(g);
    if (!g.plane && box) build(c, g);
  }
  publishNodes(c, 'graphs', nodesOf());
}

export const family: DrawingFamily = {
  id: 'graphs',
  minTier: 2,
  // The ambient clock moves the trails, so it is wanted only while a graph is drawn: a page whose window holds no band
  // start leaves it to whoever else needs it, and with nobody nothing is pending at rest (R5). The engine re-reads this
  // after every frame. A frame never asks for the next one for the trails: the scheduler's ambient ticks bring them.
  get ambient(): boolean {
    for (const g of graphs.values()) if (g.plane && !g.hidden && g.trails.length > 0) return true;
    return false;
  },
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    offs = [
      c.on('theme', () => {
        for (const g of graphs.values()) g.placed = '';
      }),
    ];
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
    // Scrolling brings another band start into the window between two measures: the graphs follow the window.
    if (stationKeys(f) !== seenStations) sync(c, f);
    // A graph that was asked for before the first layout, or whose slot came back, is built here.
    let moving = false;
    let reseated = false;
    for (const g of graphs.values()) {
      // A graph without room looks again as the page scrolls (its rows come into view, the lists go out of it).
      // A room lost to a higher priority looks again at once; one never found, once per RESEAT_PX of scroll.
      const lostRoom = g.slot !== null && g.slot.rect.w < GRAPH_MIN_W;
      if (g.authors.length > 0 && (lostRoom || (!g.slot && mayReseat(g.memo, f.vp.scrollY, guard?.count() ?? 0)))) {
        g.slot?.release();
        g.slot = null;
        dropPlanes(g);
        if (seatGraph(c, g, f)) reseated = true;
      }
      if (!g.plane) {
        if (g.slot && g.slot.rect.w >= GRAPH_MIN_W && g.authors.length > 0) build(c, g);
        if (!g.plane) continue;
      }
      let slot = g.slot;
      // Chrome stays chrome as the eye sees it (P-7): a graph whose projection would reach under the sidebar or the margin
      // column's lists or dock looks for other room (at most once per RESEAT_PX of scroll), and is not shown while none.
      let clash = slot !== null && slot.rect.w >= GRAPH_MIN_W && clashes(g.key, f, g.box);
      if (clash && mayReseat(g.memo, f.vp.scrollY, guard?.count() ?? 0)) {
        const was = slot ? { ...slot.rect } : null;
        slot?.release();
        g.slot = null;
        slot = seatGraph(c, g, f);
        clash = false;
        reseated = true;
        if (!slot || !was || slot.rect.x !== was.x || slot.rect.y !== was.y || slot.rect.w !== was.w) {
          dropPlanes(g);
          if (slot && slot.rect.w >= GRAPH_MIN_W) build(c, g);
          if (!g.plane) continue;
        }
      }
      const lost = !slot || slot.rect.w < GRAPH_MIN_W || clash;
      show(g, lost || f.cam.rise <= 0);
      if (g.hidden) continue;
      const lift = GRAPH_FLOAT * f.vp.h * f.cam.rise;
      if (g.rise !== f.cam.rise || g.lift !== lift) {
        g.rise = f.cam.rise;
        g.lift = lift;
        g.plane.setPose({ lift });
        (g.plane.el as unknown as HTMLElement).style.opacity = String(Math.min(1, Math.max(0, f.cam.rise)));
        (g.foot?.el as unknown as HTMLElement | undefined)?.style.setProperty(
          'opacity',
          String(Math.min(1, Math.max(0, f.cam.rise))),
        );
      }
      const spring = step(g, f.dt);
      if (spring) moving = true;
      if (spring || g.placed === '') {
        place(g, f);
        g.placed = `${f.time}`;
      } else if (f.ambient && g.placed !== `${f.time}`) {
        placeTrails(g, f);
        g.placed = `${f.time}`;
      }
    }
    if (reseated) publishNodes(c, 'graphs', nodesOf());
    // Only the springs keep frames coming; the trails move on the ambient ticks alone.
    return moving;
  },
  unmount() {
    for (const o of offs) o();
    offs = [];
    for (const g of graphs.values()) release(g);
    graphs.clear();
    if (ctx) forgetNodes(ctx, 'graphs');
    ctx = null;
    lastF = null;
    seenStations = '';
    guard = null;
  },
};
