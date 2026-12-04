/**
 * Static quality tiers (FR-10; plan §Quality tiers). The tier is the ceiling a device gets from what it reports; 25 moves
 * the live tier below it from frame-time measurements, through `setTier`, and never above the ceiling.
 *
 *   3  desktop, fine pointer, memory 8 GB or more (or unreported), 8+ cores: everything, ambient at 30 Hz
 *   2  laptops and tablets: no ambient trails, half the formulas, one patch of cubes
 *   1  phones, `saveData`, under 4 GB: planes, floor, bands, rulers, callouts, headings, slab outlines; ambient at 15 Hz
 *   0  only ever set at run time (25): the bent page alone (the planes, bands and slabs; the floor is 05's, at tier 1),
 *      no ambient
 *
 * Below the static ceiling the tier is moved by `createGovernor` (25): it reads each active frame's main-thread cost over a
 * sliding window, drops one tier on sustained overrun, raises one after a long calm (never above the ceiling), and calls
 * the device beaten when tier 0 still overruns. Everything in it is injected (the clock, the callbacks), so it is tested
 * in node without a browser.
 */
import type { Plane, QualityTier } from './types';

export interface DeviceFacts {
  coarse: boolean;
  width: number;
  deviceMemory: number | undefined;
  cores: number | undefined;
  saveData: boolean;
}

/** A viewport narrower than this is a phone for tiering (the shell's own phone layout runs to 1024). */
export const PHONE_MAX_W = 768;

export function staticTier(f: DeviceFacts): QualityTier {
  if (f.saveData) return 1;
  if (f.deviceMemory !== undefined && f.deviceMemory < 4) return 1;
  if (f.coarse && f.width < PHONE_MAX_W) return 1;
  if (f.coarse) return 2;
  if (f.deviceMemory !== undefined && f.deviceMemory < 8) return 2;
  if (f.cores !== undefined && f.cores < 8) return 2;
  return 3;
}

export function readDeviceFacts(win: Window): DeviceFacts {
  const nav = win.navigator as Navigator & {
    deviceMemory?: number;
    connection?: { saveData?: boolean };
  };
  let coarse: boolean;
  try {
    coarse = win.matchMedia('(pointer: coarse)').matches;
  } catch {
    coarse = false;
  }
  return {
    coarse,
    width: win.innerWidth,
    deviceMemory: typeof nav.deviceMemory === 'number' ? nav.deviceMemory : undefined,
    cores: typeof nav.hardwareConcurrency === 'number' ? nav.hardwareConcurrency : undefined,
    saveData: nav.connection?.saveData === true,
  };
}

export interface Quality {
  tier(): QualityTier;
  ceiling(): QualityTier;
  /** 25: move the live tier (clamped to the ceiling); returns true when it changed. */
  setTier(t: QualityTier): boolean;
  on(fn: (t: QualityTier) => void): () => void;
}

export function createQuality(ceiling: QualityTier): Quality {
  let current = ceiling;
  const listeners = new Set<(t: QualityTier) => void>();
  return {
    tier: () => current,
    ceiling: () => ceiling,
    setTier(t) {
      const next = (t > ceiling ? ceiling : t < 0 ? 0 : t) as QualityTier;
      if (next === current) return false;
      current = next;
      for (const fn of [...listeners]) fn(next);
      return true;
    },
    on(fn) {
      listeners.add(fn);
      return () => {
        listeners.delete(fn);
      };
    },
  };
}

// ── 25: measured quality ─────────────────────────────────────────────────────────────────────────────────────────────

/** The sliding window of active frames, ms. */
export const WINDOW_MS = 2000;
/**
 * The window must hold this many frames and span this long before it is read (a tap is not evidence). Few, because the
 * devices this is for are the slow ones: at 8x throttling a frame comes every half second, four to a window. The p95 it
 * reads is never a single frame (`windowP95`), so one slow frame among few does not drop a tier.
 */
export const MIN_FRAMES = 4;
export const MIN_SPAN_MS = 1000;
/** A window whose p95 is above this drops one tier (the FrameDriver's budget), ms. */
export const DROP_P95_MS = 20;
/** Long animation frames: more than `LONG_COUNT` longer than `LONG_MS` in the window drop one tier. */
export const LONG_MS = 50;
export const LONG_COUNT = 3;
/** The p95 below which a window counts as calm, ms, and how long every window must stay calm before a tier is given back. */
export const CALM_P95_MS = 10;
export const RAISE_AFTER_MS = 30_000;
/** Frames further apart than this are separate stretches of activity: the time between them (rest) is not calm time. */
export const ACTIVE_GAP_MS = 250;
/** A drop within this long of a raise doubles the next wait (up to `RAISE_BACKOFF_MAX` times the base): no churn. */
export const BOUNCE_MS = 60_000;
export const RAISE_BACKOFF_MAX = 8;
/** At tier 0, a p95 above this, held this long, is a fallback to the flat page, ms. */
export const FALLBACK_P95_MS = 33;
export const FALLBACK_AFTER_MS = 5000;
/** The ScrollDriver is judged against the FrameDriver over this long of the first scroll, ms. */
export const PROBE_MS = 3000;
/** Canvas tiles are drawn at 1x while the camera moves faster than this (px/s) and redrawn this long after it stops. */
export const REFINE_SPEED = 1800;
export const REFINE_SETTLE_MS = 150;
/** The most posed planes a tier keeps (the nearest to the viewport centre win). */
export const MAX_POSED: Readonly<Record<QualityTier, number>> = { 0: 60, 1: 60, 2: 120, 3: 120 };

export interface FrameStats {
  frames: number;
  p50: number;
  p95: number;
  max: number;
  /** Long animation frames (>= LONG_MS) in the window. */
  long: number;
  /** The window's span, ms. */
  span: number;
}

export interface GovernorStats extends FrameStats {
  tier: QualityTier;
  ceiling: QualityTier;
  /** Why the flyover left, or null while it flies. */
  cause: 'budget' | null;
  drops: number;
  raises: number;
}

export function percentile(sorted: readonly number[], p: number): number {
  if (sorted.length === 0) return 0;
  const i = Math.min(sorted.length - 1, Math.max(0, Math.ceil(p * sorted.length) - 1));
  return sorted[i] as number;
}

/**
 * The window's p95, never its single slowest frame: under 20 frames the nearest rank is the maximum, so it reads the
 * second slowest instead (one outlier, a family's mount or a GC pause, is not evidence of a slow device; two are). A
 * window of one frame has no second slowest: its p95 is that frame, as its p50 is, so the stats never read p95 below
 * p50 (the debug panel showed "8.5 / 0 ms"); the governor still ignores it, since a window under MIN_FRAMES is invalid.
 */
export function windowP95(sorted: readonly number[]): number {
  if (sorted.length < 2) return sorted.length === 1 ? (sorted[0] as number) : 0;
  const i = Math.min(sorted.length - 2, Math.max(0, Math.ceil(0.95 * sorted.length) - 1));
  return sorted[i] as number;
}

export interface GovernorOptions {
  quality: Quality;
  /** Milliseconds, monotonic (`performance.now`). */
  now(): number;
  /** Tier 0 still cannot keep up: the engine takes the flyover down with cause `budget`. Called once. */
  onFallback(): void;
}

export interface Governor {
  /** One active frame's main-thread cost (the scheduler callback's start to the end of the family loop), ms. */
  frame(ms: number): void;
  /**
   * A long animation frame (from the long-animation-frame API, where it exists): its duration and start, ms, on the same
   * clock, and `render`, the time from its style-and-layout start to its end. With a start, it counts only when one of the
   * engine's measured frames ran inside it, and with `render`, only when the flyover's share of it (that frame's own cost
   * plus the style, layout and paint after it) is itself over `LONG_MS`. Another script's long callback in the same frame
   * (the chrome globe on a software-GL device, a route render, hydration) is not the flyover's to pay for.
   */
  longFrame(ms: number, start?: number, render?: number): void;
  /** Forget the window (a tier change, a pause): what was measured says nothing about the next tier. */
  reset(): void;
  stats(): GovernorStats;
}

export function createGovernor(opts: GovernorOptions): Governor {
  const { quality } = opts;
  let samples: Array<{ t: number; ms: number }> = [];
  let longs: number[] = [];
  /** Calm time accumulated over active frames only (rest between gestures does not count), and the last calm frame. */
  let calmMs = 0;
  let calmAt: number | null = null;
  let calmWindows = 0;
  let overSince: number | null = null;
  let lastRaise = Number.NEGATIVE_INFINITY;
  let backoff = 1;
  let drops = 0;
  let raises = 0;
  let cause: 'budget' | null = null;

  const evict = (t: number): void => {
    const cut = t - WINDOW_MS;
    if (samples.length > 0 && (samples[0] as { t: number }).t < cut) samples = samples.filter((x) => x.t >= cut);
    if (longs.length > 0 && (longs[0] as number) < cut) longs = longs.filter((x) => x >= cut);
  };

  const read = (): FrameStats => {
    const sorted = samples.map((x) => x.ms).sort((a, b) => a - b);
    const first = samples[0];
    const last = samples[samples.length - 1];
    return {
      frames: samples.length,
      p50: percentile(sorted, 0.5),
      p95: windowP95(sorted),
      max: sorted.length ? (sorted[sorted.length - 1] as number) : 0,
      long: longs.length,
      span: first && last ? last.t - first.t : 0,
    };
  };

  function reset(): void {
    samples = [];
    longs = [];
    calmMs = 0;
    calmAt = null;
    calmWindows = 0;
    overSince = null;
  }

  function evaluate(t: number): void {
    if (cause) return;
    const w = read();
    const valid = w.frames >= MIN_FRAMES && w.span >= MIN_SPAN_MS;
    const tier = quality.tier();
    const slow = valid && w.p95 > DROP_P95_MS;
    const stutter = w.long > LONG_COUNT;
    if ((slow || stutter) && tier > 0) {
      if (t - lastRaise < BOUNCE_MS) backoff = Math.min(backoff * 2, RAISE_BACKOFF_MAX);
      drops += 1;
      quality.setTier((tier - 1) as QualityTier);
      reset();
      return;
    }
    // Tier 0 is the bent page alone: past it there is nothing left to draw less of.
    if (tier === 0 && valid && w.p95 > FALLBACK_P95_MS) {
      if (overSince === null) overSince = t;
      if (t - overSince >= FALLBACK_AFTER_MS) {
        cause = 'budget';
        opts.onFallback();
      }
    } else overSince = null;
    if (!valid) return;
    if (w.p95 < CALM_P95_MS && !stutter) {
      if (calmAt !== null && t - calmAt <= ACTIVE_GAP_MS) calmMs += t - calmAt;
      calmAt = t;
      calmWindows += 1;
      if (tier < quality.ceiling() && calmWindows >= 3 && calmMs >= RAISE_AFTER_MS * backoff) {
        raises += 1;
        lastRaise = t;
        quality.setTier((tier + 1) as QualityTier);
        reset();
      }
    } else {
      calmMs = 0;
      calmAt = null;
      calmWindows = 0;
    }
  }

  return {
    frame(ms) {
      const t = opts.now();
      evict(t);
      samples.push({ t, ms });
      evaluate(t);
    },
    longFrame(ms, start, render) {
      if (ms <= LONG_MS) return;
      const t = opts.now();
      evict(t);
      if (start !== undefined) {
        const inside = samples.find((x) => x.t >= start && x.t <= start + ms);
        if (!inside) return;
        if (render !== undefined && inside.ms + render <= LONG_MS) return;
      }
      longs.push(t);
      evaluate(t);
    },
    reset,
    stats() {
      evict(opts.now());
      return { ...read(), tier: quality.tier(), ceiling: quality.ceiling(), cause, drops, raises };
    },
  };
}

/**
 * Which pose driver to use: the ScrollDriver where supported, unless a 3 s probe on the first scroll measured its scroll
 * frames worse than the FrameDriver's (then the FrameDriver, for the rest of the tab). `scrollP95` and `frameP95` are the
 * p95 frame costs measured under each driver; either missing means the probe has not finished and nothing changes.
 */
export function chooseDriver(
  supported: boolean,
  current: 'scroll' | 'frame',
  probe: { scrollP95: number | null; frameP95: number | null },
): 'scroll' | 'frame' {
  if (!supported) return 'frame';
  if (current === 'frame') return 'frame';
  if (probe.scrollP95 === null || probe.frameP95 === null) return 'scroll';
  return probe.scrollP95 > probe.frameP95 ? 'frame' : 'scroll';
}

/** The device pixel ratio canvas tiles are drawn at: 1 while the camera moves fast, otherwise `min(dpr, 2)` (phones: 2). */
export function tileDpr(dpr: number, moving: boolean): number {
  if (moving) return 1;
  return Math.max(1, Math.min(dpr, 2));
}

export interface Refine {
  /** One frame's camera speed (px/s) at `now`; true when the tiles' scale changed to the settled one (redraw them). */
  step(now: number, speed: number): boolean;
  moving(): boolean;
  /** ms until the settle, or null when not moving. */
  wakeIn(now: number): number | null;
  /** Whether a family has asked for the scale (only then is a redraw worth waking for). */
  used(): boolean;
  markUsed(): void;
}

export function createRefine(): Refine {
  let moving = false;
  /** The last frame that moved fast: the settle is measured from it, so a stop with no frame after it still refines on time. */
  let fastAt = 0;
  let used = false;
  return {
    step(now, speed) {
      if (speed > REFINE_SPEED) {
        moving = true;
        fastAt = now;
        return false;
      }
      if (!moving) return false;
      if (now - fastAt >= REFINE_SETTLE_MS) {
        moving = false;
        return true;
      }
      return false;
    },
    moving: () => moving,
    wakeIn(now) {
      if (!moving) return null;
      return Math.max(0, REFINE_SETTLE_MS - (now - fastAt));
    },
    used: () => used,
    markUsed() {
      used = true;
    },
  };
}

/**
 * Keeps at most `max` planes: the ones nearest the viewport's centre (a row far above or below is off screen and posed
 * for the bend's sake only), in their original order. Returns the same array when it already fits.
 */
export function capPlanes<T extends Pick<Plane, 'rect'>>(
  planes: readonly T[],
  scrollY: number,
  h: number,
  max: number,
): T[] {
  if (planes.length <= max) return planes as T[];
  const mid = scrollY + h / 2;
  const dist = (p: T): number => Math.abs(p.rect.y + p.rect.h / 2 - mid);
  const keep = new Set(
    planes
      .map((p, i) => ({ p, i, d: dist(p) }))
      .sort((a, b) => a.d - b.d || a.i - b.i)
      .slice(0, max)
      .map((x) => x.p),
  );
  return planes.filter((p) => keep.has(p));
}
