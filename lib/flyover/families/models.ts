/**
 * Wireframe models with dimensions in metres (Sprint 16, 18; REF-F33, E19): every `MODEL_STEP` viewport heights in each
 * lane, the lanes staggered by half a step so the sides alternate along the page, a line drawing of one of the things RMH Studios is made of stands on the sheet beside the strip, at
 * `MODEL_SCALE` of the size that would fill its lane, turned a quarter of a radian toward the page so it reads three-quarter
 * on. Each carries two dimension lines (its height and its width, in metres, in the page's locale).
 *
 * A model is one canvas tile in the margin layer, stood up by the engine (`pose.stand`, the sheet's slope taken out so it
 * is upright in the world) with its own little projection inside the tile: the catalogue's segments rotated by the yaw
 * and a slight look down, drawn as hairlines in the engine's ink. The parts that move are drawn from their own state:
 * a pendulum (the lamp, the headphones, a leaf) swings under gravity with damping, a knockable part (the joystick, a
 * book) tips by up to 25 degrees on a spring and comes back, the platter turns at 33 1/3 rpm on the ambient clock. A
 * pointer passing through a part pushes it, a click knocks it.
 *
 * Nothing runs at rest: a model redraws only when the picture changed (the pose, the ink, a part moving); `frame` returns
 * true only while a part moves, and `ambient` is true only while a record player is on the screen. At most `MAX_MODELS`
 * stand in the window and a model that gets no margin space draws nothing (P-7). Desktop at 1280 px and over, tier 3.
 */
import { MODEL_SCALE, MODEL_STEP } from '../constants';
import { modelAt, type Model, type ModelPart } from '../models/catalogue';
import type {
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  Ink,
  MarginSlot,
  Viewport,
} from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { firstStrongDirection } from './mark-text';

// ── Numbers ─────────────────────────────────────────────────────────────────────────────────────────────────────────

const DEG = Math.PI / 180;
/** Models need the margin's room: desktop, 1280 px and over. */
export const MIN_VIEWPORT_W = 1280;
/** At most this many stand in the window. */
export const MAX_MODELS = 3;
/** Margin priority: above the journey's lane (0), below the formulas (30) and the callouts (50). */
const PRIORITY = 25;
/**
 * The first model's base, in viewport heights below the strip's top. Each lane holds one every `MODEL_STEP`, the two
 * lanes staggered by half a step, so along the page a model stands every `MODEL_STEP / 2` on alternating sides.
 */
export const FIRST_OFFSET = 0.55;
/** The spacing along the page between one model and the next (on the other side), viewport heights. */
export const MODEL_PITCH = MODEL_STEP / 2;
/** The model's yaw toward the strip and the look down at it, rad. */
export const YAW = 25 * DEG;
export const PITCH = 12 * DEG;
/** The lane the family asks for: its widest, and the narrowest it will work with (share of the widest), px. */
const TILE_W_MAX = 340;
const TILE_W_SHARE = 0.27;
const TILE_W_MIN_SHARE = 0.4;
/** A tile is never taller than this share of the viewport's height. */
const TILE_H_MAX = 0.5;
/** Room in a tile for the dimension lines and their labels, px. */
const PAD_OUT = 36;
const PAD_IN = 10;
const PAD_TOP = 10;
const PAD_BOTTOM = 36;
/** The dimension lines stand off the model by this, px, and their end ticks reach this far each way. */
const DIM_OFFSET = 12;
const DIM_TICK = 4;
const LABEL_SIZE = 12;
/**
 * The window, in viewport heights around the scroll position, and how much wider it is for a model already standing.
 * A model is seen where the sheet has turned away from the reader: its feet from about a viewport above the top of the
 * screen to half one below it (lower down, the lane beside the strip runs past the screen's edge), so the window is
 * there and the models nearest `STAGE` (viewport heights from the top of the screen) are the ones kept.
 */
const WINDOW_ABOVE = 1.6;
const WINDOW_BELOW = 0.9;
const WINDOW_HOLD = 0.35;
export const STAGE = -0.1;
/**
 * A tile narrower than its lane: the widths tried, as shares of the lane, when the whole lane would reach past the
 * screen's edge (the sheet near the reader is seen larger). A few fixed steps, so a model changes size at most a few times
 * as it passes, never every frame.
 */
const FIT_SHARES = [1, 0.8, 0.64, 0.5] as const;
/** A model with no lane, or one that chrome stands in, asks again after this much scrolling, px. */
const RETRY_PX = 40;
/** The rows a model may stand on, in viewport heights from its place: its own, then a little up or down the page. */
const ROW_SHIFTS = [0, -0.15, 0.15, -0.3] as const;
/** A tile this far (px) off the screen redraws nothing. */
const SLACK = 120;

// ── Motion (pure) ───────────────────────────────────────────────────────────────────────────────────────────────────

export const GRAVITY = 9.8;
/** Damping of a pendulum's angular speed, 1/s. */
export const PENDULUM_DAMPING = 0.6;
/** A knockable part's spring: stiffness (1/s²), damping (1/s), the most it tips, rad. */
export const KNOCK_STIFFNESS = 120;
export const KNOCK_DAMPING = 9;
export const KNOCK_MAX = 25 * DEG;
/** A pendulum swings no further than this, rad. */
export const PENDULUM_MAX = 1.1;
/** The turntable's speed: 33 1/3 revolutions a minute, rad/s. */
export const PLATTER_RAD_S = (100 / 3 / 60) * 2 * Math.PI;
/** What a click does: the speed it gives a pendulum and a knockable part, rad/s. */
export const CLICK_SWING = 3.2;
export const CLICK_KNOCK = 8;
/**
 * A pointer passing through a part takes it toward `PASS_GAIN` of the pointer's own speed over the part's length (no
 * faster than `PASS_MAX` rad/s), by `PASS_EASE` of the way per 16 ms of contact: a brush gives a swing, a long stay inside
 * does not wind it up.
 */
export const PASS_GAIN = 0.5;
export const PASS_MAX = 6;
export const PASS_EASE = 0.35;
/** A part is at rest when its displacement and its speed (in units of its natural frequency) are both below this, rad. */
export const REST = 0.004;
const SUBSTEP = 1 / 240;
/** The longest stretch of real time one frame's physics may carry, s (a debugger, a swapped-out tab). */
export const MAX_FRAME_S = 0.5;

export interface Dyn {
  theta: number;
  omega: number;
}

/** The small-swing period of a pendulum of this length, s: `2π√(L/g)`. */
export function pendulumPeriod(length: number): number {
  return 2 * Math.PI * Math.sqrt(length / GRAVITY);
}

/**
 * Advances a pendulum by `dt` seconds (semi-implicit Euler in 1/240 s steps) and says whether it is still moving; one at
 * rest is set to exactly zero. Gravity over the length, and the damping on its speed.
 */
export function stepPendulum(d: Dyn, length: number, dt: number): boolean {
  if (dt <= 0) return d.theta !== 0 || d.omega !== 0;
  const w2 = GRAVITY / length;
  const n = Math.max(1, Math.ceil(dt / SUBSTEP));
  const h = dt / n;
  for (let i = 0; i < n; i += 1) {
    d.omega += (-w2 * Math.sin(d.theta) - PENDULUM_DAMPING * d.omega) * h;
    d.theta += d.omega * h;
    if (d.theta > PENDULUM_MAX || d.theta < -PENDULUM_MAX) {
      d.theta = d.theta > 0 ? PENDULUM_MAX : -PENDULUM_MAX;
      d.omega = 0;
    }
  }
  const e = d.theta * d.theta + (d.omega * d.omega) / w2;
  if (e < REST * REST) {
    d.theta = 0;
    d.omega = 0;
    return false;
  }
  return true;
}

/** Advances a knockable part on its spring; it never tips past `KNOCK_MAX`. Returns whether it is still moving. */
export function stepKnock(d: Dyn, dt: number): boolean {
  if (dt <= 0) return d.theta !== 0 || d.omega !== 0;
  const n = Math.max(1, Math.ceil(dt / SUBSTEP));
  const h = dt / n;
  for (let i = 0; i < n; i += 1) {
    d.omega += (-KNOCK_STIFFNESS * d.theta - KNOCK_DAMPING * d.omega) * h;
    d.theta += d.omega * h;
    if (d.theta > KNOCK_MAX || d.theta < -KNOCK_MAX) {
      d.theta = d.theta > 0 ? KNOCK_MAX : -KNOCK_MAX;
      if (d.omega * d.theta > 0) d.omega = 0;
    }
  }
  const e = d.theta * d.theta + (d.omega * d.omega) / KNOCK_STIFFNESS;
  if (e < REST * REST) {
    d.theta = 0;
    d.omega = 0;
    return false;
  }
  return true;
}

/** The angular speed a pointer moving at `vx` px/s asks of a part `lengthPx` long, rad/s (signed, bounded). */
export function pushSpeed(vx: number, lengthPx: number): number {
  if (lengthPx <= 0 || !Number.isFinite(vx)) return 0;
  return Math.max(-PASS_MAX, Math.min(PASS_MAX, (vx / lengthPx) * PASS_GAIN));
}

/** One contact of `dtMs`: the part's speed moves toward the one the pointer asks of it. */
export function pushStep(omega: number, target: number, dtMs: number): number {
  return omega + (target - omega) * Math.min(1, Math.max(0, dtMs) / 16) * PASS_EASE;
}

/** The turntable's angle on the ambient clock, rad. */
export function platterAngle(time: number): number {
  return (time * PLATTER_RAD_S) % (2 * Math.PI);
}

// ── Placement (pure) ────────────────────────────────────────────────────────────────────────────────────────────────

export interface Placement {
  /** The model's index along the page (0, 1, 2 …) and the document row its feet stand on. */
  k: number;
  y: number;
  side: 'start' | 'end';
  model: Model;
}

/** Every model whose base is in the window, nearest the stage row (`nearY`) first, at most `MAX_MODELS`. */
export function placements(
  stripTop: number,
  stripBottom: number,
  scrollY: number,
  vpH: number,
  nearY: number,
  held: ReadonlySet<number> = new Set(),
): Placement[] {
  const step = MODEL_PITCH * vpH;
  const base = stripTop + FIRST_OFFSET * vpH;
  if (!(step > 0) || stripBottom <= base) return [];
  const lo = scrollY - (WINDOW_ABOVE + WINDOW_HOLD) * vpH;
  const hi = Math.min(stripBottom, scrollY + (WINDOW_BELOW + WINDOW_HOLD) * vpH);
  const out: Placement[] = [];
  const first = Math.max(0, Math.ceil((lo - base) / step));
  for (let k = first; ; k += 1) {
    const y = base + k * step;
    if (y > hi) break;
    const inside = y >= scrollY - WINDOW_ABOVE * vpH && y <= scrollY + WINDOW_BELOW * vpH;
    if (inside || held.has(k)) out.push({ k, y, side: k % 2 === 0 ? 'start' : 'end', model: modelAt(k) });
  }
  out.sort((a, b) => Math.abs(a.y - nearY) - Math.abs(b.y - nearY));
  return out.slice(0, MAX_MODELS);
}

// ── Projection (pure) ───────────────────────────────────────────────────────────────────────────────────────────────

export interface View {
  yaw: number;
  pitch: number;
  /** Pixels per metre, and where the model's origin (x = z = 0 on the floor) lands in the tile. */
  ppm: number;
  ox: number;
  oy: number;
}

/** A point of the model on the tile, px: yawed about the vertical, looked down on, scaled. */
export function projectPoint(x: number, y: number, z: number, v: View, out: { x: number; y: number }): void {
  const cy = Math.cos(v.yaw);
  const sy = Math.sin(v.yaw);
  const zr = -x * sy + z * cy;
  out.x = v.ox + (x * cy + z * sy) * v.ppm;
  out.y = v.oy + (-y * Math.cos(v.pitch) + zr * Math.sin(v.pitch)) * v.ppm;
}

export interface Bounds {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

/** The model's box on the tile in metres (screen y downward), over the eight corners of its declared size. */
export function viewBounds(size: Model['size'], yaw: number, pitch: number): Bounds {
  const b = { minX: Infinity, maxX: -Infinity, minY: Infinity, maxY: -Infinity };
  const p = { x: 0, y: 0 };
  const v: View = { yaw, pitch, ppm: 1, ox: 0, oy: 0 };
  for (const x of [-size.w / 2, size.w / 2]) {
    for (const y of [0, size.h]) {
      for (const z of [-size.d / 2, size.d / 2]) {
        projectPoint(x, y, z, v, p);
        b.minX = Math.min(b.minX, p.x);
        b.maxX = Math.max(b.maxX, p.x);
        b.minY = Math.min(b.minY, p.y);
        b.maxY = Math.max(b.maxY, p.y);
      }
    }
  }
  return b;
}

/**
 * The scale a model is drawn at, px per metre: `MODEL_SCALE` of the size that would fill its lane, the lane being the tile
 * (less the room the dimension lines need) and no taller than `TILE_H_MAX` viewport heights.
 */
export function modelScale(model: Model, tileW: number, vpH: number): number {
  const b = viewBounds(model.size, YAW, PITCH);
  const byWidth = (tileW - PAD_OUT - PAD_IN) / (b.maxX - b.minX);
  const byHeight = (TILE_H_MAX * vpH - PAD_TOP - PAD_BOTTOM) / (b.maxY - b.minY);
  return MODEL_SCALE * Math.max(1, Math.min(byWidth, byHeight));
}

export interface TileLayout {
  w: number;
  h: number;
  view: View;
  /** Where the model's own box lies on the tile, px. */
  bounds: Bounds;
  /** True when the dimension line for the height stands on the tile's left (the lane's outer side). */
  outerLeft: boolean;
}

/** The tile for a model in a lane `tileW` px wide: its height, and the view that centres the model in what is left. */
export function layoutTile(model: Model, tileW: number, vpH: number, outerLeft: boolean): TileLayout {
  const yaw = outerLeft ? YAW : -YAW;
  const ppm = modelScale(model, tileW, vpH);
  const b = viewBounds(model.size, yaw, PITCH);
  const h = Math.ceil(PAD_TOP + (b.maxY - b.minY) * ppm + PAD_BOTTOM);
  const left = outerLeft ? PAD_OUT : PAD_IN;
  const right = tileW - (outerLeft ? PAD_IN : PAD_OUT);
  const ox = (left + right) / 2 - ((b.minX + b.maxX) / 2) * ppm;
  const oy = h - PAD_BOTTOM - b.maxY * ppm;
  const view: View = { yaw, pitch: PITCH, ppm, ox, oy };
  return {
    w: tileW,
    h,
    view,
    outerLeft,
    bounds: {
      minX: ox + b.minX * ppm,
      maxX: ox + b.maxX * ppm,
      minY: oy + b.minY * ppm,
      maxY: oy + b.maxY * ppm,
    },
  };
}

// ── Drawing (pure over a context) ───────────────────────────────────────────────────────────────────────────────────

/** The part of the 2D context the drawing uses (a recording fake satisfies it in the tests). */
export interface ModelContext {
  clearRect(x: number, y: number, w: number, h: number): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  stroke(): void;
  fillText(text: string, x: number, y: number): void;
  save(): void;
  restore(): void;
  translate(x: number, y: number): void;
  rotate(a: number): void;
  strokeStyle: string | CanvasGradient | CanvasPattern;
  fillStyle: string | CanvasGradient | CanvasPattern;
  lineWidth: number;
  font: string;
  textAlign: CanvasTextAlign;
  textBaseline?: CanvasTextBaseline;
  direction?: CanvasDirection;
}

export interface PartBox {
  id: string;
  kind: ModelPart['kind'];
  /** On the tile, px. */
  l: number;
  t: number;
  r: number;
  b: number;
}

const P0 = { x: 0, y: 0 };
const P1 = { x: 0, y: 0 };

/** Strokes `segments` (rotated by the part's state about its pivot when given) into the current path; returns the box. */
function pathSegments(
  g: ModelContext,
  segments: readonly (readonly number[])[],
  view: View,
  part: ModelPart | null,
  angle: number,
  box: PartBox | null,
): void {
  const c = Math.cos(angle);
  const s = Math.sin(angle);
  const [px, py, pz] = part ? part.pivot : [0, 0, 0];
  const spin = part?.kind === 'spin';
  const turn = (x: number, y: number, z: number, out: { x: number; y: number }): void => {
    if (!part || angle === 0) return projectPoint(x, y, z, view, out);
    const dx = x - px;
    const dy = y - py;
    if (spin) {
      const dz = z - pz;
      return projectPoint(px + dx * c + dz * s, y, pz - dx * s + dz * c, view, out);
    }
    return projectPoint(px + dx * c - dy * s, py + dx * s + dy * c, z, view, out);
  };
  for (const seg of segments) {
    turn(seg[0] as number, seg[1] as number, seg[2] as number, P0);
    turn(seg[3] as number, seg[4] as number, seg[5] as number, P1);
    g.moveTo(P0.x, P0.y);
    g.lineTo(P1.x, P1.y);
    if (box) {
      box.l = Math.min(box.l, P0.x, P1.x);
      box.r = Math.max(box.r, P0.x, P1.x);
      box.t = Math.min(box.t, P0.y, P1.y);
      box.b = Math.max(box.b, P0.y, P1.y);
    }
  }
}

/** One dimension line from a to b (tile px) with end ticks perpendicular to it, in the current stroke. */
function dimLine(g: ModelContext, ax: number, ay: number, bx: number, by: number, vertical: boolean): void {
  g.moveTo(ax, ay);
  g.lineTo(bx, by);
  const t = DIM_TICK;
  if (vertical) {
    g.moveTo(ax - t, ay);
    g.lineTo(ax + t, ay);
    g.moveTo(bx - t, by);
    g.lineTo(bx + t, by);
  } else {
    g.moveTo(ax, ay - t);
    g.lineTo(ax, ay + t);
    g.moveTo(bx, by - t);
    g.lineTo(bx, by + t);
  }
}

export interface DrawState {
  /** One entry per part of the model: a pendulum's or knockable's tilt, or the turntable's angle, rad. */
  angles: readonly number[];
}

/**
 * Draws one model on its tile: the body and the parts in `ink.text`, one pixel wide, then the two dimension lines and
 * their labels in `ink.muted`. Returns each part's box on the tile.
 */
export function drawModel(
  g: ModelContext,
  model: Model,
  state: DrawState,
  tile: TileLayout,
  ink: Pick<Ink, 'text' | 'muted' | 'mono'>,
  labels: { height: string; width: string },
): PartBox[] {
  const { view } = tile;
  g.clearRect(0, 0, tile.w, tile.h);
  g.lineWidth = 1;
  g.strokeStyle = ink.text;
  g.beginPath();
  pathSegments(g, model.segments, view, null, 0, null);
  g.stroke();
  const boxes: PartBox[] = [];
  model.parts.forEach((part, i) => {
    const box: PartBox = { id: part.id, kind: part.kind, l: Infinity, t: Infinity, r: -Infinity, b: -Infinity };
    g.beginPath();
    pathSegments(g, part.segments, view, part, state.angles[i] ?? 0, box);
    g.stroke();
    boxes.push(box);
  });
  // Dimensions: the height along the model's outer front-edge, the width along its front-bottom edge.
  const { w, h, d } = model.size;
  const outerX = tile.outerLeft ? -w / 2 : w / 2;
  // The corner standing farthest out on the screen: the back one on the side the model turns away from.
  const hz = (tile.outerLeft ? -1 : 1) * Math.sign(Math.sin(view.yaw)) * (d / 2);
  projectPoint(outerX, 0, hz, view, P0);
  projectPoint(outerX, h, hz, view, P1);
  const dx = tile.outerLeft
    ? Math.min(P0.x, P1.x, tile.bounds.minX) - DIM_OFFSET
    : Math.max(P0.x, P1.x, tile.bounds.maxX) + DIM_OFFSET;
  g.strokeStyle = ink.muted;
  g.beginPath();
  dimLine(g, dx, P0.y, dx, P1.y, true);
  const fz = d / 2;
  projectPoint(-w / 2, 0, fz, view, P0);
  projectPoint(w / 2, 0, fz, view, P1);
  const dy = Math.max(P0.y, P1.y, tile.bounds.maxY) + DIM_OFFSET;
  const slope = P1.y - P0.y;
  dimLine(g, P0.x, dy, P1.x, dy + slope, false);
  g.stroke();
  g.fillStyle = ink.muted;
  g.font = `400 ${LABEL_SIZE}px ${ink.mono}`;
  g.textAlign = 'center';
  g.textBaseline = 'alphabetic';
  g.direction = firstStrongDirection(labels.width);
  g.fillText(labels.width, (P0.x + P1.x) / 2, dy + slope / 2 + DIM_TICK + LABEL_SIZE);
  g.direction = firstStrongDirection(labels.height);
  g.save();
  g.translate(dx + (tile.outerLeft ? -DIM_TICK - 4 : DIM_TICK + LABEL_SIZE), (P0.y + P1.y) / 2);
  g.rotate(-Math.PI / 2);
  g.fillText(labels.height, 0, 0);
  g.restore();
  return boxes;
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Inst {
  key: string;
  k: number;
  model: Model;
  /** The lane the model asks for first (its place along the page), and the one it stands in now. */
  home: 'start' | 'end';
  side: 'start' | 'end';
  /** The row its place along the page names, and the document row its feet stand on (that row, or one near it). */
  at: number;
  y: number;
  slot: MarginSlot | null;
  /** The scroll position at which it last asked for a lane (a lane refused, or chrome in it, is asked again later). */
  triedAt: number;
  plane: DrawingPlane | null;
  tile: TileLayout | null;
  /** The parts' state: tilt (pendulum, knockable) or angle (spin). */
  dyn: Dyn[];
  moving: boolean[];
  boxes: PartBox[];
  /** Where the tile's corners are on the screen (top-left, top-right, bottom-left, bottom-right), viewport px. */
  quad: number[];
  /** Each part's box on the screen, viewport px. */
  screen: Array<{ l: number; t: number; r: number; b: number }>;
  geoKey: string;
  poseKey: string;
  drawKey: string;
  opacityKey: string;
  hidden: boolean;
  /** The lane on the other side was tried because chrome stood in this one (until the next ask). */
  flipped: boolean;
  /** Drawn on the screen at this frame (a hit region answers only then). */
  shown: boolean;
  offHit: (() => void) | null;
}

type Probe = HTMLElement & { flyParts?: unknown; flyDraw?: { count: number; ms: number; last: number } };

let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
let offs: Array<() => void> = [];
let themeDirty = false;
let spinShown = false;
let last: { x: number; y: number; t: number } | null = null;
/** The `now` of the last frame that moved a part, ms; null while every part is at rest. */
let physicsAt: number | null = null;
const insts = new Map<string, Inst>();

const upright = (angle: number): number => Math.min(Math.PI / 2, Math.max(0, Math.PI / 2 - angle));
const nowMs = (): number => (typeof performance === 'undefined' ? Date.now() : performance.now());

function newInst(k: number, y: number, side: 'start' | 'end', model: Model, scrollY: number): Inst {
  return {
    key: `m${k}`,
    k,
    model,
    home: side,
    side,
    at: y,
    y,
    slot: null,
    triedAt: scrollY,
    plane: null,
    tile: null,
    dyn: model.parts.map(() => ({ theta: 0, omega: 0 })),
    moving: model.parts.map(() => false),
    boxes: [],
    quad: [0, 0, 0, 0, 0, 0, 0, 0],
    screen: [],
    geoKey: '',
    poseKey: '',
    drawKey: '',
    opacityKey: '',
    hidden: false,
    flipped: false,
    shown: false,
    offHit: null,
  };
}

function requestWidth(vp: Viewport): number {
  return Math.min(TILE_W_MAX, Math.round(vp.w * TILE_W_SHARE));
}

/**
 * Asks the margin for the lane the model stands in: as wide as the family likes, as tall as that makes the model. Its
 * own side first, then whichever side has room (the margin's other families take the lane nearest the strip first), unless
 * `only` names the side (the other lane, tried because chrome stood in this one).
 */
function reserve(c: FamilyContext, m: Inst, vp: Viewport, only: 'start' | 'end' | null = null): void {
  m.slot?.release();
  m.slot = null;
  m.triedAt = vp.scrollY;
  const w = requestWidth(vp);
  const tall = layoutTile(m.model, w, vp.h, true).h;
  // Its own row first, then a little up or down the page (a row taken by a graph or a formula leaves the next one free).
  for (const shift of ROW_SHIFTS) {
    const y = m.at + shift * vp.h;
    const ask = {
      family: 'models',
      y: y - tall,
      h: tall,
      w,
      minW: Math.round(w * TILE_W_MIN_SHARE),
      priority: PRIORITY,
    };
    m.slot =
      c.margins.reserve({ ...ask, side: only ?? m.home }) ??
      (only ? null : c.margins.reserve({ ...ask, side: 'either' }));
    if (m.slot) {
      m.side = m.slot.side;
      m.y = y;
      return;
    }
  }
}

function drop(m: Inst): void {
  forgetGuard(m);
  m.offHit?.();
  m.offHit = null;
  m.slot?.release();
  m.plane?.remove();
  m.slot = null;
  m.plane = null;
  m.tile = null;
  m.shown = false;
  m.geoKey = '';
  m.poseKey = '';
  m.drawKey = '';
  m.screen = [];
  m.boxes = [];
}

function setHidden(m: Inst, hidden: boolean): void {
  m.shown = false;
  if (m.hidden === hidden) return;
  m.hidden = hidden;
  if (m.plane) (m.plane.el as HTMLElement).style.display = hidden ? 'none' : '';
}

/** Bilinear map of a tile-local point onto the screen quad. */
function toScreen(m: Inst, lx: number, ly: number, out: { x: number; y: number }): void {
  const tile = m.tile as TileLayout;
  const u = lx / tile.w;
  const v = ly / tile.h;
  const q = m.quad;
  out.x =
    (1 - u) * (1 - v) * (q[0] as number) +
    u * (1 - v) * (q[2] as number) +
    (1 - u) * v * (q[4] as number) +
    u * v * (q[6] as number);
  out.y =
    (1 - u) * (1 - v) * (q[1] as number) +
    u * (1 - v) * (q[3] as number) +
    (1 - u) * v * (q[5] as number) +
    u * v * (q[7] as number);
}

const HIT_PAD = 10;

/** Where the tile's corners land on the screen (viewport px) at the pose it would have, into `m.quad`. */
function mapQuad(f: FrameContext, m: Inst, rect: DocRect, stand: number): void {
  const yBase = rect.y + rect.h;
  const cs = Math.cos(stand);
  const sn = Math.sin(stand);
  let i = 0;
  for (const up of [rect.h, 0]) {
    for (const lx of [0, rect.w]) {
      const p = f.geometry.project(rect.x + lx, yBase - up * cs, up * sn, f.cam, f.vp);
      m.quad[i] = p.x;
      m.quad[i + 1] = p.y;
      i += 2;
    }
  }
}

/** Each part's box onto the screen, from the quad and the boxes the drawing reported. */
function mapParts(m: Inst): void {
  const p = { x: 0, y: 0 };
  m.screen.length = 0;
  for (const box of m.boxes) {
    let l = Infinity;
    let t = Infinity;
    let rr = -Infinity;
    let b = -Infinity;
    if (Number.isFinite(box.l + box.t + box.r + box.b)) {
      for (const [x, y] of [
        [box.l, box.t],
        [box.r, box.t],
        [box.l, box.b],
        [box.r, box.b],
      ] as const) {
        toScreen(m, x, y, p);
        l = Math.min(l, p.x);
        rr = Math.max(rr, p.x);
        t = Math.min(t, p.y);
        b = Math.max(b, p.y);
      }
    }
    m.screen.push({ l: l - HIT_PAD, t: t - HIT_PAD, r: rr + HIT_PAD, b: b + HIT_PAD });
  }
}

function partAt(m: Inst, x: number, y: number): number {
  if (!m.shown) return -1;
  for (let i = 0; i < m.model.parts.length; i += 1) {
    const part = m.model.parts[i] as ModelPart;
    if (part.kind === 'spin') continue;
    const s = m.screen[i];
    if (s && x >= s.l && x <= s.r && y >= s.t && y <= s.b) return i;
  }
  return -1;
}

function addHit(c: FamilyContext, m: Inst): void {
  if (m.offHit || !m.model.parts.some((p) => p.kind !== 'spin')) return;
  m.offHit = c.hit.add({
    id: `models-${m.key}`,
    cursor: 'pointer',
    contains: (x, y) => partAt(m, x, y) >= 0,
    onDown(e) {
      const i = partAt(m, e.clientX, e.clientY);
      if (i < 0) return false;
      const part = m.model.parts[i] as ModelPart;
      const s = m.screen[i] as { l: number; r: number };
      // A click pushes the part away from the side it was struck on.
      const dir = e.clientX >= (s.l + s.r) / 2 ? -1 : 1;
      const d = m.dyn[i] as Dyn;
      d.omega += dir * (part.kind === 'knock' ? CLICK_KNOCK : CLICK_SWING);
      m.moving[i] = true;
      ctx?.request('physics');
      return true;
    },
  });
}

/** A pointer passing through a part pushes it by the pointer's own speed (a fine pointer only). */
function onPointer(e: PointerEvent | MouseEvent): void {
  const c = ctx;
  if (!c) return;
  const p = e as PointerEvent;
  const t = typeof p.timeStamp === 'number' ? p.timeStamp : nowMs();
  const prev = last;
  last = { x: p.clientX, y: p.clientY, t };
  if (p.pointerType === 'touch' || !prev) return;
  const dt = t - prev.t;
  if (dt <= 0 || dt > 120) return;
  const vx = ((p.clientX - prev.x) / dt) * 1000;
  for (const m of insts.values()) {
    if (!m.shown) continue;
    const i = partAt(m, p.clientX, p.clientY);
    if (i < 0) continue;
    const part = m.model.parts[i] as ModelPart;
    const lengthPx = part.length * (m.tile?.view.ppm ?? 100) * 1.2;
    const target = pushSpeed(vx, lengthPx);
    if (target === 0) continue;
    const d = m.dyn[i] as Dyn;
    d.omega = pushStep(d.omega, target, dt);
    m.moving[i] = true;
    c.request('physics');
  }
}

function build(c: FamilyContext, f: FrameContext, m: Inst, rect: DocRect): void {
  if (!m.plane) {
    m.plane = c.plane({ layer: 'margin', kind: 'canvas', rect });
    const el = m.plane.el as Probe;
    el.setAttribute('class', 'fly-plane fly-md');
    el.setAttribute('data-fly-model', m.model.id);
    const name = c.labels[`models-${m.model.id}`];
    if (name) el.setAttribute('data-fly-name', name);
    // Posed in this frame already: the engine writes the matrix only from the next one (no flat flash).
    el.style.opacity = '0';
    el.style.transform = f.geometry.planeMatrix(rect, { lift: 0, stand: 0, yaw: 0, raise: 0 }, f.cam, f.vp);
  } else m.plane.setRect(rect);
  m.drawKey = '';
  m.poseKey = '';
  m.opacityKey = '';
  addHit(c, m);
}

function onScreen(m: Inst, f: FrameContext): boolean {
  const q = m.quad;
  const l = Math.min(q[0] as number, q[2] as number, q[4] as number, q[6] as number);
  const r = Math.max(q[0] as number, q[2] as number, q[4] as number, q[6] as number);
  const t = Math.min(q[1] as number, q[3] as number, q[5] as number, q[7] as number);
  const b = Math.max(q[1] as number, q[3] as number, q[5] as number, q[7] as number);
  return Number.isFinite(l + r + t + b) && r > -SLACK && l < f.vp.w + SLACK && b > -SLACK && t < f.vp.h + SLACK;
}

/**
 * The parts for one frame of `dt` seconds: pendulums and knockables move under their own physics (also while the model
 * is hidden, so a swing still dies away), the platter turns on the ambient clock. True while a part moves.
 */
function stepParts(f: FrameContext, m: Inst, dt: number): boolean {
  let moving = false;
  m.model.parts.forEach((part, i) => {
    const d = m.dyn[i] as Dyn;
    if (part.kind === 'spin') {
      d.theta = platterAngle(f.time);
      return;
    }
    if (m.moving[i]) {
      m.moving[i] = part.kind === 'knock' ? stepKnock(d, dt) : stepPendulum(d, part.length, dt);
      if (m.moving[i]) moving = true;
    }
  });
  return moving;
}

/** The quad's horizontal reach on the screen, viewport px. */
function quadSpan(q: readonly number[]): { l: number; r: number } {
  return {
    l: Math.min(q[0] as number, q[2] as number, q[4] as number, q[6] as number),
    r: Math.max(q[0] as number, q[2] as number, q[4] as number, q[6] as number),
  };
}

/** The narrowest tile a model is drawn on, px: narrower, its dimension labels would crowd it. */
const MIN_TILE_W = 130;

interface Fit {
  tile: TileLayout;
  rect: DocRect;
  outerLeft: boolean;
}

/**
 * The widest of a few tile widths (`FIT_SHARES` of the lane) whose picture stays on the screen and whose feet meet no chrome
 * as the eye sees it; the tile hugs the strip's side of the lane. Null when none does.
 */
function fit(f: FrameContext, m: Inst, slot: MarginSlot, stand: number): Fit | null {
  const outerLeft = (slot.side === 'start') !== f.vp.rtl;
  for (const share of FIT_SHARES) {
    const w = Math.round(slot.rect.w * share);
    if (w < MIN_TILE_W && share !== 1) break;
    const tile = layoutTile(m.model, w, f.vp.h, outerLeft);
    const rect = { x: outerLeft ? slot.rect.x + slot.rect.w - w : slot.rect.x, y: m.y - tile.h, w, h: tile.h };
    mapQuad(f, m, rect, stand);
    const span = quadSpan(m.quad);
    if (Number.isFinite(span.l + span.r) && (span.l < 0 || span.r > f.vp.w)) continue;
    // The feet's row is what the guard looks at.
    if (guard?.blocked(`${m.key}:${share}`, f, { x: rect.x, y: m.y - 12, w, h: 12 })) continue;
    return { tile, rect, outerLeft };
  }
  return null;
}

function forgetGuard(m: Inst): void {
  for (const share of FIT_SHARES) guard?.forget(`${m.key}:${share}`);
}

/** One model for one frame: its slot, its tile, its pose, its parts' motion, its drawing. Returns true while a part moves. */
function drawInst(c: FamilyContext, f: FrameContext, m: Inst, dt: number): boolean {
  const rise = f.cam.rise;
  const full = upright(f.geometry.ribbonAt(m.y, f.cam, f.vp).angle);
  const stand = full * rise;
  // The lane, and what stands in it: chrome as the eye sees it (the sidebar, the margin column) or the screen's edge turns a
  // model to the lane on the other side; failing that it waits, and asks again once the page has scrolled on.
  let fitted: Fit | null = null;
  for (let pass = 0; pass < 2 && !fitted; pass += 1) {
    const slot = m.slot;
    if (!slot || slot.rect.w <= 0) break;
    fitted = fit(f, m, slot, stand);
    if (fitted || m.flipped) break;
    m.flipped = true;
    forgetGuard(m);
    // This model asks for the other lane first from now on (at 1280 px the sidebar stands in the start lane's far field).
    m.home = m.side === 'start' ? 'end' : 'start';
    reserve(c, m, f.vp, m.home);
  }
  if (!fitted) {
    setHidden(m, true);
    return stepParts(f, m, dt);
  }
  // `fit` left the chosen tile's corners in `m.quad`.
  const { tile, rect, outerLeft } = fitted;
  const geo = `${rect.x}|${rect.y}|${rect.w}|${rect.h}|${outerLeft}|${f.vp.dpr}|${f.vp.h}`;
  if (!m.plane || m.geoKey !== geo) {
    m.tile = tile;
    build(c, f, m, rect);
    m.geoKey = geo;
  }
  setHidden(m, false);
  const plane = m.plane as DrawingPlane;
  const el = plane.el as Probe;
  const poseKey = stand.toFixed(4);
  if (poseKey !== m.poseKey) {
    m.poseKey = poseKey;
    plane.setPose({ stand, lift: 0 });
  }
  const opacity = Math.min(1, Math.max(0, (rise - 0.3) / 0.4));
  const opacityKey = opacity.toFixed(3);
  if (opacityKey !== m.opacityKey) {
    m.opacityKey = opacityKey;
    el.style.opacity = opacity === 1 ? '' : opacityKey;
  }
  m.shown = onScreen(m, f) && opacity > 0;
  mapParts(m);

  const moving = stepParts(f, m, dt);
  const angles = m.dyn.map((d) => d.theta);

  if (!m.shown) return moving;
  const g = plane.ctx2d;
  if (!g) return moving;
  const key = `${angles.map((a) => a.toFixed(3)).join(',')}|${f.ink.text}|${f.ink.muted}|${geo}`;
  if (m.drawKey === key && !themeDirty) return moving;
  m.drawKey = key;
  const t0 = nowMs();
  m.boxes = drawModel(g, m.model, { angles }, m.tile as TileLayout, f.ink, {
    height: c.format.number(m.model.size.h, 'meter'),
    width: c.format.number(m.model.size.w, 'meter'),
  });
  mapParts(m);
  const used = nowMs() - t0;
  const probe = el.flyDraw ?? (el.flyDraw = { count: 0, ms: 0, last: 0 });
  probe.count += 1;
  probe.ms += used;
  probe.last = used;
  el.flyParts = m.screen;
  return moving;
}

function sync(c: FamilyContext, f: FrameContext): boolean {
  if (f.vp.phone || f.vp.w < MIN_VIEWPORT_W || f.tier < 3) {
    for (const m of insts.values()) drop(m);
    insts.clear();
    spinShown = false;
    physicsAt = null;
    return false;
  }
  const held = new Set<number>();
  for (const m of insts.values()) held.add(m.k);
  const stage = f.vp.scrollY + STAGE * f.vp.h;
  const want = placements(f.strip.top, f.strip.bottom, f.vp.scrollY, f.vp.h, stage, held);
  const keep = new Set<string>();
  for (const p of want) {
    const key = `m${p.k}`;
    keep.add(key);
    if (!insts.has(key)) {
      const m = newInst(p.k, p.y, p.side, p.model, f.vp.scrollY);
      insts.set(key, m);
      reserve(c, m, f.vp);
    } else {
      const m = insts.get(key) as Inst;
      if (m.at !== p.y) {
        m.at = p.y;
        m.y = p.y;
        m.flipped = false;
        reserve(c, m, f.vp);
      } else if ((!m.slot || m.slot.rect.w <= 0 || m.hidden) && Math.abs(f.vp.scrollY - m.triedAt) >= RETRY_PX) {
        // A lane refused, lost to a higher priority, or with chrome in it: the page has moved on, so ask again.
        m.flipped = false;
        forgetGuard(m);
        reserve(c, m, f.vp);
      }
    }
  }
  for (const [k, m] of insts) {
    if (!keep.has(k)) {
      drop(m);
      insts.delete(k);
    }
  }
  const dt = physicsDt(f);
  let moving = false;
  let spin = false;
  for (const m of insts.values()) {
    if (drawInst(c, f, m, dt)) moving = true;
    if (m.shown && m.model.parts.some((p) => p.kind === 'spin')) spin = true;
  }
  spinShown = spin;
  themeDirty = false;
  physicsAt = moving ? f.now : null;
  return moving;
}

/**
 * The real time the parts move by this frame, s. The engine's `dt` is clamped to `DT_MAX` (1/30 s) for the drawing
 * families, which on a box drawing fewer frames than that would run the swing in slow motion; so while a part moves the
 * family keeps its own clock from `FrameContext.now`, and only a stall longer than `MAX_FRAME_S` is lost (22's run does
 * the same). The physics steps in 1/240 s sub-steps whatever this is. A motion that has just begun takes the engine's
 * `dt` (the time since the last frame, which may be long before the push).
 */
export function physicsDt(f: Pick<FrameContext, 'now' | 'dt'>, since: number | null = physicsAt): number {
  if (since === null || !Number.isFinite(f.now)) return Math.max(0, f.dt);
  return Math.min(MAX_FRAME_S, Math.max(0, (f.now - since) / 1000));
}

export const family: DrawingFamily = {
  id: 'models',
  minTier: 3,
  /** The turntable needs the ambient clock only while a record player is drawn: a page without one idles. */
  get ambient(): boolean {
    return spinShown;
  },
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    themeDirty = false;
    spinShown = false;
    last = null;
    physicsAt = null;
    offs = [
      c.on('theme', () => {
        themeDirty = true;
        c.request('layout');
      }),
      c.on('pointer', onPointer),
    ];
  },
  layout(f) {
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    // A slot lost or never granted is asked for again whenever the picture is re-measured.
    for (const m of insts.values()) if (!m.slot || m.slot.rect.w <= 0) reserve(c, m, f.vp);
  },
  frame(f) {
    const c = ctx;
    if (!c) return false;
    return sync(c, f);
  },
  unmount() {
    for (const off of offs) off();
    offs = [];
    for (const m of insts.values()) drop(m);
    insts.clear();
    guard = null;
    ctx = null;
    spinShown = false;
    last = null;
    physicsAt = null;
  },
};

/** Test hook: the models the family holds. */
export function __insts(): ReadonlyMap<
  string,
  Pick<Inst, 'k' | 'model' | 'dyn' | 'shown' | 'hidden' | 'boxes' | 'screen'>
> {
  return insts;
}
