/**
 * Spine Run's run: the state machine (Sprint 16, feature 22, FR-5; REF-F40).
 *
 *   ready (on the pad) -> playing -> fell | finished -> ready
 *
 * This module owns what a run does to the PAGE and never touches the page itself: everything it needs from the document
 * arrives through `RunEnv` (inert, focus, the live region, the overlay, the scroll rewind), and everything it needs from
 * the world through `SimPort`, so the whole machine runs in node (`__tests__/game-run.test.ts`).
 *
 *  - While `playing` the page is `inert` (main, the sidebar and the margin column: still drawn, not reachable) and native
 *    scrolling is blocked; the globe is not inert, and opening it pauses the run (no frames come, the clock stops, the
 *    music goes quiet) and closing it resumes. Inert comes off on EVERY exit: fell, finished, close, Escape, navigation,
 *    the globe, an error, and the engine going away (`dispose`).
 *  - Focus is saved before the first press and comes back to that element on close and Escape, across any number of
 *    "again"s; the finish card takes focus while it shows.
 *  - The run is announced: started, fell in a hole, and the finish with its time and grade.
 *  - A held key is a flag; a hop is a short buffer (a press a hair before landing still hops).
 */
import { GAME } from '../constants';
import type { FrameContext, SurfaceKind } from '../types';
import { fill } from '../runout';
import type { GameAudio } from './audio';
import { type Action, actionFor, type KeyLike } from './keys';
import { type Input, NO_INPUT } from './physics';
import { breakdown, gradeFor, score, type BestTimes, type Tally, withBest } from './score';
import type { Labels, OverlayView, ResultView } from './ui';

export type Phase = 'ready' | 'playing' | 'fell' | 'finished';
export type Exit = 'close' | 'escape' | 'navigation' | 'globe' | 'error' | 'dispose';

/** What a step of the world reports. */
export interface StepResult {
  status: 'running' | 'fell' | 'finished';
  /** Words and nodes eaten in the step. */
  words: number;
  nodes: number;
  hopped: boolean;
  landed: boolean;
}

/** The run's world, as the machine sees it. */
export interface SimPort {
  /** Set a run up on the pad; false when it cannot be (no pad, no strip, not enough page). */
  reset(): boolean;
  /** Advance by `f.dt`; `input.hop` is the buffered hop. */
  step(f: FrameContext, input: Input): StepResult;
  tally(): Tally;
  /** The path from the pad to the finish, px (par is this at the cruise speed). */
  pathPx(): number;
  /** Take everything the run drew away. */
  teardown(): void;
}

/** What the machine needs from the page. */
export interface RunEnv {
  setInert(on: boolean): void;
  /** Remember the focused element; the returned function puts focus back on it (or on the page's main region). */
  saveFocus(): () => void;
  focusOverlay(target: 'play' | 'card'): void;
  announce(text: string): void;
  /** The page's play state (`html[data-fly-playing]`, native scroll blocked) on or off. */
  setPlaying(on: boolean): void;
  render(view: OverlayView): void;
  setTime(text: string): void;
  /** Scroll back to the end of the page, where the pad comes up (for "again"). */
  rewind(): void;
  /** Ask the engine for frames. */
  request(): void;
  audio: GameAudio;
  labels: Labels;
  /** The page's locale's number formatting (digits). */
  format(n: number): string;
  surfaceKind(): SurfaceKind;
  coarse(): boolean;
  best: { load(): BestTimes; save(t: BestTimes): void };
}

export interface Run {
  phase(): Phase;
  paused(): boolean;
  inert(): boolean;
  /** Press start: false when there is nothing to run on (or a run is on). */
  begin(): boolean;
  /** One engine frame; true while frames should keep coming. */
  frame(f: FrameContext): boolean;
  /** A key event; true when it was the game's (the caller prevents its default). */
  key(e: KeyLike & { repeat?: boolean }, down: boolean): boolean;
  touch(action: Exclude<Action, 'quit'>, down: boolean): void;
  setGlobeOpen(open: boolean): void;
  setEnginePaused(paused: boolean): void;
  setMuted(muted: boolean): void;
  /** "Again": back to the pad, and the next run starts as soon as it is up. */
  again(): void;
  /** The pad came up (a pending "again" starts). */
  padUp(): void;
  close(reason: Exit): void;
  dispose(): void;
}

/** A press this soon before the ground still hops, s. */
export const HOP_BUFFER = 0.12;
/**
 * The longest stretch of real time one frame may carry, s. The run keeps its own clock from `FrameContext.now` (the
 * engine's `dt` is clamped to 1/30 s for the drawing families, which on a slow box would run the game at a fraction of
 * real time); only a stall longer than this (a debugger, a swapped-out tab) is lost.
 */
export const MAX_FRAME_S = 0.5;

/** `m:ss.t` in the page's digits. */
export function formatTime(seconds: number, format: (n: number) => string): string {
  const total = Math.max(0, Math.floor(seconds * 10));
  const tenths = total % 10;
  const secs = Math.floor(total / 10) % 60;
  const mins = Math.floor(total / 600);
  const two = (n: number): string => (n < 10 ? `${format(0)}${format(n)}` : format(n));
  return `${format(mins)}:${two(secs)}.${format(tenths)}`;
}

export function createRun(env: RunEnv, sim: SimPort): Run {
  let phase: Phase = 'ready';
  let elapsed = 0;
  let shownTenths = -1;
  let hopBuffer = 0;
  /** The `now` of the last frame the run stepped, ms; null after a start or a pause (the next frame is a fresh start). */
  let lastNow: number | null = null;
  let inert = false;
  let playing = false;
  let globeOpen = false;
  let engineHeld = false;
  let againPending = false;
  let disposed = false;
  let restoreFocus: (() => void) | null = null;
  const held: Record<'left' | 'right' | 'faster' | 'brake', boolean> = {
    left: false,
    right: false,
    faster: false,
    brake: false,
  };

  const label = (key: string, fallback: string): string => env.labels[key] ?? fallback;
  const paused = (): boolean => globeOpen || engineHeld;

  let shown: OverlayView | null = null;
  function view(p: Phase, result: ResultView | null = null): OverlayView {
    shown = {
      phase: p === 'ready' ? 'idle' : p,
      muted: env.audio.muted(),
      touch: env.coarse(),
      result,
    };
    return shown;
  }

  function clearInput(): void {
    held.left = held.right = held.faster = held.brake = false;
    hopBuffer = 0;
  }

  /** The real time since the last frame, s: the run's own clock, never the engine's clamped `dt`. */
  function realDt(f: FrameContext): number {
    const now = f.now;
    if (typeof now !== 'number' || !Number.isFinite(now)) return Math.max(0, f.dt);
    const dt = lastNow === null ? Math.max(0, f.dt) : Math.min(MAX_FRAME_S, Math.max(0, (now - lastNow) / 1000));
    lastNow = now;
    return dt;
  }

  function setInert(on: boolean): void {
    if (inert === on) return;
    inert = on;
    env.setInert(on);
  }
  function setPlaying(on: boolean): void {
    if (playing === on) return;
    playing = on;
    env.setPlaying(on);
  }

  /** Everything a run leaves behind comes off here: inert, the play state, held keys, the sound. */
  function leavePlay(): void {
    setInert(false);
    setPlaying(false);
    clearInput();
    env.audio.stop();
  }

  function result(fell: boolean): ResultView {
    const t = sim.tally();
    const par = sim.pathPx() / GAME.cruise;
    const time = formatTime(elapsed, env.format);
    if (fell) return { fell: true, time, grade: '', breakdown: '', best: '', newBest: false };
    const s = score(t, elapsed, par);
    const grade = gradeFor(s);
    const b = breakdown(t);
    const bestTimes = withBest(env.best.load(), env.surfaceKind(), elapsed * 1000);
    if (bestTimes.isBest) env.best.save(bestTimes.times);
    return {
      fell: false,
      time,
      grade,
      breakdown: fill(label('game-breakdown', '{{nodes}} nodes + {{words}} words + {{jumps}} for jumps'), {
        nodes: env.format(b.nodes),
        words: env.format(b.words),
        jumps: env.format(b.jumps),
      }),
      best: fill(label('game-best', 'Best {{time}}'), { time: formatTime(bestTimes.best / 1000, env.format) }),
      newBest: bestTimes.isBest,
    };
  }

  function end(kind: 'fell' | 'finished'): void {
    const r = result(kind === 'fell');
    phase = kind;
    leavePlay();
    sim.teardown();
    env.audio.effect(kind === 'fell' ? 'fall' : 'finish');
    env.announce(
      kind === 'fell'
        ? label('game-fell', 'Fell in a hole')
        : fill(label('game-finished', 'Finished in {{time}}. Grade {{grade}}.'), { time: r.time, grade: r.grade }),
    );
    env.render(view(kind, r));
    env.focusOverlay('card');
  }

  const run: Run = {
    phase: () => phase,
    paused,
    inert: () => inert,

    begin() {
      if (disposed || (phase !== 'ready' && phase !== 'fell' && phase !== 'finished')) return false;
      againPending = false;
      if (!sim.reset()) return false;
      // Focus is saved before the page goes inert (inert would blur it) and only the first run of a chain saves it.
      restoreFocus ??= env.saveFocus();
      phase = 'playing';
      elapsed = 0;
      lastNow = null;
      shownTenths = -1;
      clearInput();
      setInert(true);
      setPlaying(true);
      env.audio.start();
      env.audio.setPaused(paused());
      env.announce(label('game-started', 'Spine Run started'));
      env.render(view('playing'));
      env.setTime(formatTime(0, env.format));
      env.focusOverlay('play');
      env.request();
      return true;
    },

    frame(f) {
      if (phase !== 'playing' || paused()) return false;
      try {
        const dt = realDt(f);
        elapsed += dt;
        const input: Input = { ...NO_INPUT, ...held, hop: hopBuffer > 0 };
        const step = sim.step(dt === f.dt ? f : { ...f, dt }, input);
        hopBuffer = step.hopped ? 0 : Math.max(0, hopBuffer - dt);
        if (step.words > 0 || step.nodes > 0) env.audio.effect('eat');
        if (step.hopped) env.audio.effect('hop');
        const tenths = Math.floor(elapsed * 10);
        if (tenths !== shownTenths) {
          shownTenths = tenths;
          env.setTime(formatTime(elapsed, env.format));
        }
        if (step.status === 'fell') end('fell');
        else if (step.status === 'finished') end('finished');
      } catch {
        run.close('error');
        return false;
      }
      return phase === 'playing';
    },

    key(e, down) {
      const action = actionFor(e);
      // With the globe open (or the engine held) every key is the page's: Escape closes the globe, not the run.
      if (action === null || paused()) return false;
      if (action === 'quit') {
        // Escape ends a run and closes the finish card; with nothing of the game on screen it is the page's.
        if (phase === 'ready' && !againPending) return false;
        if (down) run.close('escape');
        return true;
      }
      if (phase !== 'playing') return false;
      if (action === 'hop') {
        if (down && e.repeat !== true) hopBuffer = HOP_BUFFER;
      } else held[action] = down;
      return true;
    },

    touch(action, down) {
      if (phase !== 'playing' || paused()) return;
      if (action === 'hop') {
        if (down) hopBuffer = HOP_BUFFER;
      } else held[action] = down;
    },

    setGlobeOpen(open) {
      globeOpen = open;
      lastNow = null;
      if (open) clearInput();
      env.audio.setPaused(paused());
    },
    setEnginePaused(p) {
      engineHeld = p;
      lastNow = null;
      if (p) clearInput();
      env.audio.setPaused(paused());
    },

    setMuted(muted) {
      env.audio.setMuted(muted);
      if (shown) {
        shown = { ...shown, muted };
        env.render(shown);
      }
    },

    again() {
      if (phase !== 'fell' && phase !== 'finished') return;
      phase = 'ready';
      againPending = true;
      env.render(view('ready'));
      env.rewind();
      env.request();
    },

    padUp() {
      if (againPending && phase === 'ready') void run.begin();
    },

    close(reason) {
      void reason;
      const was = phase;
      const wasPending = againPending;
      againPending = false;
      if (was === 'playing') sim.teardown();
      leavePlay();
      phase = 'ready';
      if (was !== 'ready' || wasPending) {
        env.render(view('ready'));
        const back = restoreFocus;
        restoreFocus = null;
        back?.();
      }
    },

    dispose() {
      run.close('dispose');
      disposed = true;
    },
  };
  return run;
}
