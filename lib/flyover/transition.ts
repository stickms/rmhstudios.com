/**
 * The lift into the flyover and the set-down (Sprint 16 feature 04; REF-F10, REF-F11; owner O-16-4).
 *
 * One 800 ms linear progress `t` (0 the flat page, 1 the settled flyover) feeds `camera(vp, easeInOutCubic(t))` and the
 * `rise(t)` and `fade(t)` every family reads. The host's four drawing layers fade on the reference's two curves, as
 * Web Animations on the layer boxes (no `@keyframes`): in over the first 240 ms of the lift, out over the last 320 ms of
 * the set-down. Nothing here moves layout (P-1): the page is only ever re-posed by the engine's own writers.
 *
 * The controller is pure bookkeeping over a host (a clock, a frame request, a scroll clock and a fader), so it runs in
 * node: the engine feeds it `step(now)` from its one frame and reads `t()`; it never asks for a frame of its own
 * (P-4). A toggle during a transition reverses from the current `t` and the current opacity, never from the start.
 *
 * `seek(t, dir)` holds the transition at `t` for the screenshot sequence (`?flyover-debug`).
 */
import { clamp01 } from '@/lib/core/math';
import { FADE_IN_MS, FADE_OUT_MS, TRANSITION_MS } from './constants';
import { easeInOutCubic, fade, rise } from './curves';
import type { Camera, Geometry, Viewport } from './types';

/** A scroll this recent holds the page-load lift back (ms). */
export const SCROLL_QUIET_MS = 150;
/** The longest the page-load lift waits for the scroll to settle (ms). */
export const SCROLL_WAIT_MAX_MS = 1000;

export type CubicBezier = readonly [number, number, number, number];
/** The 240 ms fade-in (REF-F10). */
export const FADE_IN_CURVE: CubicBezier = [0.33, 1, 0.68, 1];
/** The 320 ms fade-out (REF-F11). */
export const FADE_OUT_CURVE: CubicBezier = [0.65, 0, 0.35, 1];

/** CSS `cubic-bezier(x1, y1, x2, y2)` evaluated at x in 0..1 (Newton, then bisection). */
export function cubicBezier(curve: CubicBezier, x: number): number {
  const [x1, y1, x2, y2] = curve;
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  const cx = 3 * x1;
  const bx = 3 * (x2 - x1) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * y1;
  const by = 3 * (y2 - y1) - cy;
  const ay = 1 - cy - by;
  const sampleX = (u: number): number => ((ax * u + bx) * u + cx) * u;
  const sampleY = (u: number): number => ((ay * u + by) * u + cy) * u;
  const slopeX = (u: number): number => (3 * ax * u + 2 * bx) * u + cx;
  let u = x;
  for (let i = 0; i < 8; i += 1) {
    const err = sampleX(u) - x;
    if (Math.abs(err) < 1e-6) return sampleY(u);
    const d = slopeX(u);
    if (Math.abs(d) < 1e-6) break;
    u -= err / d;
  }
  let lo = 0;
  let hi = 1;
  u = x;
  for (let i = 0; i < 40; i += 1) {
    const err = sampleX(u) - x;
    if (Math.abs(err) < 1e-7) break;
    if (err > 0) hi = u;
    else lo = u;
    u = (lo + hi) / 2;
  }
  return sampleY(u);
}

const cssCurve = (c: CubicBezier): string => `cubic-bezier(${c[0]},${c[1]},${c[2]},${c[3]})`;

/** The camera for progress `t`: eased pose, and the linear-progress `rise` and `fade` every family reads (FR-1). */
export function transitionCamera(geometry: Geometry, vp: Viewport, t: number): Camera {
  const p = easeInOutCubic(t);
  return { ...geometry.camera(vp, p), progress: p, rise: rise(t), fade: fade(t) };
}

export type TransitionDir = 'lift' | 'down';
export type TransitionPhase = 'idle' | 'wait' | 'lift' | 'down' | 'held';

/**
 * One opacity ramp, in progress space: `from` at `t0` to `to` at `t1` along `curve`, held at `from` before `t0`. A lift
 * ramps up as t rises; a set-down holds, then ramps down as t falls to 0.
 */
export interface FadeSeg {
  from: number;
  to: number;
  t0: number;
  t1: number;
  curve: CubicBezier;
}

/** Opacity of the layers at progress `t` along `seg` (1 with no segment). */
export function segOpacity(seg: FadeSeg | null, t: number): number {
  if (!seg) return 1;
  const span = seg.t1 - seg.t0;
  const u = span === 0 ? 1 : clamp01((t - seg.t0) / span);
  return seg.from + (seg.to - seg.from) * cubicBezier(seg.curve, u);
}

/**
 * The ramp for a transition in `dir` that starts at progress `t` with the layers at opacity `cur`. A lift (from the flat
 * page, `t` 0, `cur` 0) fades in over FADE_IN_MS; a set-down (from the settled page) holds, then fades out over the last
 * FADE_OUT_MS, so the layers are gone exactly when the page is flat. Reversed mid-way, the ramp starts from `cur` and the
 * fade-out is squeezed into whatever set-down time is left, so opacity never jumps.
 */
export function fadeSegment(dir: TransitionDir, t: number, cur: number): FadeSeg | null {
  if (dir === 'lift') {
    if (cur >= 1) return null;
    const span = FADE_IN_MS / TRANSITION_MS;
    return { from: cur, to: 1, t0: t, t1: Math.min(1, t + span), curve: FADE_IN_CURVE };
  }
  const span = Math.min(FADE_OUT_MS / TRANSITION_MS, t);
  return { from: cur, to: 0, t0: span, t1: 0, curve: FADE_OUT_CURVE };
}

/** The layers' opacity at `t` for a transition played straight through in `dir` (what `seek` shows). */
export function layerOpacity(t: number, dir: TransitionDir): number {
  return segOpacity(dir === 'lift' ? fadeSegment('lift', 0, 0) : fadeSegment('down', 1, 1), t);
}

/** Renders a ramp on the layer boxes. The engine's is Web Animations; tests record. */
export interface Fader {
  /** Begin `seg`, `delayMs` from now, over `durationMs`; paused at its start until `start()` when `paused`. */
  play(seg: FadeSeg, delayMs: number, durationMs: number, paused: boolean): void;
  /** Un-pause a ramp begun with `paused`. */
  start(): void;
  /** Freeze `seg` at progress-space position `t`. */
  hold(seg: FadeSeg | null, t: number): void;
  /** Remove every animation: the layers return to their own opacity. */
  clear(): void;
}

/** The Web Animations fader over the given elements (a browser without `animate` shows the layers unfaded). */
export function createLayerFader(targets: () => readonly Element[]): Fader {
  let anims: Animation[] = [];
  const clear = (): void => {
    for (const a of anims) {
      try {
        a.cancel();
      } catch {
        /* already gone */
      }
    }
    anims = [];
  };
  const make = (seg: FadeSeg, delay: number, duration: number): Animation[] => {
    const out: Animation[] = [];
    for (const el of targets()) {
      if (typeof (el as HTMLElement).animate !== 'function') continue;
      out.push(
        (el as HTMLElement).animate([{ opacity: seg.from }, { opacity: seg.to }], {
          duration: Math.max(1, duration),
          delay,
          easing: cssCurve(seg.curve),
          fill: 'both',
        }),
      );
    }
    return out;
  };
  return {
    play(seg, delayMs, durationMs, paused) {
      clear();
      anims = make(seg, delayMs, durationMs);
      if (paused) for (const a of anims) a.pause();
    },
    start() {
      for (const a of anims) a.play();
    },
    hold(seg, t) {
      clear();
      if (!seg) return;
      const duration = Math.abs(seg.t1 - seg.t0) * TRANSITION_MS;
      anims = make(seg, 0, duration);
      const span = seg.t1 - seg.t0;
      const u = span === 0 ? 1 : clamp01((t - seg.t0) / span);
      for (const a of anims) {
        a.pause();
        a.currentTime = u * Math.max(1, duration);
      }
    },
    clear,
  };
}

export interface TransitionHost {
  /** The page's clock, ms (the scheduler's). */
  now(): number;
  /** Ask the scheduler for a frame (the `transition` channel). */
  request(): void;
  /** The time of the last scroll, ms on the same clock (-Infinity when none). */
  lastScroll(): number;
  fader: Fader;
}

export interface StepResult {
  /** Frames must keep coming. */
  active: boolean;
  /** The transition reached its end on this step. */
  done: TransitionDir | null;
}

export interface Transition {
  phase(): TransitionPhase;
  /** Linear progress 0..1 at `now` (the host's clock when omitted). */
  t(now?: number): number;
  /** +1 while lifting, -1 while setting down. */
  dir(): 1 | -1;
  /** The camera for the current progress. */
  camera(geometry: Geometry, vp: Viewport): Camera;
  /** Lift from the flat page; `waitForScroll` is the page-load entrance (waits for a quiet scroll, up to 1 s). */
  playLift(opts?: { waitForScroll?: boolean }): void;
  /** Set the page down from where it is (settled, or mid-lift). */
  playSetDown(): void;
  /** Reverse from the current progress. */
  reverse(): void;
  /** Hold at `t` (the debug hook); `null` releases the hold and carries on lifting. */
  seek(t: number | null, dir?: TransitionDir): void;
  step(now: number): StepResult;
  /** Jump to the settled flyover (progress 1) with no animation: a pause mid-lift. */
  settle(): void;
  /** Drop every animation and stop. */
  dispose(): void;
}

export function createTransition(host: TransitionHost): Transition {
  let phase: TransitionPhase = 'idle';
  let dir: 1 | -1 = 1;
  let base = 0;
  let start: number | null = null;
  let waitFrom = 0;
  let seg: FadeSeg | null = null;
  let held = 1;
  let heldDir: TransitionDir = 'lift';

  const timed = (): boolean => phase === 'lift' || phase === 'down';

  function tAt(now: number): number {
    if (phase === 'held') return held;
    if (phase === 'idle') return 1;
    if (phase === 'wait') return 0;
    if (start === null) return base;
    return clamp01(base + (dir * (now - start)) / TRANSITION_MS);
  }

  /** Begin a timed ramp from the current progress. `paused` holds it until the first frame sets the clock. */
  function begin(next: 'lift' | 'down', from: number, cur: number, paused: boolean): void {
    phase = next;
    dir = next === 'lift' ? 1 : -1;
    base = from;
    start = null;
    seg = fadeSegment(next, from, cur);
    if (seg) {
      const delayMs = next === 'down' ? (from - seg.t0) * TRANSITION_MS : 0;
      host.fader.play(seg, delayMs, Math.abs(seg.t1 - seg.t0) * TRANSITION_MS, paused);
    } else host.fader.clear();
    host.request();
  }

  const api: Transition = {
    phase: () => phase,
    t: (now) => tAt(now ?? host.now()),
    dir: () => dir,
    camera: (geometry, vp) => transitionCamera(geometry, vp, tAt(host.now())),

    playLift(opts) {
      if (opts?.waitForScroll === true) {
        phase = 'wait';
        dir = 1;
        base = 0;
        start = null;
        waitFrom = host.now();
        seg = fadeSegment('lift', 0, 0);
        if (seg) host.fader.play(seg, 0, Math.abs(seg.t1 - seg.t0) * TRANSITION_MS, true);
        host.request();
        return;
      }
      begin('lift', 0, 0, true);
    },

    playSetDown() {
      if (phase === 'down') return;
      if (phase === 'lift') {
        api.reverse();
        return;
      }
      const t = tAt(host.now());
      const cur = segOpacity(seg, t);
      if (phase === 'wait') {
        phase = 'down';
        dir = -1;
        base = 0;
        start = null;
        host.fader.clear();
        host.request();
        return;
      }
      begin('down', t, cur, true);
    },

    reverse() {
      const now = host.now();
      if (phase === 'held') {
        phase = heldDir === 'lift' ? 'lift' : 'down';
        dir = heldDir === 'lift' ? 1 : -1;
        base = held;
        start = null;
      }
      const t = tAt(now);
      const cur = segOpacity(seg, t);
      if (phase === 'idle' || phase === 'wait') {
        api.playSetDown();
        return;
      }
      // Re-base on `now` so the next frame continues from `t` the other way.
      begin(phase === 'lift' ? 'down' : 'lift', t, cur, false);
      start = now;
    },

    seek(t, seekDir = 'lift') {
      if (t === null) {
        // Release: carry on lifting from where it was held.
        if (phase !== 'held') return;
        phase = 'lift';
        dir = 1;
        base = held;
        start = null;
        seg = fadeSegment('lift', held, layerOpacity(held, heldDir));
        if (seg) host.fader.play(seg, 0, Math.abs(seg.t1 - seg.t0) * TRANSITION_MS, true);
        host.request();
        return;
      }
      held = clamp01(t);
      heldDir = seekDir;
      if (seekDir === 'lift' && held >= 1) {
        // Fully lifted is the settled flyover: no hold, no layer animation.
        phase = 'idle';
        seg = null;
        host.fader.clear();
        host.request();
        return;
      }
      phase = 'held';
      dir = seekDir === 'lift' ? 1 : -1;
      seg = seekDir === 'lift' ? fadeSegment('lift', 0, 0) : fadeSegment('down', 1, 1);
      host.fader.hold(seg, held);
      host.request();
    },

    step(now) {
      if (phase === 'idle' || phase === 'held') return { active: false, done: null };
      if (phase === 'wait') {
        if (now - host.lastScroll() >= SCROLL_QUIET_MS || now - waitFrom >= SCROLL_WAIT_MAX_MS) {
          phase = 'lift';
          start = now;
          host.fader.start();
        }
        return { active: true, done: null };
      }
      if (timed() && start === null) {
        start = now;
        host.fader.start();
      }
      const t = tAt(now);
      if (phase === 'lift' && t >= 1) {
        phase = 'idle';
        seg = null;
        host.fader.clear();
        return { active: false, done: 'lift' };
      }
      if (phase === 'down' && t <= 0) {
        phase = 'idle';
        seg = null;
        return { active: false, done: 'down' };
      }
      return { active: true, done: null };
    },

    settle() {
      phase = 'idle';
      seg = null;
      host.fader.clear();
    },

    dispose() {
      phase = 'idle';
      seg = null;
      host.fader.clear();
    },
  };
  return api;
}
