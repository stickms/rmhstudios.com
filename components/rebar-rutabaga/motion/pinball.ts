/**
 * The Status page's pinball, played ahead of time so the compositor can show it.
 *
 * Nobody plays this machine: the pearl launches itself and the flippers fire whenever it falls to them, so every
 * frame follows from the one before. The page used to work each frame out on the main thread and write the pearl's
 * place, the flippers, the bumpers' flash and the score into the DOM, which cost a main frame every frame (measured
 * at 1280px: 150 to 160 ms of main thread a second at rest). Here the same physics runs a segment at a time, in
 * advance, and `pinballKeyframes` turns the segment into transform keyframes, which run on the compositor; the page
 * only plays the next segment as the last one ends.
 */
import { rng } from '@/lib/rebar-rutabaga/organic';

export const PIN_W = 1000;
export const PIN_H = 640;
export const PEARL_R = 17;
/** Where the pearl rests in the still composition: in the crook of the left flipper. */
export const PIN_REST = { x: 380, y: 545 } as const;
/** How long a flipper stays up, and how long a bumper stays lit after a hit, in seconds. */
const FLIP_HOLD = 0.16;
const HIT_HOLD = 0.14;
/** The bumper's swell to its lit size and back, as the CSS transition it replaces (90ms ease-out). */
const HIT_EASE = 0.09;

export interface PinBumper {
  x: number;
  y: number;
  r: number;
}

/** The machine as it stands between segments. */
export interface PinState {
  x: number;
  y: number;
  vx: number;
  vy: number;
  points: number;
  launched: boolean;
  /** When the flippers last fired, on the machine's clock; -1 when they are down. */
  flipAt: number;
  up: { l: boolean; r: boolean };
  clock: number;
  rand: () => number;
}

export const pinStart = (seed = 77): PinState => ({
  x: PIN_REST.x,
  y: PIN_REST.y,
  vx: 0,
  vy: 0,
  points: 0,
  launched: false,
  flipAt: -1,
  up: { l: false, r: false },
  clock: 0,
  rand: rng(seed),
});

/** One played stretch: the pearl at every frame, and when each flipper, bumper and the score changed (seconds in). */
export interface PinSegment {
  dur: number;
  fps: number;
  /** x, y for frames 0..n (frame 0 is where the segment starts). */
  xy: number[];
  flips: { l: [number, boolean][]; r: [number, boolean][] };
  /** Per bumper, the spans it is lit, merged where they overlap. */
  lit: [number, number][][];
  score: [number, number][];
  /** Each flipper's position and the score as the segment begins. */
  from: { l: boolean; r: boolean; points: number };
}

/**
 * Play `dur` seconds at `fps` frames a second, moving `st` on. The physics is the page's frame loop as it was: gravity,
 * the walls, a bounce off each bumper that never slows the pearl below a lively speed, and the flippers sending it
 * back up, in steps of at most 1/240 s so a fast pearl cannot pass through a bumper.
 */
export function playPinball(st: PinState, bumpers: readonly PinBumper[], dur: number, fps = 60): PinSegment {
  const n = Math.round(dur * fps);
  const dt = 1 / fps;
  const seg: PinSegment = {
    dur,
    fps,
    xy: [st.x, st.y],
    flips: { l: [], r: [] },
    lit: bumpers.map(() => []),
    score: [],
    from: { l: st.up.l, r: st.up.r, points: st.points },
  };
  const t0 = st.clock;
  const set = (side: 'l' | 'r', on: boolean, at: number) => {
    if (st.up[side] === on) return;
    st.up[side] = on;
    seg.flips[side].push([at, on]);
  };
  for (let f = 1; f <= n; f++) {
    st.clock += dt;
    const s = st.clock;
    const at = s - t0;
    const before = st.points;
    if (!st.launched) {
      st.launched = true;
      st.vx = 260;
      st.vy = -980;
    }
    const steps = Math.max(1, Math.ceil(dt / (1 / 240)));
    const h = dt / steps;
    for (let k = 0; k < steps; k++) {
      st.vy += 900 * h;
      st.x += st.vx * h;
      st.y += st.vy * h;
      if (st.x < 60 + PEARL_R) {
        st.x = 60 + PEARL_R;
        st.vx = Math.abs(st.vx) * 0.9;
      } else if (st.x > PIN_W - 60 - PEARL_R) {
        st.x = PIN_W - 60 - PEARL_R;
        st.vx = -Math.abs(st.vx) * 0.9;
      }
      if (st.y < 40 + PEARL_R) {
        st.y = 40 + PEARL_R;
        st.vy = Math.abs(st.vy) * 0.85;
      }
      bumpers.forEach((b, i) => {
        const dx = st.x - b.x;
        const dy = st.y - b.y;
        const d = Math.hypot(dx, dy);
        const min = b.r * 0.92 + PEARL_R;
        if (d < min && d > 0) {
          const nx = dx / d;
          const ny = dy / d;
          const dot = st.vx * nx + st.vy * ny;
          if (dot < 0) {
            st.vx -= 2 * dot * nx;
            st.vy -= 2 * dot * ny;
            const sp = Math.hypot(st.vx, st.vy);
            const want = Math.max(sp, 620 + st.rand() * 260);
            st.vx = (st.vx / sp) * want;
            st.vy = (st.vy / sp) * want;
          }
          st.x = b.x + nx * min;
          st.y = b.y + ny * min;
          st.points += 100 + i * 25;
          const spans = seg.lit[i]!;
          const last = spans[spans.length - 1];
          if (last && at <= last[1] + HIT_EASE) last[1] = Math.max(last[1], at + HIT_HOLD);
          else spans.push([at, at + HIT_HOLD]);
        }
      });
      if (st.y > 560 && st.vy > 0) {
        st.vy = -(820 + st.rand() * 360);
        st.vx = (st.rand() * 2 - 1) * 380 + (st.x < PIN_W / 2 ? 120 : -120);
        st.flipAt = s;
        st.points += 10;
        set(st.x < PIN_W / 2 ? 'l' : 'r', true, at);
      }
    }
    if (st.flipAt >= 0 && s - st.flipAt > FLIP_HOLD) {
      set('l', false, at);
      set('r', false, at);
      st.flipAt = -1;
    }
    if (st.points !== before) seg.score.push([at, st.points]);
    seg.xy.push(st.x, st.y);
  }
  return seg;
}

type Frames = Keyframe[];

/** Keyframes holding `values[0]` and changing at once to each later value at its time. */
function stepped<T>(dur: number, first: T, changes: readonly [number, T][], css: (v: T) => Keyframe): Frames {
  const out: Frames = [{ ...css(first), offset: 0 }];
  let prev = first;
  for (const [t, v] of changes) {
    const o = Math.min(1, Math.max(0, t / dur));
    out.push({ ...css(prev), offset: Math.max(out[out.length - 1]!.offset as number, o - 1e-4) }, { ...css(v), offset: o });
    prev = v;
  }
  out.push({ ...css(prev), offset: 1 });
  return out;
}

export const FLIP_DEG = { l: { down: 24, up: -22 }, r: { down: -24, up: 22 } } as const;
export const PEARL_BOX = 50;

/** The pearl's place as a translation of its box, in per cent of the box (so it holds at any size of machine). */
export const pearlTranslate = (x: number, y: number) =>
  `translate(${(((x - PEARL_BOX / 2) / PEARL_BOX) * 100).toFixed(2)}%, ${(((y - PEARL_BOX / 2) / PEARL_BOX) * 100).toFixed(2)}%)`;

export const SCORE_DIGITS = 6;
const digitOf = (points: number, j: number) => Math.floor(points / 10 ** (SCORE_DIGITS - 1 - j)) % 10;
export const digitTranslate = (d: number) => `translateY(${-d * 10}%)`;

/** Every animation a segment needs, as keyframes over its whole length. */
export function pinballKeyframes(seg: PinSegment) {
  const { dur } = seg;
  const pearl: Frames = [];
  for (let i = 0; i < seg.xy.length; i += 2) pearl.push({ transform: pearlTranslate(seg.xy[i]!, seg.xy[i + 1]!) });
  const flip = (side: 'l' | 'r') =>
    stepped(dur, seg.from[side], seg.flips[side], (on) => ({ transform: `rotate(${on ? FLIP_DEG[side].up : FLIP_DEG[side].down}deg)` }));
  const bumpers = seg.lit.map((spans) => {
    const out: Frames = [{ transform: 'scale(1)', offset: 0 }];
    for (const [a, b] of spans) {
      const o = (t: number) => Math.min(1, Math.max(out[out.length - 1]!.offset as number, t / dur));
      out.push({ transform: 'scale(1)', offset: o(a), easing: 'ease-out' }, { transform: 'scale(1.2)', offset: o(a + HIT_EASE) });
      out.push({ transform: 'scale(1.2)', offset: o(b), easing: 'ease-out' }, { transform: 'scale(1)', offset: o(b + HIT_EASE) });
    }
    out.push({ transform: 'scale(1)', offset: 1 });
    return out;
  });
  const digits = Array.from({ length: SCORE_DIGITS }, (_, j) => {
    const changes: [number, number][] = [];
    let prev = digitOf(seg.from.points, j);
    for (const [t, p] of seg.score) {
      const d = digitOf(p, j);
      if (d !== prev) changes.push([t, d]);
      prev = d;
    }
    return stepped(dur, digitOf(seg.from.points, j), changes, (d) => ({ transform: digitTranslate(d) }));
  });
  return { pearl, flipL: flip('l'), flipR: flip('r'), bumpers, digits };
}
