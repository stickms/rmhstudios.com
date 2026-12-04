/**
 * Tumbling cubes (Sprint 16, 17; REF-F30, E16): small patches of wireframe cubes in the margins, 5 × 4 cells each. A cube
 * rolls one cell about its leading bottom edge (a quarter turn over `ROLL_S` with an ease-in-out), pauses `CUBE_PAUSE`
 * seconds (one pause in `CUBE_ODD` is `ODD_FACTOR` times as long) and rolls again, never into an occupied cell or out of
 * the patch. Pointing at a cube lights it (ink instead of muted) and leans it `CUBE_LEAN_DEG` toward the pointer; a press
 * in a patch knocks the cubes within `KNOCK_RADIUS` cells: each is shoved `CUBE_KNOCK` of a cell away from the pointer
 * and rolls up to `CUBE_KNOCKS` cells that way at once, ignoring its pause.
 *
 * A patch is one lying canvas tile in the margin layer, reserved in a lane (P-7: a patch that gets no lane draws nothing,
 * and one that leaves a lane is hidden). The simulation is in cell units and has no clock of its own: it is stepped with
 * the frame's `dt`, and a cube that is merely idling moves only while ambient motion is permitted (`f.ambient`), so the
 * patches stop with the ambient clock; a knock, a shove and a lean are answers to the reader's input and finish
 * regardless. The family wants the ambient clock only while a patch is granted and on the screen, so a page without one
 * has nothing pending at rest. A patch is redrawn only when something in it moved, the hover changed, the ink changed or
 * its geometry changed: one stroke per ink (at most four per patch), never at rest.
 *
 * Every patch is seeded from the surface's path and its index along the page, so a page's patches look the same on each
 * visit. Ink comes from the frame's `ink` (front edges muted, back edges the rule colour, a hovered cube in the text ink
 * over muted back edges; a patch beyond `FAR_H` viewport heights from the reading row steps to the rule colour, the
 * reference's 0.3 alpha as a token step).
 */
import { mulberry32, shuffle } from '@/lib/core/rng';
import { CUBE_KNOCK, CUBE_KNOCKS, CUBE_LEAN_DEG, CUBE_ODD, CUBE_PATCH, CUBE_PAUSE } from '../constants';
import type { DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, Ink, MarginSlot } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';

/** A quarter turn takes this long, s. */
export const ROLL_S = 0.28;
/** An odd pause is this many times a normal one. */
export const ODD_FACTOR = 2.5;
/** Share of a patch's cells that hold a cube. */
export const FILL = 0.4;
/** A knock reaches the cubes this many cells from the pointer. */
export const KNOCK_RADIUS = 2;
/** The pointer lights the nearest cube this near its centre, in cells. */
export const HOVER_RADIUS = 0.75;
/** A shove dies away with this time constant, s; a lean reaches over this one. */
const KICK_TAU = 0.12;
const LEAN_TAU = 0.09;
/** Retry a blocked roll after this long, s. */
const RETRY_S = 0.3;
/** A knock's roll retries a blocked cell this often, s, and this many times at most. */
const RETRY_KNOCK_S = 0.05;
const MAX_RETRIES = 14;
/** The longest step the simulation takes in one go, s. */
const SLICE = 0.05;

/** The view: the patch is turned `YAW` about the vertical and tilted `PITCH` toward the reader. */
export const YAW = 0.35;
export const PITCH = 0.9;
const COS_Y = Math.cos(YAW);
const SIN_Y = Math.sin(YAW);
const COS_P = Math.cos(PITCH);
const SIN_P = Math.sin(PITCH);
/** Room around the patch in the tile, in cells (a rolling cube's corner, a shove, a lean). */
const PAD = 0.55;
/** How high a rolling cube reaches, in cells (its diagonal). */
const REACH = Math.SQRT2;

/** Margin priority: scenery, below the journey's lane (0 is the lowest) only in being asked for second. */
const PRIORITY = 10;
/** Gap between the strip and a patch, px. */
const GAP = 28;
/** One patch every this many viewport heights; the one in this many on the start side. */
const SPACING_H = 2.5;
const START_EVERY = 3;
/** At most this many patches at a time (≤ 60 cubes in the window). */
const MAX_PATCHES = 3;
/** A patch beyond this many viewport heights from the reading row is drawn in the rule colour. */
const FAR_H = 6;
/** A patch farther than this (px) outside the screen is neither stepped nor drawn. */
const SLACK = 60;
/**
 * A patch whose lane is taken where it was asked for (a formula or a mark got there first, or a short keep-out such as
 * the margin column's pinned dock sat on those rows when the lanes were last measured) asks again this many viewport
 * heights up or down the sheet, nearest first, before it gives up.
 */
export const SHIFTS_H: readonly number[] = [0, -0.35, 0.35, -0.7, 0.7];
/** The strip's width over the cube's edge. */
const EDGE_SHARE = 30;
const EDGE_MIN = 10;

export type Rng = () => number;

/** FNV-1a over a string: the surface's path becomes a seed. */
export function hashSeed(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i += 1) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

export interface Pause {
  /** The uniform draw over `CUBE_PAUSE`, s. */
  base: number;
  odd: boolean;
  /** What the cube waits, s: `base`, or `ODD_FACTOR` times it for an odd one. */
  seconds: number;
}

/** One pause: uniform over `CUBE_PAUSE`, and with probability `CUBE_ODD` stretched. */
export function drawPause(rng: Rng): Pause {
  const base = CUBE_PAUSE[0] + rng() * (CUBE_PAUSE[1] - CUBE_PAUSE[0]);
  const odd = rng() < CUBE_ODD;
  return { base, odd, seconds: odd ? base * ODD_FACTOR : base };
}

export interface Cube {
  /** The cell it stands in; while rolling, the cell it left. */
  x: number;
  y: number;
  /** The direction of the roll under way (or the last one). */
  dx: number;
  dy: number;
  rolling: boolean;
  /** 0..1 along the roll under way. */
  p: number;
  /** Time left before the next roll, s. */
  wait: number;
  odd: boolean;
  /** Rolls still owed to a knock, and their direction. A cube with a knock to answer ignores its pause and the clock. */
  queued: number;
  qdx: number;
  qdy: number;
  forced: boolean;
  /** The shove, in cells (decays). */
  kx: number;
  ky: number;
  /** 0..1 toward the pointer, and the direction it leans. */
  lean: number;
  lx: number;
  ly: number;
  /** How many rolls a knock has started (a test reads it). */
  knocked: number;
  /** Times a knock's roll waited for a cube that was on its way out of the cell. */
  retries: number;
}

export interface Patch {
  cols: number;
  rows: number;
  cubes: Cube[];
  /** Cell → cube index + 1 (a rolling cube holds its source and its target). */
  occ: number[];
  rng: Rng;
}

const DIRS: ReadonlyArray<readonly [number, number]> = [
  [1, 0],
  [-1, 0],
  [0, 1],
  [0, -1],
];

/** A patch with `count` cubes in distinct cells, each waiting out a first pause, all from `seed`. */
export function createPatch(
  seed: number,
  cols: number = CUBE_PATCH[0],
  rows: number = CUBE_PATCH[1],
  count: number = Math.round(cols * rows * FILL),
): Patch {
  const rng = mulberry32(seed);
  const cells = shuffle(
    Array.from({ length: cols * rows }, (_, i) => i),
    rng,
  );
  const patch: Patch = { cols, rows, cubes: [], occ: new Array<number>(cols * rows).fill(0), rng };
  for (const cell of cells.slice(0, Math.min(count, cells.length))) {
    const cube: Cube = {
      x: cell % cols,
      y: Math.floor(cell / cols),
      dx: 1,
      dy: 0,
      rolling: false,
      p: 0,
      wait: rng() * CUBE_PAUSE[1],
      odd: false,
      queued: 0,
      qdx: 0,
      qdy: 0,
      forced: false,
      kx: 0,
      ky: 0,
      lean: 0,
      lx: 0,
      ly: 1,
      knocked: 0,
      retries: 0,
    };
    patch.cubes.push(cube);
    patch.occ[cube.y * cols + cube.x] = patch.cubes.length;
  }
  return patch;
}

/** Ease-in-out (a quarter turn starts and ends gently). */
export function ease(p: number): number {
  const t = Math.min(1, Math.max(0, p));
  return t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2;
}

/** The cell the cube is rolling into. */
export function targetOf(c: Cube): { x: number; y: number } {
  return c.rolling ? { x: c.x + c.dx, y: c.y + c.dy } : { x: c.x, y: c.y };
}

/** Where a cube's centre is on the ground, in cells (cell centres are at .5), shove included. */
export function centerOf(c: Cube): { x: number; y: number } {
  if (!c.rolling) return { x: c.x + 0.5 + c.kx, y: c.y + 0.5 + c.ky };
  const a = ease(c.p) * (Math.PI / 2);
  const along = 0.5 * (1 - Math.cos(a) + Math.sin(a));
  return { x: c.x + 0.5 + c.dx * along + c.kx, y: c.y + 0.5 + c.dy * along + c.ky };
}

function setPause(patch: Patch, c: Cube): void {
  const pause = drawPause(patch.rng);
  c.wait = pause.seconds;
  c.odd = pause.odd;
}

/** Starts a roll one cell in (dx, dy) when that cell is inside the patch and free. */
function tryRoll(patch: Patch, index: number, dx: number, dy: number): boolean {
  const c = patch.cubes[index] as Cube;
  const tx = c.x + dx;
  const ty = c.y + dy;
  if (tx < 0 || ty < 0 || tx >= patch.cols || ty >= patch.rows) return false;
  if (patch.occ[ty * patch.cols + tx] !== 0) return false;
  patch.occ[ty * patch.cols + tx] = index + 1;
  c.rolling = true;
  c.p = 0;
  c.dx = dx;
  c.dy = dy;
  return true;
}

/** True when the cell ahead is held by a cube that is rolling (it will be free in a moment). */
function blockedByMover(patch: Patch, c: Cube): boolean {
  const tx = c.x + c.qdx;
  const ty = c.y + c.qdy;
  if (tx < 0 || ty < 0 || tx >= patch.cols || ty >= patch.rows) return false;
  const holder = patch.occ[ty * patch.cols + tx] ?? 0;
  return holder !== 0 && (patch.cubes[holder - 1] as Cube).rolling;
}

/**
 * The next roll a knock owes, or the end of the knock (the cube settles into a pause). A cube whose way is held by a
 * cube that is itself rolling off waits a moment for it, a few times, rather than giving the knock up.
 */
function nextOwed(patch: Patch, index: number): void {
  const c = patch.cubes[index] as Cube;
  if (c.queued > 0 && tryRoll(patch, index, c.qdx, c.qdy)) {
    c.queued -= 1;
    c.knocked += 1;
    c.retries = 0;
    return;
  }
  if (c.queued > 0 && c.retries < MAX_RETRIES && blockedByMover(patch, c)) {
    c.retries += 1;
    c.wait = RETRY_KNOCK_S;
    return;
  }
  c.retries = 0;
  c.queued = 0;
  c.forced = false;
  setPause(patch, c);
}

function land(patch: Patch, index: number): void {
  const c = patch.cubes[index] as Cube;
  patch.occ[c.y * patch.cols + c.x] = 0;
  c.x += c.dx;
  c.y += c.dy;
  c.rolling = false;
  c.p = 0;
  if (c.forced) nextOwed(patch, index);
  else setPause(patch, c);
}

/** An idle cube's turn: a roll in a random direction that is free, else a short wait. */
function rollIdle(patch: Patch, index: number): void {
  const c = patch.cubes[index] as Cube;
  for (const [dx, dy] of shuffle(DIRS, patch.rng)) {
    if (tryRoll(patch, index, dx, dy)) {
      c.odd = false;
      return;
    }
  }
  c.wait = RETRY_S;
}

export interface Stepped {
  /** Something about the picture changed. */
  moved: boolean;
  /** A knock, a shove or a roll that answers one is still running: keep frames coming. */
  busy: boolean;
}

/**
 * Advances the patch by `dt` seconds. `ambient` is whether idle motion is permitted: without it a cube that is only
 * waiting or rolling on its own stands still, while a knock's rolls and shoves run on.
 */
export function stepPatch(patch: Patch, dt: number, ambient: boolean): Stepped {
  let moved = false;
  let busy = false;
  const slices = Math.max(1, Math.ceil(dt / SLICE));
  const h = dt / slices;
  if (dt <= 0) return { moved, busy: patch.cubes.some((c) => c.forced || c.kx !== 0 || c.ky !== 0) };
  for (let s = 0; s < slices; s += 1) {
    for (let i = 0; i < patch.cubes.length; i += 1) {
      const c = patch.cubes[i] as Cube;
      if (c.kx !== 0 || c.ky !== 0) {
        const k = Math.exp(-h / KICK_TAU);
        c.kx *= k;
        c.ky *= k;
        if (Math.hypot(c.kx, c.ky) < 0.002) {
          c.kx = 0;
          c.ky = 0;
        }
        moved = true;
      }
      if (!(ambient || c.forced)) continue;
      if (c.rolling) {
        c.p += h / ROLL_S;
        moved = true;
        if (c.p >= 1) land(patch, i);
      } else {
        c.wait -= h;
        if (c.wait <= 0) {
          if (c.forced) nextOwed(patch, i);
          else rollIdle(patch, i);
          moved = true;
        }
      }
    }
  }
  for (const c of patch.cubes) if (c.forced || c.kx !== 0 || c.ky !== 0) busy = true;
  return { moved, busy };
}

/** The cube nearest the point (cells), within `HOVER_RADIUS` of its centre, or -1. */
export function hoverIndex(patch: Patch, gx: number, gy: number): number {
  let best = -1;
  let bestD = HOVER_RADIUS;
  for (let i = 0; i < patch.cubes.length; i += 1) {
    const c = centerOf(patch.cubes[i] as Cube);
    const d = Math.hypot(c.x - gx, c.y - gy);
    if (d < bestD) {
      bestD = d;
      best = i;
    }
  }
  return best;
}

/**
 * Eases every cube's lean toward the hovered one (`hover`, -1 for none) and turns the hovered one to face the point.
 * True while a lean is on its way (frames wanted).
 */
export function leanPatch(patch: Patch, hover: number, gx: number, gy: number, dt: number): boolean {
  let active = false;
  const k = 1 - Math.exp(-Math.max(0, dt) / LEAN_TAU);
  for (let i = 0; i < patch.cubes.length; i += 1) {
    const c = patch.cubes[i] as Cube;
    const target = i === hover ? 1 : 0;
    if (target === 1) {
      const ctr = centerOf(c);
      const len = Math.hypot(gx - ctr.x, gy - ctr.y);
      if (len > 1e-3) {
        c.lx = (gx - ctr.x) / len;
        c.ly = (gy - ctr.y) / len;
      }
    }
    if (c.lean === target) continue;
    c.lean += (target - c.lean) * k;
    if (Math.abs(target - c.lean) < 0.01) c.lean = target;
    active = true;
  }
  return active;
}

/**
 * A knock at (gx, gy) in cells: every cube within `KNOCK_RADIUS` of it gets a shove of `CUBE_KNOCK` of a cell away from
 * the point and owes up to `CUBE_KNOCKS` rolls in that direction (the axis it is farthest from the point along), started
 * at once when it is standing and as soon as it lands when it is mid-roll. The farthest cube goes first, so it clears the
 * way for a nearer one. Returns the indexes of the cubes it knocked.
 */
export function knockPatch(patch: Patch, gx: number, gy: number): number[] {
  const hit: Array<{ i: number; d: number; ax: number; ay: number }> = [];
  for (let i = 0; i < patch.cubes.length; i += 1) {
    const ctr = centerOf(patch.cubes[i] as Cube);
    const ax = ctr.x - gx;
    const ay = ctr.y - gy;
    const d = Math.hypot(ax, ay);
    if (d <= KNOCK_RADIUS) hit.push({ i, d, ax, ay });
  }
  hit.sort((a, b) => b.d - a.d || a.i - b.i);
  for (const { i, d, ax, ay } of hit) {
    const c = patch.cubes[i] as Cube;
    // Straight under the pointer: any way will do, picked from the patch's own generator.
    const [ux, uy] = d < 1e-3 ? (DIRS[Math.floor(patch.rng() * 4)] as readonly [number, number]) : [ax / d, ay / d];
    c.kx += ux * CUBE_KNOCK;
    c.ky += uy * CUBE_KNOCK;
    c.qdx = Math.abs(ux) >= Math.abs(uy) ? Math.sign(ux) || 1 : 0;
    c.qdy = c.qdx === 0 ? Math.sign(uy) || 1 : 0;
    c.queued = CUBE_KNOCKS;
    c.forced = true;
    if (!c.rolling) nextOwed(patch, i);
  }
  return hit.map((x) => x.i);
}

// ── The picture ──────────────────────────────────────────────────────────────────────────────────────────────────────

/** A point of the patch (ground cells, height in cells) in the view, in cells: x right, y down. */
export function view(gx: number, gy: number, z: number): { x: number; y: number } {
  const x = gx * COS_Y - gy * SIN_Y;
  const y = gx * SIN_Y + gy * COS_Y;
  return { x, y: y * SIN_P - z * COS_P };
}

/** The ground point (cells) under a view point (cells) at height `z` (the cube's mid-height for the pointer). */
export function ground(vx: number, vy: number, z: number): { x: number; y: number } {
  const Y = (vy + z * COS_P) / SIN_P;
  return { x: vx * COS_Y + Y * SIN_Y, y: -vx * SIN_Y + Y * COS_Y };
}

export interface Tile {
  /** The tile's size, px. */
  w: number;
  h: number;
  /** Where the patch's ground origin falls in the tile, px. */
  ox: number;
  oy: number;
}

/** The canvas tile that holds a patch of `cols` × `rows` cells of `e` px, with room for a rolling cube's reach. */
export function patchTile(cols: number, rows: number, e: number): Tile {
  let minX = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const gx of [0, cols]) {
    for (const gy of [0, rows]) {
      for (const z of [0, REACH]) {
        const p = view(gx, gy, z);
        minX = Math.min(minX, p.x);
        maxX = Math.max(maxX, p.x);
        minY = Math.min(minY, p.y);
        maxY = Math.max(maxY, p.y);
      }
    }
  }
  return {
    w: Math.ceil((maxX - minX + 2 * PAD) * e),
    h: Math.ceil((maxY - minY + 2 * PAD) * e),
    ox: (PAD - minX) * e,
    oy: (PAD - minY) * e,
  };
}

/** Corner `i` of a cube: bit 0 along the roll, bit 1 across it, bit 2 up. */
const CORNERS = 8;
/** The twelve edges: the two corners and the two faces (axis * 2 + side) they lie between. */
export const EDGES: ReadonlyArray<readonly [number, number, number, number]> = (() => {
  const out: Array<[number, number, number, number]> = [];
  for (let a = 0; a < CORNERS; a += 1) {
    for (let axis = 0; axis < 3; axis += 1) {
      if ((a >> axis) & 1) continue;
      const b = a | (1 << axis);
      const others = [0, 1, 2].filter((k) => k !== axis);
      const [p, q] = others as [number, number];
      out.push([a, b, p * 2 + ((a >> p) & 1), q * 2 + ((a >> q) & 1)]);
    }
  }
  return out;
})();

const LEAN_RAD = (CUBE_LEAN_DEG * Math.PI) / 180;
const SIN_L = Math.sin(LEAN_RAD);

/**
 * The cube's eight corners as (ground x, ground y, height) in cells, into `out` (24 numbers): standing or part way
 * through its roll about the leading bottom edge, shoved, and leaning toward its pointer.
 */
export function cubeCorners(c: Cube, out: Float64Array): Float64Array {
  const half = 0.5;
  const a = c.rolling ? ease(c.p) * (Math.PI / 2) : 0;
  const cosA = Math.cos(a);
  const sinA = Math.sin(a);
  const dx = c.dx;
  const dy = c.dy;
  const px = -dy;
  const py = dx;
  // The pivot: the middle of the leading bottom edge.
  const pivotX = c.x + half + c.kx + dx * half;
  const pivotY = c.y + half + c.ky + dy * half;
  for (let i = 0; i < CORNERS; i += 1) {
    const su = i & 1 ? 1 : -1;
    const sv = i & 2 ? 1 : -1;
    const sz = i & 4 ? 1 : -1;
    const u0 = su * half - half;
    const z0 = sz * half + half;
    const u = u0 * cosA + z0 * sinA;
    const z = -u0 * sinA + z0 * cosA;
    out[i * 3] = pivotX + dx * u + px * sv * half;
    out[i * 3 + 1] = pivotY + dy * u + py * sv * half;
    out[i * 3 + 2] = z;
  }
  if (c.lean > 0.001) {
    const ctr = centerOf(c);
    const sinL = SIN_L * c.lean;
    const cosL = Math.cos(LEAN_RAD * c.lean);
    for (let i = 0; i < CORNERS; i += 1) {
      const rx = (out[i * 3] as number) - ctr.x;
      const ry = (out[i * 3 + 1] as number) - ctr.y;
      const z = out[i * 3 + 2] as number;
      const along = rx * c.lx + ry * c.ly;
      const across = -rx * c.ly + ry * c.lx;
      const along2 = along * cosL + z * sinL;
      out[i * 3] = ctr.x + along2 * c.lx - across * c.ly;
      out[i * 3 + 1] = ctr.y + along2 * c.ly + across * c.lx;
      out[i * 3 + 2] = -along * sinL + z * cosL;
    }
  }
  return out;
}

/** Which of the six faces (axis * 2 + side) turn toward the reader, as a bit mask, for corners from `cubeCorners`. */
export function visibleFaces(corners: Float64Array): number {
  let cx = 0;
  let cy = 0;
  let cz = 0;
  for (let i = 0; i < CORNERS; i += 1) {
    cx += (corners[i * 3] as number) / CORNERS;
    cy += (corners[i * 3 + 1] as number) / CORNERS;
    cz += (corners[i * 3 + 2] as number) / CORNERS;
  }
  let mask = 0;
  for (let axis = 0; axis < 3; axis += 1) {
    for (let side = 0; side < 2; side += 1) {
      let fx = 0;
      let fy = 0;
      let fz = 0;
      for (let i = 0; i < CORNERS; i += 1) {
        if (((i >> axis) & 1) !== side) continue;
        fx += (corners[i * 3] as number) / 4;
        fy += (corners[i * 3 + 1] as number) / 4;
        fz += (corners[i * 3 + 2] as number) / 4;
      }
      const nx = fx - cx;
      const ny = fy - cy;
      const nz = fz - cz;
      // The reader's direction in ground coordinates is (0, cosP, sinP) turned back by the yaw.
      const toward = (nx * SIN_Y + ny * COS_Y) * COS_P + nz * SIN_P;
      if (toward > 0) mask |= 1 << (axis * 2 + side);
    }
  }
  return mask;
}

/** What a patch draws on: the part of the 2D context it uses (a recording fake satisfies it in the tests). */
export interface CubeContext {
  clearRect(x: number, y: number, w: number, h: number): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  stroke(): void;
  strokeStyle: string | CanvasGradient | CanvasPattern;
  lineWidth: number;
  lineJoin?: CanvasLineJoin;
  lineCap?: CanvasLineCap;
}

const scratch = new Float64Array(CORNERS * 3);
const screen = new Float64Array(CORNERS * 2);

/**
 * Draws the patch: front edges muted, back edges in the rule colour, the hovered cube in the text ink over muted back
 * edges; `far` draws everything in the rule colour. Returns the number of edges drawn.
 */
export function drawPatch(
  g: CubeContext,
  patch: Patch,
  tile: Tile,
  e: number,
  ink: Pick<Ink, 'text' | 'muted' | 'border'>,
  hover: number,
  far: boolean,
): number {
  g.clearRect(0, 0, tile.w, tile.h);
  g.lineWidth = 1;
  g.lineJoin = 'round';
  g.lineCap = 'butt';
  // Four batches: back and front for the others, back and front for the lit one.
  const batches: Array<{ style: string; edges: number[] }> = [
    { style: ink.border, edges: [] },
    { style: far ? ink.border : ink.muted, edges: [] },
    { style: ink.muted, edges: [] },
    { style: ink.text, edges: [] },
  ];
  let count = 0;
  for (let i = 0; i < patch.cubes.length; i += 1) {
    const c = patch.cubes[i] as Cube;
    cubeCorners(c, scratch);
    for (let k = 0; k < CORNERS; k += 1) {
      const v = view(scratch[k * 3] as number, scratch[k * 3 + 1] as number, scratch[k * 3 + 2] as number);
      screen[k * 2] = tile.ox + v.x * e;
      screen[k * 2 + 1] = tile.oy + v.y * e;
    }
    const faces = visibleFaces(scratch);
    const lit = i === hover && !far;
    for (const [a, b, fa, fb] of EDGES) {
      const front = ((faces >> fa) & 1) === 1 || ((faces >> fb) & 1) === 1;
      const batch = batches[lit ? (front ? 3 : 2) : front ? 1 : 0] as { edges: number[] };
      batch.edges.push(
        screen[a * 2] as number,
        screen[a * 2 + 1] as number,
        screen[b * 2] as number,
        screen[b * 2 + 1] as number,
      );
      count += 1;
    }
  }
  for (const { style, edges } of batches) {
    if (edges.length === 0) continue;
    g.strokeStyle = style;
    g.beginPath();
    for (let i = 0; i < edges.length; i += 4) {
      g.moveTo(edges[i] as number, edges[i + 1] as number);
      g.lineTo(edges[i + 2] as number, edges[i + 3] as number);
    }
    g.stroke();
  }
  return count;
}

// ── Where the screen meets the tile ──────────────────────────────────────────────────────────────────────────────────

/** A tile's corners on the screen, top-left, top-right, bottom-right, bottom-left: x0, y0, x1, y1, x2, y2, x3, y3. */
export type Quad = readonly [number, number, number, number, number, number, number, number];

/**
 * The tile coordinates (0..1 each way) of a screen point, for a tile that is a plane seen in perspective: the inverse of
 * the projective map from the unit square onto the quad. Null when the quad is degenerate.
 */
export function invertQuad(q: Quad, x: number, y: number): { u: number; v: number } | null {
  const [x0, y0, x1, y1, x2, y2, x3, y3] = q;
  const sx = x0 - x1 + x2 - x3;
  const sy = y0 - y1 + y2 - y3;
  let a: number;
  let b: number;
  let d: number;
  let e: number;
  let g = 0;
  let h = 0;
  if (Math.abs(sx) < 1e-9 && Math.abs(sy) < 1e-9) {
    a = x1 - x0;
    b = x3 - x0;
    d = y1 - y0;
    e = y3 - y0;
  } else {
    const dx1 = x1 - x2;
    const dx2 = x3 - x2;
    const dy1 = y1 - y2;
    const dy2 = y3 - y2;
    const den = dx1 * dy2 - dx2 * dy1;
    if (Math.abs(den) < 1e-12) return null;
    g = (sx * dy2 - dx2 * sy) / den;
    h = (dx1 * sy - sx * dy1) / den;
    a = x1 - x0 + g * x1;
    b = x3 - x0 + h * x3;
    d = y1 - y0 + g * y1;
    e = y3 - y0 + h * y3;
  }
  // x (g u + h v + 1) = a u + b v + x0, and the same for y.
  const m11 = a - x * g;
  const m12 = b - x * h;
  const m21 = d - y * g;
  const m22 = e - y * h;
  const det = m11 * m22 - m12 * m21;
  if (Math.abs(det) < 1e-12) return null;
  const r1 = x - x0;
  const r2 = y - y0;
  return { u: (r1 * m22 - m12 * r2) / det, v: (m11 * r2 - m21 * r1) / det };
}

// ── The family ───────────────────────────────────────────────────────────────────────────────────────────────────────

interface Live {
  key: string;
  k: number;
  side: 'start' | 'end';
  /** Document y of the tile's top as wanted (`wanted`); the slot's own y is where it was granted (`SHIFTS_H`). */
  y: number;
  sim: Patch;
  slot: MarginSlot | null;
  plane: DrawingPlane | null;
  /** What the plane was last placed for, and what was last drawn. */
  geoKey: string;
  drawKey: string;
  offHit: (() => void) | null;
  /** The tile's corners on the screen while the patch is shown, else null. */
  quad: Quad | null;
  e: number;
  tile: Tile;
  inside: boolean;
  hover: number;
  far: boolean;
  shown: boolean;
  dirty: boolean;
  leaning: boolean;
}

let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
let offTheme: (() => void) | null = null;
let offPointer: (() => void) | null = null;
let themeDirty = false;
let seedBase = 0;
let pointer: { x: number; y: number } | null = null;
/** Patches that are granted and on the screen at the last frame: the family's need of the ambient clock. */
let wantsAmbient = false;
/** The picture the reservations are asked against: the strip's rows and the viewport's height. */
let bounds = { top: 0, bottom: 0, vpH: 0 };
const patches = new Map<string, Live>();

/** The viewport point's ground position (cells) in a patch at the cubes' mid-height, or null off the tile. */
function groundAt(p: Live, vx: number, vy: number): { x: number; y: number } | null {
  if (!p.quad) return null;
  const uv = invertQuad(p.quad, vx, vy);
  if (!uv) return null;
  const cx = (uv.u * p.tile.w - p.tile.ox) / p.e;
  const cy = (uv.v * p.tile.h - p.tile.oy) / p.e;
  return ground(cx, cy, 0.5);
}

function contains(p: Live, vx: number, vy: number): boolean {
  const g = groundAt(p, vx, vy);
  if (!g) return false;
  const m = HOVER_RADIUS;
  return g.x >= -m && g.x <= p.sim.cols + m && g.y >= -m && g.y <= p.sim.rows + m;
}

function make(c: FamilyContext, key: string, k: number, side: 'start' | 'end', y: number, e: number): Live {
  const sim = createPatch((seedBase ^ Math.imul(k + 1, 0x9e3779b1)) >>> 0);
  const live: Live = {
    key,
    k,
    side,
    y,
    sim,
    slot: null,
    plane: null,
    geoKey: '',
    drawKey: '',
    offHit: null,
    quad: null,
    e,
    tile: patchTile(sim.cols, sim.rows, e),
    inside: false,
    hover: -1,
    far: false,
    shown: false,
    dirty: true,
    leaning: false,
  };
  live.offHit = c.hit.add({
    id: `cubes:${key}`,
    cursor: 'pointer',
    contains: (vx, vy) => contains(live, vx, vy),
    onHover(inside) {
      live.inside = inside;
      if (!inside) live.hover = -1;
      c.request('pointer');
    },
    onDown(e: PointerEvent) {
      const g = contains(live, e.clientX, e.clientY) ? groundAt(live, e.clientX, e.clientY) : null;
      if (!g) return false;
      // The press is the engine's: claiming it keeps the page from seeing it, and the click that follows is not a sheet click.
      knockPatch(live.sim, g.x, g.y);
      live.dirty = true;
      c.request('physics');
      return true;
    },
  });
  return live;
}

/**
 * The rows a patch asks for, nearest its wanted row first: the wanted row, then `SHIFTS_H` up and down the sheet, kept
 * on the strip's rows (the shifts are under half the spacing, so neighbours never meet).
 */
export function candidateRows(y: number, h: number, vpH: number, top: number, bottom: number): number[] {
  const out: number[] = [];
  for (const shift of SHIFTS_H) {
    const row = Math.round(y + shift * vpH);
    if (shift !== 0 && (row < top || row + h > bottom)) continue;
    if (!out.includes(row)) out.push(row);
  }
  return out;
}

function reserve(c: FamilyContext, p: Live): void {
  p.slot?.release();
  p.slot = null;
  for (const y of candidateRows(p.y, p.tile.h, bounds.vpH, bounds.top, bounds.bottom)) {
    const base = { family: 'cubes', y, h: p.tile.h, w: p.tile.w + GAP, minW: p.tile.w, priority: PRIORITY };
    // The end side mostly; a lane that is taken gives the other one, then another row, before giving up.
    p.slot = c.margins.reserve({ ...base, side: p.side }) ?? c.margins.reserve({ ...base, side: 'either' });
    if (p.slot) return;
  }
}

function drop(p: Live): void {
  guard?.forget(p.key);
  p.offHit?.();
  p.offHit = null;
  p.slot?.release();
  p.slot = null;
  p.plane?.remove();
  p.plane = null;
  p.quad = null;
  p.geoKey = '';
  p.drawKey = '';
}

function setShown(p: Live, shown: boolean): void {
  if (p.shown === shown) return;
  p.shown = shown;
  if (p.plane) (p.plane.el as HTMLElement).style.display = shown ? '' : 'none';
  if (!shown) {
    p.quad = null;
    p.inside = false;
    p.hover = -1;
  }
}

/** Where a patch goes in the slot it was granted: `GAP` px out from the strip, flush when the lane is narrower. */
function tileRect(slot: DocRect, tile: Tile, strip: { left: number; right: number }): DocRect | null {
  if (slot.w <= 0 || slot.w < tile.w) return null;
  const left = slot.x + slot.w / 2 < (strip.left + strip.right) / 2;
  const gap = Math.min(GAP, slot.w - tile.w);
  return { x: left ? slot.x + slot.w - gap - tile.w : slot.x + gap, y: slot.y, w: tile.w, h: tile.h };
}

/** Is the tile's middle near enough to the screen to be worth a step and a draw? */
function nearScreen(f: FrameContext, rect: DocRect): boolean {
  const p = f.geometry.project(rect.x + rect.w / 2, rect.y + rect.h / 2, 0, f.cam, f.vp);
  return p.visible && p.y > -SLACK - rect.h && p.y < f.vp.h + SLACK + rect.h && p.x > -SLACK && p.x < f.vp.w + SLACK;
}

/** The patches wanted for this scroll: one every `SPACING_H` viewport heights, the one in `START_EVERY` on the start side. */
export function wanted(
  strip: { top: number; bottom: number },
  scrollY: number,
  vpH: number,
  tileH: number,
): Array<{ k: number; y: number; side: 'start' | 'end' }> {
  const step = SPACING_H * vpH;
  if (step <= 0) return [];
  const first = strip.top + 0.35 * step;
  const from = Math.max(0, Math.ceil((scrollY - vpH - tileH - first) / step));
  const to = Math.floor((scrollY + 2 * vpH - first) / step);
  const out: Array<{ k: number; y: number; side: 'start' | 'end' }> = [];
  for (let k = from; k <= to; k += 1) {
    const y = Math.round(first + k * step);
    if (y + tileH > strip.bottom) break;
    out.push({ k, y, side: k % START_EVERY === START_EVERY - 1 ? 'start' : 'end' });
  }
  const mid = scrollY + vpH / 2;
  return out.sort((a, b) => Math.abs(a.y - mid) - Math.abs(b.y - mid)).slice(0, MAX_PATCHES);
}

function build(c: FamilyContext, f: FrameContext, p: Live, rect: DocRect): void {
  if (!p.plane) {
    p.plane = c.plane({ layer: 'margin', kind: 'canvas', rect });
    // Posed in this frame already: the engine writes the matrix only from the next one (no flat flash).
    (p.plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(
      rect,
      { lift: 0, stand: 0, yaw: 0, raise: 0 },
      f.cam,
      f.vp,
    );
    (p.plane.el as HTMLElement).setAttribute('class', 'fly-plane fly-cubes');
  } else p.plane.setRect(rect);
  p.drawKey = '';
}

function cornersOf(f: FrameContext, rect: DocRect): Quad | null {
  const pts: number[] = [];
  for (const [x, y] of [
    [rect.x, rect.y],
    [rect.x + rect.w, rect.y],
    [rect.x + rect.w, rect.y + rect.h],
    [rect.x, rect.y + rect.h],
  ] as const) {
    const q = f.geometry.project(x, y, 0, f.cam, f.vp);
    if (!q.visible || !Number.isFinite(q.x + q.y)) return null;
    pts.push(q.x, q.y);
  }
  return pts as unknown as Quad;
}

function sync(f: FrameContext): boolean {
  const c = ctx;
  if (!c) return false;
  const stripW = f.strip.right - f.strip.left;
  if (f.vp.phone || stripW <= 0) {
    for (const p of patches.values()) drop(p);
    patches.clear();
    return false;
  }
  bounds = { top: f.strip.top, bottom: f.strip.bottom, vpH: f.vp.h };
  const e = Math.max(EDGE_MIN, Math.round(stripW / EDGE_SHARE));
  const tile = patchTile(CUBE_PATCH[0], CUBE_PATCH[1], e);
  const want = wanted(f.strip, f.vp.scrollY, f.vp.h, tile.h);
  const keep = new Set<string>();
  for (const w of want) {
    const key = `c${w.k}`;
    keep.add(key);
    let p = patches.get(key);
    if (p && (p.e !== e || p.y !== w.y || p.side !== w.side)) {
      // The strip or the window changed size: the patch is asked for again at its new size (its cubes carry on).
      p.e = e;
      p.tile = tile;
      p.y = w.y;
      p.side = w.side;
      p.geoKey = '';
      reserve(c, p);
    }
    if (!p) {
      p = make(c, key, w.k, w.side, w.y, e);
      patches.set(key, p);
      reserve(c, p);
    }
  }
  for (const [key, p] of patches) {
    if (!keep.has(key)) {
      drop(p);
      patches.delete(key);
    }
  }
  let keepFrames = false;
  let ambientWanted = false;
  for (const p of patches.values()) {
    const slot = p.slot;
    const rect = slot ? tileRect(slot.rect, p.tile, f.strip) : null;
    if (!rect || guard?.blocked(p.key, f, rect) || !nearScreen(f, rect)) {
      setShown(p, false);
      continue;
    }
    const geo = `${rect.x}|${rect.y}|${rect.w}|${rect.h}|${f.vp.dpr}`;
    if (!p.plane || p.geoKey !== geo) {
      build(c, f, p, rect);
      p.geoKey = geo;
    }
    setShown(p, true);
    ambientWanted = true;
    p.quad = cornersOf(f, rect);
    // Hover: the cube under the pointer while it is over the patch.
    let gx = 0;
    let gy = 0;
    let hover = -1;
    if (p.inside && pointer) {
      const g = groundAt(p, pointer.x, pointer.y);
      if (g) {
        gx = g.x;
        gy = g.y;
        hover = hoverIndex(p.sim, gx, gy);
      }
    }
    if (hover !== p.hover) {
      p.hover = hover;
      p.dirty = true;
    }
    const stepped = stepPatch(p.sim, f.dt, f.ambient);
    const leaning = leanPatch(p.sim, hover, gx, gy, f.dt);
    if (stepped.moved || leaning || p.leaning) p.dirty = true;
    p.leaning = leaning;
    if (stepped.busy || leaning) keepFrames = true;
    const far = Math.abs(rect.y + rect.h / 2 - f.cam.focusY) > FAR_H * f.vp.h;
    if (far !== p.far) {
      p.far = far;
      p.dirty = true;
    }
    const g2 = p.plane?.ctx2d;
    if (!g2) continue;
    const inkKey = `${f.ink.text}|${f.ink.muted}|${f.ink.border}|${f.vp.dpr}|${geo}`;
    if (!p.dirty && !themeDirty && p.drawKey === inkKey) continue;
    p.dirty = false;
    p.drawKey = inkKey;
    drawPatch(g2, p.sim, p.tile, p.e, f.ink, hover, p.far);
  }
  themeDirty = false;
  wantsAmbient = ambientWanted;
  return keepFrames;
}

export const family: DrawingFamily = {
  id: 'cubes',
  minTier: 2,
  // Wanted only while a patch is granted and on the screen: a page without one has nothing pending at rest.
  get ambient() {
    return wantsAmbient;
  },
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    themeDirty = false;
    wantsAmbient = true;
    pointer = null;
    seedBase = hashSeed(typeof window === 'undefined' ? '' : window.location.pathname);
    offTheme = c.on('theme', () => {
      themeDirty = true;
      c.request('layout');
    });
    offPointer = c.on('pointer', (e) => {
      pointer = { x: (e as PointerEvent).clientX, y: (e as PointerEvent).clientY };
    });
  },
  layout(f) {
    // A lane lost or never granted is asked for again whenever the picture is re-measured.
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    bounds = { top: f.strip.top, bottom: f.strip.bottom, vpH: f.vp.h };
    for (const p of patches.values()) if (!p.slot || p.slot.rect.w <= 0) reserve(c, p);
  },
  frame(f) {
    return sync(f);
  },
  unmount() {
    for (const p of patches.values()) drop(p);
    patches.clear();
    offTheme?.();
    offTheme = null;
    offPointer?.();
    offPointer = null;
    guard = null;
    ctx = null;
    pointer = null;
    wantsAmbient = false;
    bounds = { top: 0, bottom: 0, vpH: 0 };
  },
};
