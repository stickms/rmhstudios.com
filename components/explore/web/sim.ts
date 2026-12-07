/**
 * The web's physics, for dragging a node the way Obsidian's graph view does. Every hub and leaf sits on a spring to its
 * place, so a dragged node drags its neighbours along and the whole web heals when it is let go; once everything is
 * back within a hair of its place, every coordinate snaps to the server's layout exactly and the simulation sleeps, so
 * the layout the model designed is the one rest state.
 *
 * Pure: model units in, model units out, no DOM, no clock and no randomness. The caller owns time and passes each
 * frame's delta to `step`. `sim.home` is the model's own seats (shared, never written); `sim.live` has the same index
 * tables and its own coordinates, which `drawWeb` draws and the stage moves the links by.
 *
 * Forces, all as accelerations in model units per second squared (a hub weighs `HUB_MASS` leaves, and carries its own
 * leaves' weight too):
 * - a hub on a soft spring to its seat, and ties as weak springs between tied hubs toward their home distance;
 * - a leaf on a stiffer spring to its hub's live place plus its home offset, whose reaction tugs the hub;
 * - dust on a spring of its own to its hub, with no reaction;
 * - a short push between every pair of hubs and leaves closer than the layout's gap or their home distance, whichever
 *   is smaller, so the net push on every node at home is exactly zero.
 */
import { clamp } from '@/lib/core/math';
import { TALL_H, TALL_MARGIN, WIDE_H, WIDE_MARGIN, type ExploreIndexModel } from '@/lib/explore-index';
import { homeNodes, type Layout, type WebNodes } from './nodes';

export interface WebSim {
  layout: Layout;
  /** The model's seats: shared with `homeNodes` and never written. */
  home: WebNodes;
  /** The same index tables as `home`, with the simulation's own coordinates. */
  live: WebNodes;
  /** True from a pin until the web has settled home. */
  awake: boolean;
  /** The pinned node's index, or -1. */
  pinned: number;
  vx: Float64Array;
  vy: Float64Array;
  /** The pin's own position, and how far it has moved since the last step, for its velocity. */
  pinX: number;
  pinY: number;
  moveX: number;
  moveY: number;
  pinVX: number;
  pinVY: number;
  /** Time not yet spent in whole substeps. */
  spare: number;
  /** Seconds simulated since the last pin was let go: past `SETTLE_MAX` the web is put home whatever it is doing. */
  loose: number;
  /** Per node: the dust's spring frequency in radians per second (unused for hubs and leaves). */
  omega: Float64Array;
  /** Pairs of hub and leaf nodes that push, flattened: `a, b, range` per pair. */
  pairs: Float64Array;
  /** Per hub: the share of a leaf spring's force the hub feels back, one over its weight with its leaves. */
  pull: Float64Array;
  /** Scratch: each node's acceleration. */
  ax: Float64Array;
  ay: Float64Array;
  /** The ties as flat triples: hub a, hub b, home distance. */
  ties: Float64Array;
  margin: number;
  height: number;
}

/** The substep, and the longest frame `step` will take whole: a longer pause is spent as if it were this long. */
const SUBSTEP = 1 / 120;
const MAX_DT = 1 / 20;
/**
 * A hub weighs this many leaves, and moves with its own leaves' weight as well: the reaction on it from one leaf's
 * spring is the leaf's force over `HUB_MASS` plus the hub's leaf count. So a hub with eighteen leaves and one with
 * three both come home with a small overshoot, where a fixed weight let the big cluster's leaves swing its hub far past.
 */
const HUB_MASS = 6;
const TAU = Math.PI * 2;
/** Hub to its seat: about 1.2 Hz, damping ratio 0.8. */
const HUB_W = TAU * 1.2;
const HUB_Z = 0.8;
/**
 * A tie's stiffness. A hub on one tie follows its dragged neighbour by `TIE_K / (TIE_K + HUB_W^2)` of the drag along
 * the tie: about 18 percent here.
 */
const TIE_K = 12.5;
/** Leaf to its hub: about 1.7 Hz, damping ratio 0.55, so it trails and settles with a small overshoot. */
const LEAF_W = TAU * 1.7;
const LEAF_Z = 0.55;
/** Dust to its hub: 1.4 to 2.4 Hz by index, so a burst does not move as one rigid body. Damping ratio 0.5. */
const DUST_Z = 0.5;
/** The push between two close nodes, per unit of overlap, and the layout's own gap in model units. */
const PUSH = 220;
const GAP: Record<Layout, number> = { wide: 50, tall: 92 };
/** The fastest a released node may be thrown, in model units per second. */
const THROW_MAX = 700;
/** How much of the last frame's pin velocity a new frame keeps: a smoothing across frames. */
const PIN_KEEP = 0.5;
/**
 * Rest: everything this near its place (model units, a third of a pixel on a map 1000 pixels wide) and this slow
 * (units per second) snaps home, a step too small to see.
 */
const REST_POS = 0.3;
const REST_VEL = 1;
/**
 * The longest the web may take to settle once let go, in simulated seconds. A release settles in under three; this is
 * the guarantee that the simulation always ends (nodes wedged against each other or a wall), so the loop always stops.
 */
const SETTLE_MAX = 8;
/** A node never moves faster than this, so a violent pin cannot send the integration out of range. */
const SPEED_MAX = 4000;

export function createSim(model: ExploreIndexModel, layout: Layout): WebSim {
  const home = homeNodes(model, layout);
  const live: WebNodes = { ...home, x: Float64Array.from(home.x), y: Float64Array.from(home.y) };
  const range = GAP[layout];
  const pairs: number[] = [];
  const bodies = home.dustStart.length > 0 ? home.dustStart[0]! : home.count;
  for (let a = 0; a < bodies; a++) {
    for (let b = a + 1; b < bodies; b++) {
      const r = Math.min(range, Math.hypot(home.x[a]! - home.x[b]!, home.y[a]! - home.y[b]!));
      if (r > 0) pairs.push(a, b, r);
    }
  }
  const omega = new Float64Array(home.count);
  for (let i = bodies; i < home.count; i++) omega[i] = TAU * (1.4 + ((i * 37) % 11) / 10);
  return {
    layout,
    home,
    live,
    awake: false,
    pinned: -1,
    vx: new Float64Array(home.count),
    vy: new Float64Array(home.count),
    pinX: 0,
    pinY: 0,
    moveX: 0,
    moveY: 0,
    pinVX: 0,
    pinVY: 0,
    spare: 0,
    loose: 0,
    omega,
    pull: Float64Array.from(home.leafCount, (leaves) => 1 / (HUB_MASS + leaves)),
    pairs: Float64Array.from(pairs),
    ax: new Float64Array(home.count),
    ay: new Float64Array(home.count),
    ties: Float64Array.from(
      model.ties.flatMap(([a, b]) => [a, b, Math.hypot(home.x[a]! - home.x[b]!, home.y[a]! - home.y[b]!)]),
    ),
    margin: layout === 'wide' ? WIDE_MARGIN : TALL_MARGIN,
    height: layout === 'wide' ? WIDE_H : TALL_H,
  };
}

/** Holds a hub or leaf at `(x, y)` in model units, clamped into the space, and wakes the sim. Calling again moves it. */
export function pin(sim: WebSim, node: number, x: number, y: number): void {
  if (!Number.isFinite(x) || !Number.isFinite(y)) return;
  if (!(node >= 0 && node < sim.home.dustStart[0]!) || !Number.isInteger(node)) return;
  const px = clamp(x, sim.margin, 1000 - sim.margin);
  const py = clamp(y, sim.margin, sim.height - sim.margin);
  if (sim.pinned !== node) {
    if (sim.pinned >= 0) unpin(sim);
    sim.pinned = node;
    sim.moveX = sim.moveY = 0;
    sim.pinVX = sim.pinVY = 0;
    sim.vx[node] = sim.vy[node] = 0;
  } else {
    sim.moveX += px - sim.pinX;
    sim.moveY += py - sim.pinY;
  }
  sim.pinX = px;
  sim.pinY = py;
  sim.loose = 0;
  sim.live.x[node] = px;
  sim.live.y[node] = py;
  sim.awake = true;
}

/** Lets go: the node keeps the pin's recent velocity, capped, including a move no step has seen yet. */
export function unpin(sim: WebSim): void {
  const node = sim.pinned;
  if (node < 0) return;
  if (sim.moveX !== 0 || sim.moveY !== 0) {
    // A move and the release inside one frame: fold the move in as a step at 60 Hz would.
    sim.pinVX = sim.pinVX * PIN_KEEP + sim.moveX * 60 * (1 - PIN_KEEP);
    sim.pinVY = sim.pinVY * PIN_KEEP + sim.moveY * 60 * (1 - PIN_KEEP);
  }
  const speed = Math.hypot(sim.pinVX, sim.pinVY);
  const cap = speed > THROW_MAX ? THROW_MAX / speed : 1;
  sim.vx[node] = sim.pinVX * cap;
  sim.vy[node] = sim.pinVY * cap;
  sim.pinned = -1;
  sim.pinVX = sim.pinVY = 0;
  sim.moveX = sim.moveY = 0;
  sim.loose = 0;
}

/** Snaps everything home, asleep. */
export function reset(sim: WebSim): void {
  sim.live.x.set(sim.home.x);
  sim.live.y.set(sim.home.y);
  sim.vx.fill(0);
  sim.vy.fill(0);
  sim.pinned = -1;
  sim.pinVX = sim.pinVY = 0;
  sim.moveX = sim.moveY = 0;
  sim.spare = 0;
  sim.loose = 0;
  sim.awake = false;
}

/** Advances by `dt` seconds (at most a twentieth of one is simulated) and returns whether the sim is still awake. */
export function step(sim: WebSim, dt: number): boolean {
  if (!sim.awake) return false;
  const frame = dt > 0 ? Math.min(dt, MAX_DT) : 0;
  if (sim.pinned >= 0) {
    // The pin's velocity over this frame, smoothed, so a release throws the node and a held pin throws nothing.
    const seen = dt > 0 && Number.isFinite(dt) ? Math.max(dt, SUBSTEP) : SUBSTEP;
    sim.pinVX = sim.pinVX * PIN_KEEP + (sim.moveX / seen) * (1 - PIN_KEEP);
    sim.pinVY = sim.pinVY * PIN_KEEP + (sim.moveY / seen) * (1 - PIN_KEEP);
    sim.moveX = sim.moveY = 0;
  }
  sim.spare += frame;
  while (sim.spare >= SUBSTEP) {
    sim.spare -= SUBSTEP;
    advance(sim, SUBSTEP);
  }
  if (sim.pinned < 0) {
    sim.loose += frame;
    if (atRest(sim) || sim.loose > SETTLE_MAX) {
      reset(sim);
      return false;
    }
  }
  return true;
}

function atRest(sim: WebSim): boolean {
  const { live, home, vx, vy } = sim;
  for (let i = 0; i < live.count; i++) {
    if (Math.abs(live.x[i]! - home.x[i]!) > REST_POS || Math.abs(live.y[i]! - home.y[i]!) > REST_POS) return false;
    if (Math.abs(vx[i]!) > REST_VEL || Math.abs(vy[i]!) > REST_VEL) return false;
  }
  return true;
}

/** One substep: forces, then semi-implicit Euler (velocity first, then position with the new velocity), then bounds. */
function advance(sim: WebSim, h: number): void {
  const { live, home, vx, vy, ax, ay, pinned } = sim;
  const { x, y } = live;
  const H = live.hubs;
  ax.fill(0);
  ay.fill(0);
  if (pinned >= 0) {
    vx[pinned] = sim.pinVX;
    vy[pinned] = sim.pinVY;
  }

  // A hub to its seat.
  const cHub = 2 * HUB_Z * HUB_W;
  for (let i = 0; i < H; i++) {
    ax[i] = -HUB_W * HUB_W * (x[i]! - home.x[i]!) - cHub * vx[i]!;
    ay[i] = -HUB_W * HUB_W * (y[i]! - home.y[i]!) - cHub * vy[i]!;
  }

  // A tie: a spring between two hubs toward the distance they have at home.
  const ties = sim.ties;
  for (let t = 0; t < ties.length; t += 3) {
    const a = ties[t]!;
    const b = ties[t + 1]!;
    const dx = x[b]! - x[a]!;
    const dy = y[b]! - y[a]!;
    const d = Math.hypot(dx, dy);
    if (d < 1e-9) continue;
    const f = (TIE_K * (d - ties[t + 2]!)) / d;
    ax[a] = ax[a]! + f * dx;
    ay[a] = ay[a]! + f * dy;
    ax[b] = ax[b]! - f * dx;
    ay[b] = ay[b]! - f * dy;
  }

  // A leaf to its hub's live place plus its home offset; the hub feels the reaction over its weight (`pull`). Dust
  // follows the same way on a spring of its own and does not pull back.
  const cLeaf = 2 * LEAF_Z * LEAF_W;
  for (let n = H; n < live.count; n++) {
    const p = live.parent[n]!;
    const w = sim.omega[n]!;
    const isLeaf = w === 0;
    const k = isLeaf ? LEAF_W : w;
    const c = isLeaf ? cLeaf : 2 * DUST_Z * w;
    const gx = x[n]! - x[p]! - (home.x[n]! - home.x[p]!);
    const gy = y[n]! - y[p]! - (home.y[n]! - home.y[p]!);
    const fx = -k * k * gx - c * (vx[n]! - vx[p]!);
    const fy = -k * k * gy - c * (vy[n]! - vy[p]!);
    ax[n] = fx;
    ay[n] = fy;
    if (isLeaf) {
      ax[p] = ax[p]! - fx * sim.pull[p]!;
      ay[p] = ay[p]! - fy * sim.pull[p]!;
    }
  }

  // A push between close hubs and leaves, never past their home distance, so at home it is exactly zero.
  const pairs = sim.pairs;
  for (let t = 0; t < pairs.length; t += 3) {
    const a = pairs[t]!;
    const b = pairs[t + 1]!;
    const r = pairs[t + 2]!;
    const dx = x[b]! - x[a]!;
    const dy = y[b]! - y[a]!;
    const d = Math.hypot(dx, dy);
    if (!(d < r)) continue;
    // Two nodes on one spot have no direction to part in: part them along the x axis, the same way every time.
    const f = d < 1e-9 ? PUSH * r : (PUSH * (r - d)) / d;
    const ux = d < 1e-9 ? 1 : dx;
    const uy = d < 1e-9 ? 0 : dy;
    const wa = a < H ? 1 / HUB_MASS : 1;
    const wb = b < H ? 1 / HUB_MASS : 1;
    ax[a] = ax[a]! - f * ux * wa;
    ay[a] = ay[a]! - f * uy * wa;
    ax[b] = ax[b]! + f * ux * wb;
    ay[b] = ay[b]! + f * uy * wb;
  }

  // Integrate, then keep every node inside the space, which always includes its own seat (so a seat the layout left
  // outside the margin can still be reached). A node pushed into a wall loses its speed into it.
  const bodies = live.dustStart.length > 0 ? live.dustStart[0]! : live.count;
  const lo = sim.margin;
  const hiX = 1000 - lo;
  const hiY = sim.height - lo;
  for (let n = 0; n < live.count; n++) {
    if (n === pinned) continue;
    vx[n] = clamp(vx[n]! + ax[n]! * h, -SPEED_MAX, SPEED_MAX);
    vy[n] = clamp(vy[n]! + ay[n]! * h, -SPEED_MAX, SPEED_MAX);
    const dust = n >= bodies;
    const hx = home.x[n]!;
    const hy = home.y[n]!;
    const nx = x[n]! + vx[n]! * h;
    const ny = y[n]! + vy[n]! * h;
    x[n] = clamp(nx, Math.min(dust ? 4 : lo, hx), Math.max(dust ? 996 : hiX, hx));
    y[n] = clamp(ny, Math.min(dust ? 4 : lo, hy), Math.max(dust ? sim.height - 4 : hiY, hy));
    if (x[n] !== nx) vx[n] = 0;
    if (y[n] !== ny) vy[n] = 0;
  }
}
