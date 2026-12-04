/**
 * Spine Run's world on the page (Sprint 16, feature 22, FR-2, FR-7): the bead, the words it eats, 15's nodes and 05's
 * holes, joined to the engine. The physics (`physics.ts`), the world's bookkeeping (`world.ts`) and the score are pure;
 * this is the part that reads the page and draws.
 *
 *  - Reading is flat. Word boxes are measured inside `ctx.measure` (V-5), in batches and never more than once in 300 ms
 *    (each call clears every posed plane's transform for a frame), only for the planes the bead is about to meet.
 *  - Drawing is planes (P-5). The bead is an SVG plane in `over`, posed at its height above the sheet; every row the bead
 *    is near gets one canvas plane in `over` that copies the row's rect and pose (so it bends with the sheet exactly as the
 *    row does) and draws on it: a 1px ink box round each word still to come (a target), a hatch over each eaten one. The
 *    page's text is never touched. At tier 1 the targets reach 1.5 H ahead of the bead, from tier 2 up 3 H.
 *  - The camera is the game's: it keeps the bead at `BEAD_AT` of the view's height with the window's scroll, written in a
 *    message task after each frame has rendered (`follow`), never inside a frame, where it would force a style recalc.
 */
import { DT_MAX, GAME, SLAB_LIFT } from '../constants';
import type { HolesApi } from '../families/holes';
import type { NodesShare } from '../families/graph-math';
import type { PadMount } from '../runout';
import type { DocRect, DrawingPlane, FamilyContext, FrameContext, Plane, PlaneKind, Pose } from '../types';
import { advance, BEAD_R0, type Bead, grow, type Input, newBead } from './physics';
import type { SimPort, StepResult } from './run';
import { createWorld, holeFor, measureWords, type World, type WordRow } from './world';

const SVG_NS = 'http://www.w3.org/2000/svg';
/** The bead sits this far down the view while it climbs (a share of the view's height). */
export const BEAD_AT = 0.68;
/** The bead's drawing: a 44 px box whose centre is the bead, satellites 15 px out. */
const BOX = 44;
const SAT_DISTANCE = 15;
const SAT_RADIUS = 2.5;
/** The spine's dot grown solid carries ten satellites on hairlines, and they multiply as it eats (spec 22, Decisions). */
export const MAX_SATS = 20;
export const MIN_SATS = 10;
/** Rows are measured and drawn this far (in view heights) ahead of the bead at tier 1, and from tier 2 up. */
export const LOOK_T1 = 1.5;
export const LOOK_T2 = 3;
/** Rows are kept this far behind the bead, in view heights. */
export const KEEP_BEHIND = 0.8;
/** The shortest gap between two measuring batches, ms. */
export const MEASURE_GAP_MS = 300;
/** A batch is measured once an unmeasured row is within the look-ahead plus this many view heights of the bead. */
export const MEASURE_WARN = 0.5;
/** The page has to be at least this many view heights long to be run. */
const MIN_PATH_H = 0.5;
/** Holes open this far ahead of the bead (view heights) and are let go this far behind it. */
const HOLES_AHEAD = 2;
const HOLES_BEHIND = 1.2;
/** The planes whose text is eaten. */
const WORD_KINDS: ReadonlySet<PlaneKind> = new Set<PlaneKind>([
  'row',
  'station',
  'title',
  'heading',
  'feature',
  'prose',
]);
const HATCH_PITCH = 4;
/** The trail (tier 2 and up): a hairline along the bead's path, a point every this many px, at most this many points. */
export const TRAIL_STEP = 8;
export const TRAIL_MAX = 120;
const EMPTY_POSE: Pose = { lift: 0, stand: 0, yaw: 0, raise: 0 };

export interface SimDeps {
  ctx: FamilyContext;
  /** The live pad (19's `onPad`), or null. */
  pad(): PadMount | null;
  /** The last frame context the engine gave. */
  frame(): FrameContext | null;
  win: Window;
  doc: Document;
}

interface RowView {
  plane: DrawingPlane;
  canvas: HTMLCanvasElement;
  key: string;
  pose: Pose;
}

/** How many satellites a bead of radius `r` carries: ten, growing to twenty as it eats. */
export function satelliteCount(r: number): number {
  const top = GAME.maxGrow * BEAD_R0;
  const t = Math.min(1, Math.max(0, (r - BEAD_R0) / (top - BEAD_R0)));
  return MIN_SATS + Math.round((MAX_SATS - MIN_SATS) * t);
}

const samePose = (a: Pose, b: Pose): boolean =>
  a.lift === b.lift && a.stand === b.stand && a.yaw === b.yaw && a.raise === b.raise;

function svg(doc: Document, tag: string, attrs: Record<string, string>): SVGElement {
  const el = doc.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
}

export interface TrailPoint {
  x: number;
  y: number;
}

/**
 * The trail after the bead reached `(x, y)`: a point is added once the bead is `TRAIL_STEP` px from the last one, and the
 * points further behind than `behind` (a document y below the bead) or beyond `TRAIL_MAX` fall off. Bounded, pure.
 */
export function pushTrail(points: readonly TrailPoint[], x: number, y: number, behind: number): TrailPoint[] {
  const last = points[points.length - 1];
  const out = last && Math.hypot(x - last.x, y - last.y) < TRAIL_STEP ? [...points] : [...points, { x, y }];
  let drop = 0;
  while (drop < out.length - 1 && ((out[drop] as TrailPoint).y > behind || out.length - drop > TRAIL_MAX)) drop += 1;
  return drop > 0 ? out.slice(drop) : out;
}

export interface Travel {
  bead: Bead;
  words: number;
  nodes: number;
  hopped: boolean;
  landed: boolean;
  /** A hole took the bead. */
  captured: boolean;
}

/**
 * One frame of real time `dt` (s) of the bead's run over the world, pure. The time goes in slices short enough that the bead
 * moves at most its own radius in each, and every slice eats what the bead touches and meets every hole: a slow frame
 * (half a second on a loaded box) still eats every word on the way, never only those at the frame's last spot. The run
 * stops at the first hole that takes the bead and at the finish row.
 */
export function travel(
  start: Bead,
  input: Input,
  dt: number,
  bounds: { left: number; right: number },
  w: World,
  viewH: number,
  finishY: number,
): Travel {
  let bead = start;
  let left = Math.max(0, dt);
  let words = 0;
  let nodes = 0;
  let hopped = false;
  let landed = false;
  let captured = false;
  let wantHop = input.hop;
  while (left > 1e-9 && bead.y > finishY) {
    const slice = Math.min(left, DT_MAX, bead.r / Math.max(bead.speed, GAME.min));
    left -= slice;
    const adv = advance(bead, { ...input, hop: wantHop }, slice, bounds, SLAB_LIFT, w.holeList());
    bead = adv.bead;
    if (adv.hopped) {
      hopped = true;
      wantHop = false;
    }
    if (adv.landed) landed = true;
    for (const c of adv.crossings) w.noteCrossing(c.hole, c.cleared);
    if (adv.captured !== null) {
      captured = true;
      break;
    }
    const ate = bead.contact ? w.eatWords(bead.x, bead.y, bead.r) : 0;
    const got = w.eatNodes(bead.x, bead.y, bead.r).length;
    words += ate;
    nodes += got;
    for (let i = 0; i < Math.min(ate, 60); i += 1) bead = { ...bead, r: grow(bead.r, GAME.eatWord, viewH) };
    for (let i = 0; i < got; i += 1) bead = { ...bead, r: grow(bead.r, GAME.eatNode, viewH) };
  }
  return { bead, words, nodes, hopped, landed, captured };
}

export function createSim(deps: SimDeps): SimPort {
  const { ctx, win, doc } = deps;
  let bead: Bead = newBead(0, 0, SLAB_LIFT);
  let world: World | null = null;
  let bounds = { left: 0, right: 0 };
  let startY = 0;
  let finishY = 0;
  let beadPlane: DrawingPlane | null = null;
  /** The camera's scroll, handed to a message task that runs after the frame renders (`follow`). */
  let channel: MessageChannel | null = null;
  let posted = false;
  let wantScroll: number | null = null;
  let trailPlane: DrawingPlane | null = null;
  let trailLine: SVGElement | null = null;
  let trail: TrailPoint[] = [];
  let spinner: SVGElement | null = null;
  let sats = 0;
  const views = new Map<number, RowView>();
  const measured = new Set<number>();
  const openHoles = new Map<number, true>();
  let measuring = false;
  let lastMeasure = Number.NEGATIVE_INFINITY;
  let nodesVersion = -1;
  /** The furthest the window can scroll, px, read once when a run is set up (the list has ended: the page does not grow). */
  let maxScroll = 0;

  // ── The bead ───────────────────────────────────────────────────────────────────────────────────────────────────────

  function buildBead(count: number): void {
    const el = beadPlane?.el as unknown as SVGElement | undefined;
    if (!el) return;
    while (el.firstChild) el.removeChild(el.firstChild);
    const g = svg(doc, 'g', {});
    for (let i = 0; i < count; i += 1) {
      const a = (i / count) * Math.PI * 2 - Math.PI / 2;
      const x = Math.cos(a) * SAT_DISTANCE;
      const y = Math.sin(a) * SAT_DISTANCE;
      g.appendChild(svg(doc, 'line', { class: 'fly-ro-spoke', x1: '0', y1: '0', x2: x.toFixed(2), y2: y.toFixed(2) }));
      g.appendChild(
        svg(doc, 'circle', { class: 'fly-ro-sat', cx: x.toFixed(2), cy: y.toFixed(2), r: String(SAT_RADIUS) }),
      );
    }
    g.appendChild(svg(doc, 'circle', { class: 'fly-ro-core', cx: '0', cy: '0', r: String(BEAD_R0) }));
    el.appendChild(g);
    spinner = g;
    sats = count;
  }

  function beadRect(): DocRect {
    const size = BOX * (bead.r / BEAD_R0);
    return { x: bead.x - size / 2, y: bead.y - size / 2, w: size, h: size };
  }

  function drawBead(f: FrameContext, vp: FrameContext['vp'], cam: FrameContext['cam']): void {
    const plane = beadPlane;
    if (!plane) return;
    const want = satelliteCount(bead.r);
    if (want !== sats) buildBead(want);
    spinner?.setAttribute('transform', `rotate(${((bead.roll * 180) / Math.PI).toFixed(1)})`);
    const rect = beadRect();
    plane.setRect(rect);
    plane.setPose({ lift: bead.z });
    (plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(rect, { ...EMPTY_POSE, lift: bead.z }, cam, vp);
  }

  // ── The trail (tier 2 and up; tier 1 drops it, NFR) ─────────────────────────────────────────────────────────────────

  function dropTrail(): void {
    trailPlane?.remove();
    trailPlane = null;
    trailLine = null;
  }

  function drawTrail(f: FrameContext, vp: FrameContext['vp'], cam: FrameContext['cam']): void {
    trail = pushTrail(trail, bead.x, bead.y, bead.y + KEEP_BEHIND * f.vp.h);
    if (f.tier < 2 || trail.length < 2) {
      dropTrail();
      return;
    }
    let x0 = Infinity;
    let y0 = Infinity;
    let x1 = -Infinity;
    let y1 = -Infinity;
    for (const p of trail) {
      x0 = Math.min(x0, p.x);
      y0 = Math.min(y0, p.y);
      x1 = Math.max(x1, p.x);
      y1 = Math.max(y1, p.y);
    }
    const rect: DocRect = {
      x: Math.floor(x0) - 2,
      y: Math.floor(y0) - 2,
      w: Math.ceil(x1 - x0) + 4,
      h: Math.ceil(y1 - y0) + 4,
    };
    if (!trailPlane) {
      trailPlane = ctx.plane({ layer: 'over', kind: 'svg', rect, pose: { lift: SLAB_LIFT } });
      const el = trailPlane.el as unknown as SVGElement;
      el.setAttribute('class', 'fly-plane fly-game-trail');
      trailLine = svg(doc, 'polyline', { class: 'fly-game-trail-line' });
      el.appendChild(trailLine);
      // The bead stays drawn over its own trail (the layer paints in document order).
      const beadEl = beadPlane?.el;
      if (beadEl?.parentNode) beadEl.parentNode.appendChild(beadEl);
    } else trailPlane.setRect(rect);
    const el = trailPlane.el as unknown as SVGElement;
    el.setAttribute('viewBox', `0 0 ${rect.w} ${rect.h}`);
    trailLine?.setAttribute(
      'points',
      trail.map((p) => `${(p.x - rect.x).toFixed(1)},${(p.y - rect.y).toFixed(1)}`).join(' '),
    );
    (trailPlane.el as HTMLElement).style.transform = f.geometry.planeMatrix(
      rect,
      { ...EMPTY_POSE, lift: SLAB_LIFT },
      cam,
      vp,
    );
  }

  // ── Rows: targets and hatching ─────────────────────────────────────────────────────────────────────────────────────

  function drawRow(view: RowView, row: WordRow, targets: boolean, ink: FrameContext['ink'], dpr: number): void {
    const c = view.plane.ctx2d;
    if (!c) return;
    const { rect } = row;
    c.setTransform(dpr, 0, 0, dpr, 0, 0);
    c.clearRect(0, 0, rect.w, rect.h);
    c.lineWidth = 1;
    for (const w of row.words) {
      const x = Math.round(w.x - rect.x) - 0.5;
      const y = Math.round(w.y - rect.y) - 0.5;
      const bw = Math.round(w.w) + 1;
      const bh = Math.round(w.h) + 1;
      if (w.eaten) {
        c.fillStyle = ink.bg;
        c.fillRect(x, y, bw, bh);
        c.save();
        c.beginPath();
        c.rect(x, y, bw, bh);
        c.clip();
        c.strokeStyle = ink.muted;
        c.beginPath();
        for (let k = -bh; k < bw; k += HATCH_PITCH) {
          c.moveTo(x + k, y + bh);
          c.lineTo(x + k + bh, y);
        }
        c.stroke();
        c.restore();
      } else if (targets) {
        c.strokeStyle = ink.text;
        c.strokeRect(x, y, bw, bh);
      }
    }
  }

  function viewFor(row: WordRow, plane: Plane): RowView | null {
    const old = views.get(row.key);
    if (old) return old;
    const made = ctx.plane({ layer: 'over', kind: 'canvas', rect: plane.rect, pose: plane.pose });
    const canvas = made.el as HTMLCanvasElement;
    const view: RowView = { plane: made, canvas, key: '', pose: { ...plane.pose } };
    views.set(row.key, view);
    return view;
  }

  function dropView(key: number): void {
    views.get(key)?.plane.remove();
    views.delete(key);
  }

  function syncRows(f: FrameContext, w: World, vp: FrameContext['vp'], cam: FrameContext['cam'], look: number): void {
    const H = f.vp.h;
    const byId = new Map<number, Plane>();
    for (const p of f.planes) byId.set(p.id, p);
    const ahead = bead.y - look * H;
    const behind = bead.y + KEEP_BEHIND * H;
    for (const row of w.rows.values()) {
      const plane = byId.get(row.key);
      const mid = row.rect.y + row.rect.h / 2;
      if (!plane || mid < ahead || mid > behind) {
        dropView(row.key);
        continue;
      }
      const view = viewFor(row, plane);
      if (!view) continue;
      const targets = mid < bead.y - bead.r && bead.y - mid < look * H;
      const key = `${row.version}|${targets ? 1 : 0}|${ink(f)}|${f.vp.dpr}|${Math.round(plane.rect.w)}x${Math.round(plane.rect.h)}`;
      if (
        plane.rect.x !== view.plane.rect.x ||
        plane.rect.y !== view.plane.rect.y ||
        plane.rect.w !== view.plane.rect.w ||
        plane.rect.h !== view.plane.rect.h
      ) {
        view.plane.setRect(plane.rect);
      }
      if (view.key !== key) {
        view.key = key;
        row.rect = { ...plane.rect };
        drawRow(view, row, targets, f.ink, f.vp.dpr);
      }
      if (!samePose(view.pose, plane.pose)) {
        view.pose = { ...plane.pose };
        view.plane.setPose(plane.pose);
      }
      // The camera the scroll will have, so the canvas stands exactly where the row does.
      (view.canvas as HTMLElement).style.transform = f.geometry.planeMatrix(view.plane.rect, view.pose, cam, vp);
    }
    for (const key of [...views.keys()]) if (!w.rows.has(key)) dropView(key);
  }

  const ink = (f: FrameContext): string => `${f.ink.text}${f.ink.muted}${f.ink.bg}`;

  // ── Holes (05's funnels at the band boundaries) ────────────────────────────────────────────────────────────────────

  function syncHoles(f: FrameContext, w: World, api: HolesApi): void {
    const H = f.vp.h;
    const cx = (f.strip.left + f.strip.right) / 2;
    for (const band of f.bands) {
      const y = band.start;
      if (openHoles.has(y) || y <= finishY + 60 || y >= startY - 80) continue;
      if (y >= bead.y - 40 || y < bead.y - HOLES_AHEAD * H) continue;
      const r = holeFor(bead.r);
      api.open(y, r);
      w.addHole(cx, y, r);
      openHoles.set(y, true);
    }
    for (const y of [...openHoles.keys()]) {
      if (y > bead.y + HOLES_BEHIND * H) {
        api.close(y);
        w.dropHole(y);
        openHoles.delete(y);
      }
    }
  }

  // ── Measuring ──────────────────────────────────────────────────────────────────────────────────────────────────────

  function queueMeasure(f: FrameContext, w: World, look: number): void {
    if (measuring || f.now - lastMeasure < MEASURE_GAP_MS) return;
    const H = f.vp.h;
    // Every batch clears every posed plane's transform for a frame, so batches are few and large: one is taken only when
    // a row the bead will reach within `look` (plus half a view of warning) is still unmeasured, and it then takes every
    // unmeasured row of the engine's window ahead of the bead (about three and a half views), not just that one.
    const open = f.planes.filter(
      (p) => !measured.has(p.id) && WORD_KINDS.has(p.kind) && p.rect.y <= bead.y + KEEP_BEHIND * H,
    );
    if (!open.some((p) => p.rect.y + p.rect.h >= bead.y - (look + MEASURE_WARN) * H)) return;
    const batch = open;
    measuring = true;
    lastMeasure = f.now;
    for (const p of batch) measured.add(p.id);
    const locale = doc.documentElement.lang || undefined;
    ctx.measure(() => {
      try {
        for (const p of batch) {
          w.addRow(p.id, p.rect, measureWords(p.el, doc, { x: win.scrollX, y: win.scrollY }, locale));
        }
      } finally {
        measuring = false;
      }
    });
  }

  // ── The camera ─────────────────────────────────────────────────────────────────────────────────────────────────────

  /**
   * The camera follows the bead with the window's scroll: the engine poses every content plane from the scroll it reads
   * at the top of a frame, so the page and the sheet move as one. A `scrollTo` inside the frame would need layout after
   * every pose the frame has written (a whole-document style recalc on a long feed), so the scroll is handed to a message
   * task that runs once the frame has rendered, when layout is clean and the scroll costs nothing; the next frame reads it
   * and poses everything, the game's planes included, from it. Meanwhile this frame draws with the camera it was given,
   * so nothing of the game slips against the page. The scroll leads the bead by the distance it rolled this frame (the
   * next frame's travel, near enough), so the bead stays near `BEAD_AT` of the view instead of trailing by a frame.
   * Without `MessageChannel` the scroll is written at once, as before.
   */
  function follow(f: FrameContext, rolled: number): void {
    const H = f.vp.h;
    const lead = Math.min(Math.max(0, rolled), H / 2);
    wantScroll = Math.round(Math.min(Math.max(0, bead.y - lead - BEAD_AT * H), maxScroll));
    if (wantScroll === Math.round(f.vp.scrollY)) return;
    if (!channel && typeof MessageChannel === 'function') {
      channel = new MessageChannel();
      channel.port1.onmessage = applyScroll;
    }
    if (!channel) {
      applyScroll();
      return;
    }
    if (posted) return;
    posted = true;
    channel.port2.postMessage(0);
  }

  function applyScroll(): void {
    posted = false;
    const top = wantScroll;
    wantScroll = null;
    if (world === null || top === null) return;
    win.scrollTo({ top, behavior: 'instant' });
  }

  function closeChannel(): void {
    channel?.port1.close();
    channel?.port2.close();
    channel = null;
    posted = false;
    wantScroll = null;
  }

  // ── The port ───────────────────────────────────────────────────────────────────────────────────────────────────────

  function teardown(): void {
    closeChannel();
    beadPlane?.remove();
    beadPlane = null;
    dropTrail();
    trail = [];
    spinner = null;
    sats = 0;
    for (const key of [...views.keys()]) dropView(key);
    const api = ctx.read<HolesApi>('holes');
    for (const y of openHoles.keys()) api?.close(y);
    openHoles.clear();
    measured.clear();
    measuring = false;
    world = null;
  }

  return {
    reset() {
      const f = deps.frame();
      const pad = deps.pad();
      if (!f || !pad) return false;
      teardown();
      const rect = pad.plane.rect;
      bounds = { left: f.strip.left, right: f.strip.right };
      if (!(bounds.right - bounds.left > 2 * BEAD_R0)) return false;
      const cx = rect.x + rect.w * (f.vp.rtl ? 0.75 : 0.25);
      startY = rect.y + rect.h / 2;
      finishY = Math.max(0, f.strip.top);
      if (startY - finishY < MIN_PATH_H * f.vp.h) return false;
      bead = newBead(Math.min(bounds.right - BEAD_R0, Math.max(bounds.left + BEAD_R0, cx)), startY, SLAB_LIFT);
      world = createWorld(bounds);
      nodesVersion = -1;
      lastMeasure = Number.NEGATIVE_INFINITY;
      maxScroll = Math.max(0, doc.documentElement.scrollHeight - win.innerHeight);
      beadPlane = ctx.plane({ layer: 'over', kind: 'svg', rect: beadRect(), pose: { lift: bead.z } });
      const el = beadPlane.el as unknown as SVGElement;
      el.setAttribute('class', 'fly-plane fly-ro-bead fly-game-bead');
      el.setAttribute('viewBox', `${-BOX / 2} ${-BOX / 2} ${BOX} ${BOX}`);
      buildBead(MIN_SATS);
      return true;
    },

    step(f, input): StepResult {
      const w = world;
      if (!w) return { status: 'running', words: 0, nodes: 0, hopped: false, landed: false };
      const look = f.tier >= 2 ? LOOK_T2 : LOOK_T1;
      const share = ctx.read<NodesShare>('nodes');
      if (share && share.version !== nodesVersion) {
        nodesVersion = share.version;
        w.seeNodes(share.nodes);
      }

      const fromY = bead.y;
      const moved = travel(bead, input, f.dt, bounds, w, f.vp.h, finishY);
      bead = moved.bead;
      const { words, nodes, hopped, landed, captured } = moved;
      const status: StepResult['status'] = captured ? 'fell' : bead.y <= finishY ? 'finished' : 'running';
      // The camera (applied after this frame renders), then every write of the game's own: holes open ahead (they meet
      // the bead from the next frame on, two views ahead of it), the next batch of words is queued, the rows, the trail
      // and the bead are drawn with this frame's camera.
      const { vp, cam } = f;
      if (status === 'running') {
        follow(f, fromY - bead.y);
        const holesApi = ctx.read<HolesApi>('holes');
        if (holesApi) syncHoles(f, w, holesApi);
        queueMeasure(f, w, look);
        syncRows(f, w, vp, cam, look);
        drawTrail(f, vp, cam);
        drawBead(f, vp, cam);
      }
      return { status, words, nodes, hopped, landed };
    },

    tally() {
      return world?.tally() ?? { nodesEaten: 0, nodesSeen: 0, wordsEaten: 0, wordsSeen: 0, jumps: 0, holes: 0 };
    },
    pathPx: () => Math.max(0, startY - finishY),
    teardown,
  };
}
