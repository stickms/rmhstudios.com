/**
 * The flyover's one clock (FR-4, P-4; REF-N01, REF-N05; owner O-16-4). This is the only file under `lib/flyover/**` and
 * `components/flyover/**` that calls `requestAnimationFrame` (`__tests__/one-clock.test.ts`).
 *
 * It runs only while something asks for a frame (`request(channel)`: scroll, layout, transition, pointer, physics,
 * ambient) or while ambient motion is permitted; otherwise NOTHING is pending, neither a frame nor a timer. Ambient
 * motion (O-16-4) is allowed while every gate holds (the engine is active, the document is visible, the scene is on
 * screen, the globe is closed), a mounted family wants it, the tier allows it, and the reader's last input (scroll,
 * pointer move, key, touch) was within `AMBIENT_IDLE_MS`. Past that it eases out over one second and then stops asking:
 * a reader who walks away leaves a still page and an idle CPU. Ambient ticks come at `AMBIENT_HZ` (a timer spaces the
 * single frame each tick asks for, as the globe's drift does), never per frame.
 *
 * `dt` is clamped to `DT_MAX` (a background tab resuming must not teleport the physics).
 */
import { AMBIENT_HZ, AMBIENT_IDLE_MS, DT_MAX } from './constants';
import type { Channel } from './types';

export type Gate = 'active' | 'visible' | 'onScreen' | 'globeClosed';

export interface FrameInfo {
  now: number;
  /** Seconds since the last frame, clamped to DT_MAX. */
  dt: number;
  /** The ambient clock, s: advances only while ambient motion is permitted (and while it eases out). */
  time: number;
  /** Ambient motion is permitted, or easing out. */
  ambient: boolean;
  channels: ReadonlySet<Channel>;
}

export interface SchedulerOptions {
  win: Window;
  /** One frame. Return true to keep frames coming (physics, or an ambient family mid-motion). */
  onFrame(info: FrameInfo): boolean;
  onError?(error: unknown): void;
}

export interface Scheduler {
  start(): void;
  dispose(): void;
  request(channel: Channel): void;
  setGate(gate: Gate, open: boolean): void;
  setAmbient(opts: { wanted?: boolean; tierAllows?: boolean; hz?: number }): void;
  noteInput(): void;
  setAmbientIdleMs(ms: number): void;
  /** Whether a frame or a timer is outstanding. */
  pending(): { frame: boolean; timer: boolean; channels: Channel[] };
  ambientLevel(): number;
  /** Test hooks. */
  __setNow(ms: number | null): void;
  __flush(): void;
}

const EASE_OUT_S = 1;
/** An ambient tick may land this much early (ms): the timer is set one display frame short so the frame lines up. */
const TICK_SLACK_MS = 8;
const FRAME_LEAD_MS = 12;

export function createScheduler(opts: SchedulerOptions): Scheduler {
  const { win } = opts;
  const gates: Record<Gate, boolean> = { active: false, visible: true, onScreen: true, globeClosed: true };
  const dirty = new Set<Channel>();
  let frameId: number | null = null;
  let timerId: number | null = null;
  let lastFrame: number | null = null;
  let lastAmbient = Number.NEGATIVE_INFINITY;
  let lastInput = Number.NEGATIVE_INFINITY;
  let level = 0;
  let time = 0;
  let idleMs = AMBIENT_IDLE_MS;
  let ambientWanted = false;
  let tierAllows = true;
  let hz: number = AMBIENT_HZ.fine;
  let nowOverride: number | null = null;
  let started = false;
  let disposed = false;
  const removers: Array<() => void> = [];

  const now = (): number => (nowOverride !== null ? nowOverride : win.performance.now());
  const gatesOpen = (): boolean => gates.active && gates.visible && gates.onScreen && gates.globeClosed;
  const permitted = (): boolean => gatesOpen() && ambientWanted && tierAllows && now() - lastInput < idleMs;

  function cancelPending(): void {
    if (frameId !== null) {
      win.cancelAnimationFrame(frameId);
      frameId = null;
    }
    if (timerId !== null) {
      win.clearTimeout(timerId);
      timerId = null;
    }
  }

  function schedule(): void {
    if (disposed || !started || frameId !== null || !gatesOpen()) return;
    if (dirty.size > 0) {
      // A request never waits out an ambient tick's timer: scroll and layout land in the next frame.
      if (timerId !== null) {
        win.clearTimeout(timerId);
        timerId = null;
      }
      frameId = win.requestAnimationFrame(run);
      return;
    }
    if (timerId !== null) return;
    if (ambientWanted && tierAllows && (permitted() || level > 0)) {
      const wait = lastAmbient + 1000 / hz - now();
      if (wait <= FRAME_LEAD_MS) frameId = win.requestAnimationFrame(run);
      else
        timerId = win.setTimeout(() => {
          timerId = null;
          if (!disposed && gatesOpen()) frameId = win.requestAnimationFrame(run);
        }, wait - FRAME_LEAD_MS);
    }
  }

  function run(): void {
    frameId = null;
    if (disposed || !gatesOpen()) return;
    const t = now();
    const dt = lastFrame === null ? 0 : Math.min(Math.max((t - lastFrame) / 1000, 0), DT_MAX);
    lastFrame = t;
    const channels = new Set(dirty);
    dirty.clear();

    // Ambient: full strength while permitted, easing to nothing over a second once it is not.
    const allowed = permitted();
    if (allowed) level = 1;
    if ((level > 0 || allowed) && t - lastAmbient >= 1000 / hz - TICK_SLACK_MS) {
      const since = Number.isFinite(lastAmbient) ? Math.min((t - lastAmbient) / 1000, 0.25) : 1 / hz;
      if (!allowed) level = Math.max(0, level - since / EASE_OUT_S);
      time += since * level;
      lastAmbient = t;
    }

    let keep: boolean;
    try {
      keep = opts.onFrame({ now: t, dt, time, ambient: level > 0, channels });
    } catch (error) {
      opts.onError?.(error);
      keep = false;
    }
    if (keep) dirty.add('physics');
    schedule();
  }

  const onScroll = (): void => {
    lastInput = now();
    request('scroll');
  };
  const onPointer = (): void => {
    lastInput = now();
    request('pointer');
  };
  const onKeyOrTouch = (): void => {
    lastInput = now();
    request('ambient');
  };

  function request(channel: Channel): void {
    if (disposed) return;
    dirty.add(channel);
    schedule();
  }

  return {
    start() {
      if (started || disposed) return;
      started = true;
      const on = (type: string, fn: () => void, capture: boolean): void => {
        win.addEventListener(type, fn, { passive: true, capture });
        removers.push(() => win.removeEventListener(type, fn, { capture }));
      };
      on('scroll', onScroll, false);
      on('pointermove', onPointer, true);
      on('keydown', onKeyOrTouch, true);
      on('touchstart', onKeyOrTouch, true);
      schedule();
    },
    dispose() {
      disposed = true;
      cancelPending();
      dirty.clear();
      for (const remove of removers.splice(0)) remove();
    },
    request,
    setGate(gate, open) {
      if (gates[gate] === open) return;
      gates[gate] = open;
      if (!gatesOpen()) {
        // Stops within the tick: a hidden tab, an off-screen scene, an open globe and a paused engine run nothing.
        cancelPending();
        level = 0;
      } else {
        lastFrame = null;
        dirty.add('layout');
        schedule();
      }
    },
    setAmbient(next) {
      if (next.wanted !== undefined) ambientWanted = next.wanted;
      if (next.tierAllows !== undefined) tierAllows = next.tierAllows;
      if (next.hz !== undefined) hz = next.hz;
      if (!tierAllows || !ambientWanted) level = 0;
      // A pending ambient tick nobody wants any more is cancelled, not left to run once.
      if (dirty.size === 0 && level === 0 && !permitted()) cancelPending();
      schedule();
    },
    noteInput() {
      lastInput = now();
      schedule();
    },
    setAmbientIdleMs(ms) {
      idleMs = ms;
      schedule();
    },
    pending: () => ({ frame: frameId !== null, timer: timerId !== null, channels: [...dirty] }),
    ambientLevel: () => level,
    __setNow(ms) {
      nowOverride = ms;
    },
    __flush() {
      if (timerId !== null) {
        win.clearTimeout(timerId);
        timerId = null;
        frameId = win.requestAnimationFrame(run);
      }
      if (frameId !== null) {
        win.cancelAnimationFrame(frameId);
        frameId = null;
        run();
      }
    },
  };
}
