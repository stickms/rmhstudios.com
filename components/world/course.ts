/**
 * The world's course and its physics, without a renderer (docs/world.md). A page is read into blocks
 * (`collect.ts`), each a rectangle in the page's own pixels, and laid flat as a track one column wide. The ball starts
 * below the last block and climbs the page to its top, so the finish is the page's opening: "↑ 2,400 px to the
 * finish". Everything here is a pure function of the page and a seed, so a course is the same every time a page is
 * opened, and the rules can be tested without WebGL.
 *
 * Units are page pixels and seconds. `y` grows down the page, as in the DOM; the ball moves toward smaller `y`.
 */
import { clamp } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';

export type BlockKind = 'heading' | 'media' | 'text' | 'link';

export interface WorldBlock {
  id: number;
  kind: BlockKind;
  /** The block's rectangle on the page, from the column's start edge and the page's top. */
  x: number;
  y: number;
  w: number;
  h: number;
  title: string;
  body: string;
  /** How many words the block holds: what rolling over it scores. */
  words: number;
  image?: string;
  href?: string;
}

export interface WorldPage {
  /** The column's width: the track's. */
  width: number;
  /** The height of the part of the page the track covers. */
  length: number;
  title: string;
  /** The site's sections, in the index's order, for the start line's ticks. */
  sections: string[];
  blocks: WorldBlock[];
}

export interface Hole {
  x: number;
  y: number;
  r: number;
}

/** A strip that throws the ball forward and up when it rolls over it. */
export interface Pad {
  kind: 'boost' | 'finale';
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  /** The forward speed the ball leaves at, at least. */
  speed: number;
  /** The upward speed it leaves with. */
  lift: number;
}

/** A zone that pushes the ball sideways while it rolls through. */
export interface Push {
  x0: number;
  x1: number;
  y0: number;
  y1: number;
  /** Sideways acceleration, px/s²; positive toward the column's end edge. */
  accel: number;
}

export interface Node {
  id: number;
  x: number;
  y: number;
}

export interface Course {
  width: number;
  start: number;
  finish: number;
  holes: Hole[];
  pads: Pad[];
  pushes: Push[];
  nodes: Node[];
  /** The heading blocks, which the ball jumps off. */
  ramps: WorldBlock[];
  /** The text the ball can collect: every block but a bare link. */
  wordBlocks: WorldBlock[];
}

export const BALL_R = 14;
export const MIN_SPEED = 220;
export const CRUISE = 420;
export const MAX_SPEED = 1500;
export const BOOST_SPEED = 900;
export const GRAVITY = 1600;
const ACCEL = 560;
const BRAKE = 900;
const STEER = 2000;
const SIDE_DAMP = 5;
const HOP = 430;
const RAMP_LIFT = 380;
/** Points per node and per jump; a word is one point. */
export const NODE_POINTS = 10;
export const JUMP_POINTS = 25;

const overlaps = (x: number, y: number, r: number, b: { x: number; y: number; w: number; h: number }) =>
  x + r > b.x && x - r < b.x + b.w && y + r > b.y && y - r < b.y + b.h;

/** A string's 32-bit hash, so one page always gets one course. */
export function seedOf(text: string): number {
  let h = 2166136261;
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
  return h >>> 0;
}

/** Lay a page out as a course. Holes keep off the run-up, the headings and the pads, and leave a lane beside them. */
export function buildCourse(page: WorldPage, seed = seedOf(page.title)): Course {
  const rand = mulberry32(seed);
  const W = Math.max(page.width, 240);
  const start = page.length + 260;
  const finish = -160;
  const ramps = page.blocks.filter((b) => b.kind === 'heading');
  const wordBlocks = page.blocks.filter((b) => b.kind !== 'link' && b.words > 0);

  const pads: Pad[] = ramps.map((b) => {
    const cx = clamp(b.x + b.w / 2, 70, W - 70);
    return { kind: 'boost', x0: cx - 60, x1: cx + 60, y0: b.y + b.h + 30, y1: b.y + b.h + 90, speed: BOOST_SPEED, lift: 520 };
  });
  pads.push({ kind: 'finale', x0: 0, x1: W, y0: 120, y1: 190, speed: BOOST_SPEED, lift: 700 });

  const pushes: Push[] = page.blocks
    .filter((b) => b.kind === 'media' && b.id % 2 === 1)
    .map((b) => ({ x0: b.x, x1: b.x + b.w, y0: b.y, y1: b.y + b.h, accel: b.x + b.w / 2 < W / 2 ? 260 : -260 }));

  const holes: Hole[] = [];
  const clear = (x: number, y: number, r: number) =>
    !ramps.some((b) => overlaps(x, y, r + 24, b)) &&
    !pads.some((p) => overlaps(x, y, r + 20, { x: p.x0, y: p.y0, w: p.x1 - p.x0, h: p.y1 - p.y0 })) &&
    !holes.some((h) => Math.hypot(h.x - x, h.y - y) < h.r + r + BALL_R * 4);
  // One try every 420px of track. A hole may break through a post's slab, never a heading (the ramps) or a pad.
  for (let y = start - 620; y > finish + 360; y -= 420) {
    for (let attempt = 0; attempt < 4; attempt++) {
      // A hole always leaves a lane at least four balls wide beside it.
      const r = Math.min(26 + rand() * 22, (W - BALL_R * 8) / 2 - 4);
      const x = r + 16 + rand() * (W - 2 * r - 32);
      const hy = y - rand() * 200;
      if (r > 12 && clear(x, hy, r)) {
        holes.push({ x, y: hy, r });
        break;
      }
    }
  }

  let nid = 0;
  const nodes: Node[] = [];
  for (const b of page.blocks) if (b.href) nodes.push({ id: nid++, x: clamp(b.x + b.w - 18, 18, W - 18), y: b.y - 34 });
  for (let y = start - 300; y > finish + 200; y -= 240) {
    const x = 30 + rand() * (W - 60);
    if (!holes.some((h) => Math.hypot(h.x - x, h.y - y) < h.r + 30)) nodes.push({ id: nid++, x, y });
  }

  return { width: W, start, finish, holes, pads, pushes, nodes, ramps, wordBlocks };
}

export interface Ball {
  x: number;
  y: number;
  /** Height above the floor. Negative while falling into a hole. */
  z: number;
  vx: number;
  /** Forward speed, toward the finish. */
  v: number;
  vz: number;
  time: number;
  state: 'rolling' | 'falling' | 'fell' | 'finished';
  nodes: Set<number>;
  read: Set<number>;
  words: number;
  jumps: number;
  rampsHit: Set<number>;
  hole?: Hole;
}

export interface Steer {
  /** -1 toward the column's start edge, 1 toward its end. */
  side: number;
  /** -1 brakes, 1 speeds up. */
  throttle: number;
  hop: boolean;
}

export type WorldEvent =
  | { kind: 'node'; id: number }
  | { kind: 'words'; block: number; words: number }
  | { kind: 'jump'; block: number }
  | { kind: 'boost'; pad: Pad }
  | { kind: 'fell'; hole: Hole }
  | { kind: 'finished' };

export function newBall(course: Course): Ball {
  return {
    x: course.width / 2,
    y: course.start,
    z: 0,
    vx: 0,
    v: CRUISE,
    vz: 0,
    time: 0,
    state: 'rolling',
    nodes: new Set(),
    read: new Set(),
    words: 0,
    jumps: 0,
    rampsHit: new Set(),
  };
}

export function points(ball: Ball): number {
  return ball.nodes.size * NODE_POINTS + ball.words + ball.jumps * JUMP_POINTS;
}

/** The most a course can score: every node, every word and every ramp. */
export function maxPoints(course: Course): number {
  return (
    course.nodes.length * NODE_POINTS +
    course.wordBlocks.reduce((n, b) => n + b.words, 0) +
    course.ramps.length * JUMP_POINTS
  );
}

/** A letter for a finished run, from the share of the course's points it took. */
export function grade(ball: Ball, course: Course): 'S' | 'A' | 'B' | 'C' {
  const share = points(ball) / Math.max(1, maxPoints(course));
  return share >= 0.6 ? 'S' : share >= 0.4 ? 'A' : share >= 0.2 ? 'B' : 'C';
}

/** Advance the ball by `dt` seconds. Mutates the ball; returns what happened. */
export function step(ball: Ball, course: Course, input: Steer, dt: number): WorldEvent[] {
  const ev: WorldEvent[] = [];
  if (ball.state === 'fell' || ball.state === 'finished') return ev;
  if (ball.state === 'falling') {
    // Down the hole, drifting to its centre.
    const h = ball.hole!;
    ball.vz -= GRAVITY * dt;
    ball.z += ball.vz * dt;
    ball.x += (h.x - ball.x) * Math.min(1, dt * 6);
    ball.y += (h.y - ball.y) * Math.min(1, dt * 6);
    if (ball.z < -260) {
      ball.state = 'fell';
      ev.push({ kind: 'fell', hole: h });
    }
    return ev;
  }
  ball.time += dt;
  const grounded = ball.z <= 0;

  // Forward: the throttle speeds up or brakes; with none, the ball settles back toward its cruise.
  if (input.throttle > 0) ball.v += ACCEL * input.throttle * dt;
  else if (input.throttle < 0) ball.v += BRAKE * input.throttle * dt;
  else ball.v += (CRUISE - ball.v) * Math.min(1, dt * 0.6);
  ball.v = clamp(ball.v, MIN_SPEED, MAX_SPEED);

  // Sideways: steering, any push zone, and damping, with a bounce off the column's edges.
  let ax = input.side * STEER * (grounded ? 1 : 0.45);
  for (const p of course.pushes) if (ball.x > p.x0 && ball.x < p.x1 && ball.y > p.y0 && ball.y < p.y1) ax += p.accel;
  ball.vx += ax * dt;
  ball.vx -= ball.vx * Math.min(1, SIDE_DAMP * dt);
  ball.x += ball.vx * dt;
  if (ball.x < BALL_R) {
    ball.x = BALL_R;
    ball.vx = Math.abs(ball.vx) * 0.4;
  } else if (ball.x > course.width - BALL_R) {
    ball.x = course.width - BALL_R;
    ball.vx = -Math.abs(ball.vx) * 0.4;
  }

  ball.y -= ball.v * dt;

  // Up and down.
  if (grounded && input.hop) ball.vz = HOP;
  if (ball.z > 0 || ball.vz > 0) {
    ball.vz -= GRAVITY * dt;
    ball.z = Math.max(0, ball.z + ball.vz * dt);
    if (ball.z === 0) ball.vz = 0;
  }

  if (ball.z <= 0) {
    for (const p of course.pads) {
      if (ball.x > p.x0 && ball.x < p.x1 && ball.y > p.y0 && ball.y < p.y1) {
        ball.v = Math.max(ball.v, p.speed);
        ball.vz = p.lift;
        ball.z = 0.01;
        ev.push({ kind: 'boost', pad: p });
        break;
      }
    }
    for (const h of course.holes) {
      if (Math.hypot(ball.x - h.x, ball.y - h.y) < h.r - BALL_R * 0.3) {
        ball.state = 'falling';
        ball.hole = h;
        ball.vz = 0;
        ball.z = -0.01;
        return ev;
      }
    }
  }

  // A heading is a ramp: rolling, or still low off a pad, the ball takes off from it, and the jump scores.
  for (const r of course.ramps) {
    if (!ball.rampsHit.has(r.id) && ball.z < 70 && overlaps(ball.x, ball.y, 0, r)) {
      ball.rampsHit.add(r.id);
      ball.jumps += 1;
      ball.vz = Math.max(ball.vz, RAMP_LIFT);
      ball.z = Math.max(ball.z, 0.01);
      ev.push({ kind: 'jump', block: r.id });
    }
  }
  for (const b of course.wordBlocks) {
    if (!ball.read.has(b.id) && overlaps(ball.x, ball.y, 0, b)) {
      ball.read.add(b.id);
      ball.words += b.words;
      ev.push({ kind: 'words', block: b.id, words: b.words });
    }
  }
  for (const n of course.nodes) {
    if (!ball.nodes.has(n.id) && Math.hypot(ball.x - n.x, ball.y - n.y) < BALL_R + 16 && ball.z < 60) {
      ball.nodes.add(n.id);
      ev.push({ kind: 'node', id: n.id });
    }
  }

  if (ball.y <= course.finish) {
    ball.state = 'finished';
    ev.push({ kind: 'finished' });
  }
  return ev;
}
