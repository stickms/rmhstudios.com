/**
 * The clinic's floor plan and the walk's route through it, as data. No three.js here: the page's loop (`ClinicScene.tsx`) reads
 * the same route for its metres, the stage builds the building from it, and a test checks the plan.
 *
 * The building is a chain of PIECES (a hall, a doorway, a T-junction, a round room, an airlock, a curved corridor, a ramp).
 * Each piece is drawn in its own frame: x to the right, `f` forward, the entry on the line f = 0 and centred on x = 0. A piece
 * carries the camera's path through it as a short turtle program (straight runs and arcs), and the end of that program is where
 * the next piece's frame starts, so the plan, the walls and the camera cannot disagree. The camera follows the joined path;
 * its heading is that path's tangent, averaged over a few metres so every corner is entered and left smoothly.
 *
 * Plan, first room to last (headings are compass-like: the walk starts facing north):
 *   Lobby (N) -> doorway on its west wall, left turn through a low vestibule (W) -> Research bay (W) -> T-junction, right turn
 *   (N) -> Scan room, round (N) -> glazed airlock (N) -> Optics lab (N) -> curved corridor, right (E) -> Neural gallery (E)
 *   -> ramp down 0.6 m (E) -> Foundry (E), roller door on its east wall, right turn (S) -> Theatre, round, left arc round the
 *   ring light (E) -> Recovery (E).
 *
 * World coordinates are three's: x right, z toward the viewer, so north is -z. A heading `h` (radians, counter-clockwise from
 * above, 0 at the start) faces (-sin h, -cos h).
 */

export type V2 = readonly [number, number];
export type Cmd = { line: number } | { arc: number; r: number };
export interface Aperture {
  /** Width of the opening, in metres. */
  w: number;
  /** Height of its top, in world Y (the floor of the first level is -1.2). */
  top: number;
}
export interface Pose {
  x: number;
  z: number;
  h: number;
}

export const FLOOR = -1.2;
const DEG = Math.PI / 180;
const DOOR: Aperture = { w: 3.1, top: 1.65 };
const GATE: Aperture = { w: 2.6, top: 1.65 };

/** One piece of the building, in its own frame. */
export interface PieceDef {
  id: string;
  kind: 'hall' | 'vestibule' | 'bay' | 'junction' | 'round' | 'airlock' | 'dark' | 'curve' | 'gallery' | 'ramp' | 'bayHigh' | 'passage' | 'theatre' | 'suite';
  /** The footprint as (x, f) corners. */
  poly: readonly V2[];
  /** The camera's centre line through the piece. */
  path: readonly Cmd[];
  /** The room this piece holds (its index in `CLINIC_ROOMS`), and how far along the path the camera rests there. */
  room?: number;
  rest?: number;
  /** The opening in the entry wall. The first piece has none. */
  entry?: Aperture;
  /** World Y of the ceiling. */
  ceil: number;
  /** A ramp: the floor falls `drop` metres between path distances `from` and `to`. */
  ramp?: { from: number; to: number; drop: number };
}

const rect = (x0: number, x1: number, f0: number, f1: number): V2[] => [
  [x0, f0],
  [x1, f0],
  [x1, f1],
  [x0, f1],
];

/** A round room: a circle with flat chords cut at the given directions (angle in radians from +f toward +x) and distances from its centre. */
export function roundPoly(cx: number, cf: number, rho: number, chords: { angle: number; d: number }[], step = 14 * DEG): V2[] {
  const cuts = chords
    .map((c) => ({ ...c, beta: Math.acos(c.d / rho) }))
    .map((c) => ({ ...c, a0: c.angle - c.beta, a1: c.angle + c.beta }))
    .sort((a, b) => a.a0 - b.a0);
  const out: V2[] = [];
  const at = (a: number, r = rho): V2 => [cx + r * Math.sin(a), cf + r * Math.cos(a)];
  // Walk the angle upward from the first cut's end round to the next cut's start, and so on.
  for (let i = 0; i < cuts.length; i++) {
    const cur = cuts[i]!;
    const next = cuts[(i + 1) % cuts.length]!;
    out.push(at(cur.a0), at(cur.a1));
    const from = cur.a1;
    let to = next.a0;
    if (to <= from) to += Math.PI * 2;
    const n = Math.max(1, Math.ceil((to - from) / step));
    for (let k = 1; k < n; k++) out.push(at(from + ((to - from) * k) / n));
  }
  return out;
}

/** A sector of a ring turning right from the entry: centre line radius `r`, half-width `hw`. */
function ringPoly(r: number, hw: number, deg: number, step = 7.5): V2[] {
  const n = Math.ceil(deg / step);
  const outer: V2[] = [];
  const inner: V2[] = [];
  for (let k = 0; k <= n; k++) {
    const a = (deg * DEG * k) / n;
    outer.push([r - (r + hw) * Math.cos(a), (r + hw) * Math.sin(a)]);
    inner.push([r - (r - hw) * Math.cos(a), (r - hw) * Math.sin(a)]);
  }
  return [...outer, ...inner.reverse()];
}

const RHO_SCAN = Math.hypot(5.8, 3.0);
const RHO_THEATRE = 8;

export const PIECES_DEF: readonly PieceDef[] = [
  { id: 'lobby', kind: 'hall', poly: rect(-5, 5, 0, 15.5), path: [{ line: 9.2 }, { arc: 90, r: 2.8 }, { line: 2.2 }], room: 0, rest: 5.4, ceil: 3.4 },
  { id: 'vestibule', kind: 'vestibule', poly: rect(-2.6, 2.6, 0, 4), path: [{ line: 4 }], entry: DOOR, ceil: 2.0 },
  { id: 'research', kind: 'bay', poly: rect(-4, 4, 0, 13.2), path: [{ line: 13.2 }], room: 1, rest: 3.8, entry: DOOR, ceil: 2.1 },
  {
    id: 'junction',
    kind: 'junction',
    poly: [[-2.6, 0], [2.6, 0], [2.6, 2.2], [6.2, 2.2], [6.2, 8.2], [-4.6, 8.2], [-4.6, 2.2], [-2.6, 2.2]],
    path: [{ line: 3 }, { arc: -90, r: 2.2 }, { line: 4 }],
    entry: DOOR,
    ceil: 2.4,
  },
  {
    id: 'scan',
    kind: 'round',
    poly: roundPoly(1.4, 5.8, RHO_SCAN, [
      { angle: Math.PI, d: 5.8 },
      { angle: 0, d: 5.8 },
    ]),
    path: [{ line: 11.6 }],
    room: 2,
    rest: 2.0,
    entry: GATE,
    ceil: 2.5,
  },
  { id: 'airlock', kind: 'airlock', poly: rect(-2.9, 2.9, 0, 4), path: [{ line: 4 }], entry: GATE, ceil: 2.1 },
  { id: 'optics', kind: 'dark', poly: rect(-4, 4, 0, 13.5), path: [{ line: 13.5 }], room: 3, rest: 3.8, entry: GATE, ceil: 1.95 },
  { id: 'curve', kind: 'curve', poly: ringPoly(5, 2.6, 90), path: [{ arc: -90, r: 5 }], entry: DOOR, ceil: 2.1 },
  { id: 'neural', kind: 'gallery', poly: rect(-2.6, 2.6, 0, 18), path: [{ line: 18 }], room: 4, rest: 3.8, entry: DOOR, ceil: 2.1 },
  { id: 'ramp', kind: 'ramp', poly: rect(-2.6, 2.6, 0, 6), path: [{ line: 6 }], entry: DOOR, ceil: 2.1, ramp: { from: 0, to: 6, drop: 0.6 } },
  {
    id: 'foundry',
    kind: 'bayHigh',
    poly: rect(-4.2, 4.2, 0, 17),
    path: [{ line: 9 }, { arc: -90, r: 3 }, { line: 1.2 }],
    room: 5,
    rest: 3.8,
    entry: DOOR,
    ceil: 2.6,
  },
  { id: 'passage', kind: 'passage', poly: rect(-2.2, 2.2, 0, 6.5), path: [{ line: 6.5 }], entry: DOOR, ceil: 2.0 },
  {
    id: 'theatre',
    kind: 'theatre',
    poly: roundPoly(0, 7.2, RHO_THEATRE, [
      { angle: Math.PI, d: 7.2 },
      { angle: -Math.PI / 2, d: 7.2 },
    ]),
    path: [{ line: 4.8 }, { arc: 90, r: 4 }, { line: 3.2 }],
    room: 6,
    rest: 2.4,
    entry: DOOR,
    ceil: 2.4,
  },
  { id: 'recovery', kind: 'suite', poly: rect(-3.8, 3.8, 0, 14), path: [{ line: 5 }], room: 7, rest: 3.8, entry: DOOR, ceil: 2.3 },
];

// ---------------------------------------------------------------------------------------------------------------------
// Placing the pieces: a turtle walks every piece's path in turn.

const advance = (p: Pose, c: Cmd): Pose => {
  if ('line' in c) return { x: p.x - Math.sin(p.h) * c.line, z: p.z - Math.cos(p.h) * c.line, h: p.h };
  const h1 = p.h + c.arc * DEG;
  const sg = Math.sign(c.arc);
  return { x: p.x + c.r * sg * (Math.cos(h1) - Math.cos(p.h)), z: p.z + c.r * sg * (Math.sin(p.h) - Math.sin(h1)), h: h1 };
};
const cmdLength = (c: Cmd) => ('line' in c ? c.line : Math.abs(c.arc) * DEG * c.r);

/** The centre line of a piece in its own frame, as `(x, f)` points every `step` metres or less. */
export function localSamples(def: PieceDef, step = 0.4): { x: number; f: number }[] {
  const out: { x: number; f: number }[] = [{ x: 0, f: 0 }];
  let p: Pose = { x: 0, z: 0, h: 0 };
  for (const cmd of def.path) {
    const n = Math.max(1, Math.ceil(cmdLength(cmd) / step));
    for (let k = 1; k <= n; k++) {
      const part: Cmd = 'line' in cmd ? { line: cmd.line / n } : { arc: cmd.arc / n, r: cmd.r };
      p = advance(p, part);
      out.push({ x: p.x, f: -p.z });
    }
  }
  return out;
}

/** A point (lx, f) of a piece's frame, in the world. */
export function toWorld(pose: Pose, lx: number, f: number): [number, number] {
  const lz = -f;
  return [pose.x + lx * Math.cos(pose.h) + lz * Math.sin(pose.h), pose.z - lx * Math.sin(pose.h) + lz * Math.cos(pose.h)];
}

export interface Placed {
  def: PieceDef;
  index: number;
  /** The world pose of the piece's entry. */
  pose: Pose;
  /** Path distance (metres from the first wall) at the piece's entry and exit. */
  s0: number;
  s1: number;
  /** Floor level (metres above or below the first floor) at the entry and the exit. */
  level0: number;
  level1: number;
  /** The pose at the piece's exit, in its own frame and in the world. */
  exitLocal: Pose;
  exit: Pose;
}

interface Seg {
  s0: number;
  len: number;
  cmd: Cmd;
  from: Pose;
}

export const PIECES: Placed[] = [];
const SEGS: Seg[] = [];
{
  let pose: Pose = { x: 0, z: 0, h: 0 };
  let s = 0;
  let level = 0;
  PIECES_DEF.forEach((def, index) => {
    const start = pose;
    const s0 = s;
    let local: Pose = { x: 0, z: 0, h: 0 };
    for (const cmd of def.path) {
      const len = cmdLength(cmd);
      SEGS.push({ s0: s, len, cmd, from: composePose(start, local) });
      local = advance(local, cmd);
      s += len;
    }
    const exit = composePose(start, local);
    const level1 = level - (def.ramp?.drop ?? 0);
    PIECES.push({ def, index, pose: start, s0, s1: s, level0: level, level1, exitLocal: local, exit });
    pose = exit;
    level = level1;
  });
}

function composePose(base: Pose, local: Pose): Pose {
  const [x, z] = [base.x + local.x * Math.cos(base.h) + local.z * Math.sin(base.h), base.z - local.x * Math.sin(base.h) + local.z * Math.cos(base.h)];
  return { x, z, h: base.h + local.h };
}

export const ROUTE_LENGTH = PIECES[PIECES.length - 1]!.s1;

/** The exact pose on the centre line at path distance `s`. */
export function rawAt(s: number): Pose {
  const q = Math.min(Math.max(s, 0), ROUTE_LENGTH);
  let lo = 0;
  let hi = SEGS.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (SEGS[mid]!.s0 <= q) lo = mid;
    else hi = mid - 1;
  }
  const seg = SEGS[lo]!;
  const d = Math.min(q - seg.s0, seg.len);
  if ('line' in seg.cmd) return advance(seg.from, { line: d });
  const sg = Math.sign(seg.cmd.arc);
  return advance(seg.from, { arc: sg * (d / seg.cmd.r) / DEG, r: seg.cmd.r });
}

/** The piece that holds path distance `s`. */
export function pieceAt(s: number): Placed {
  for (const p of PIECES) if (s < p.s1) return p;
  return PIECES[PIECES.length - 1]!;
}

const smoothstep = (a: number, b: number, x: number) => {
  const k = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return k * k * (3 - 2 * k);
};

/** Floor level (metres from the first floor, negative below it) at path distance `s`. */
export function levelAt(s: number): number {
  const p = pieceAt(s);
  const r = p.def.ramp;
  if (!r) return p.level0;
  return p.level0 - r.drop * smoothstep(r.from, r.to, s - p.s0);
}

/** How far the floor has fallen at distance `f` into a piece with a ramp: the same curve the camera rides. */
export function rampDrop(def: PieceDef, f: number): number {
  const r = def.ramp;
  return r ? r.drop * smoothstep(r.from, r.to, f) : 0;
}

// The heading the camera faces is the centre line's, averaged over a window, so a corner is eased in and out.
const STEP = 0.1;
const WINDOW = 5;
const HEADINGS: number[] = [];
{
  const n = Math.ceil(ROUTE_LENGTH / STEP) + 1;
  const raw: number[] = [];
  for (let i = 0; i < n; i++) raw.push(rawAt(i * STEP).h);
  const prefix = [0];
  for (const h of raw) prefix.push(prefix[prefix.length - 1]! + h);
  const w = Math.round(WINDOW / STEP);
  for (let i = 0; i < n; i++) {
    const a = Math.max(0, i - w);
    const b = Math.min(n - 1, i + w);
    // Near the ends the window is clipped on one side; mirror it so the heading stays the path's own there.
    const k = Math.min(i - a, b - i);
    const lo = i - k;
    const hi = i + k;
    HEADINGS.push((prefix[hi + 1]! - prefix[lo]!) / (hi - lo + 1));
  }
}

export interface CameraPath {
  x: number;
  z: number;
  /** Heading, smoothed. */
  h: number;
  /** Floor level at this point (the eye rides it). */
  level: number;
}

export function pathAt(s: number): CameraPath {
  const q = Math.min(Math.max(s, 0), ROUTE_LENGTH);
  const p = rawAt(q);
  const t = q / STEP;
  const i = Math.min(Math.floor(t), HEADINGS.length - 2);
  const k = t - i;
  const smooth = HEADINGS[i]! * (1 - k) + HEADINGS[i + 1]! * k;
  // At a room's rest the camera faces exactly along the path; the averaged heading takes over within a couple of metres.
  let near = Infinity;
  for (const st of STATIONS) near = Math.min(near, Math.abs(q - st.s));
  const w = smoothstep(0.5, 3.0, near);
  const h = p.h * (1 - w) + smooth * w;
  return { x: p.x, z: p.z, h, level: levelAt(q) };
}

// ---------------------------------------------------------------------------------------------------------------------
// Stations: where the camera rests in each room, and where the room's plinth stands.

/** How far ahead of the camera's rest the plinth row stands, and the sideways offsets of the camera and plinth from the centre line. */
export const PLINTH_AHEAD = 3.8;
export const CAMERA_SIDE = 0.75;
export const PLINTH_SIDE = 1.4;
/** The side of the plinth in room `k`: 1 is the right of the walk. */
export const sideOf = (k: number) => (k % 2 === 0 ? 1 : -1);

export interface Station {
  room: number;
  /** Path distance of the camera's rest. */
  s: number;
  side: number;
  /** The centre line at the rest, and the plinth's world position and the heading it is seen at. */
  rest: Pose;
  plinth: Pose;
  level: number;
  piece: Placed;
}

export const STATIONS: Station[] = PIECES.filter((p) => p.def.room !== undefined).map((piece) => {
  const room = piece.def.room!;
  const s = piece.s0 + piece.def.rest!;
  const rest = rawAt(s);
  const side = sideOf(room);
  // The plinth row is straight ahead of the rest pose (the path may bend after it), and to the plinth's side of the line.
  const plinth: Pose = {
    x: rest.x - Math.sin(rest.h) * PLINTH_AHEAD + Math.cos(rest.h) * side * PLINTH_SIDE,
    z: rest.z - Math.cos(rest.h) * PLINTH_AHEAD - Math.sin(rest.h) * side * PLINTH_SIDE,
    h: rest.h,
  };
  return { room, s, side, rest, plinth, level: levelAt(s), piece };
});

const easeWalk = (x: number) => x + (smoothstep(0, 1, x) - x) * 0.4;

/** The path distance the walk is at (0 at the first room, one per room after): a little slower as it comes to each room. */
export function walkToS(walk: number): number {
  const last = STATIONS.length - 1;
  const w = Math.min(Math.max(walk, 0), last);
  const i = Math.min(Math.floor(w), last - 1);
  const f = easeWalk(w - i);
  const a = STATIONS[i]!.s;
  const b = STATIONS[Math.min(i + 1, last)]!.s;
  return a + (b - a) * f;
}

/** Whole metres walked from the first room's rest, counted along the route. */
export function metresAt(walk: number): number {
  return Math.round(walkToS(walk) - STATIONS[0]!.s);
}

/** Where the camera is for a walk position: on the path, to the side of the centre line that is opposite the room's plinth, and crossing over between rooms. */
export function cameraAt(walk: number): { x: number; z: number; h: number; level: number; s: number; i: number; j: number; fr: number } {
  const last = STATIONS.length - 1;
  const w = Math.min(Math.max(walk, 0), last);
  const i = Math.min(Math.floor(w), last);
  const fr = w - i;
  const j = Math.min(i + 1, last);
  const s = walkToS(w);
  const p = pathAt(s);
  const lat = (-sideOf(i) * (1 - smoothstep(0.12, 0.88, fr)) - sideOf(j) * smoothstep(0.12, 0.88, fr)) * CAMERA_SIDE;
  return { x: p.x + Math.cos(p.h) * lat, z: p.z - Math.sin(p.h) * lat, h: p.h, level: p.level, s, i, j, fr };
}

/** How far the camera's heading leans toward the plinth's side at rest: it looks at a point 2 m across the walk and 3.8 m on. */
export const LEAN = Math.atan2(2, PLINTH_AHEAD);

/**
 * Where the camera faces, as a heading: the route's, leaned toward the room's plinth at rest. The lean eases to nothing as you
 * leave a room, looks along the way through the middle (so a corner opens ahead of you) and takes up the next room's side as you
 * arrive. `pointer` is the look-around, -1 to 1 either way, worth 0.2 rad.
 */
export function yawAt(walk: number, pointer = 0): number {
  const c = cameraAt(walk);
  const lean = sideOf(c.i) * (1 - smoothstep(0, 0.5, c.fr)) + sideOf(c.j) * smoothstep(0.5, 1, c.fr);
  return c.h - lean * LEAN - pointer * 0.2;
}

// ---------------------------------------------------------------------------------------------------------------------
// What can be seen from where: the potentially visible set.

/** How far along the route a piece can still show through the doorways: past it the fog has taken it. */
export const SIGHT = 36;
/** How far into a piece the one behind it is still kept: its door frame and wall are at the edge of the view. */
const BEHIND = 2.5;

const straight = (def: PieceDef) => def.path.length === 1 && 'line' in def.path[0]!;

/**
 * The pieces that can be in view from path distance `s`, by index: the piece the camera is in, the one before it for the first
 * metres of the piece, and those ahead that a line of sight reaches through the doorways. The next piece is always in view; each
 * one beyond it only when every piece in between runs straight (a bend hides what is past it), and none past `SIGHT` metres.
 */
export function visiblePieces(s: number): number[] {
  const here = pieceAt(s);
  const out = [here.index];
  if (here.index > 0 && s - here.s0 < BEHIND) out.push(here.index - 1);
  let reach = here.s1 - s;
  for (let q = here.index + 1; q < PIECES.length && reach <= SIGHT; q++) {
    out.push(q);
    const piece = PIECES[q]!;
    if (!straight(piece.def)) break;
    reach += piece.s1 - piece.s0;
  }
  return out;
}
