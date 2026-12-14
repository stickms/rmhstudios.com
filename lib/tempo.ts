/**
 * TEMPO (Orbit, owner 2026-12-14: "prioritize usage, speeding up animations and such if users are moving quickly").
 *
 * The site reads how fast the reader is moving and lets its motion keep up. Three levels, written on <html> only when the
 * level changes:
 *
 *   calm   `--tempo: 1`     the motion as designed.
 *   brisk  `--tempo: 0.55`  every Orbit duration that multiplies by `--tempo` runs in about half the time.
 *   rush   `--tempo: 0.25`  and `data-tempo="rush"`: entrances (a page's arrival, the hero's lines, a post landing) are
 *                           skipped outright, so content is simply there; only feedback to a touch still moves.
 *
 * What raises it: navigating again soon after the last navigation (two within 1.4s is rush, within 3.5s brisk), a fast
 * scroll or fling (over 4000 px/s is rush, over 1800 px/s brisk), and quick repeated presses (three within 300ms of
 * each other is brisk). It settles one level at a time, 1.1s after the last fast signal, so a burst of quick moves keeps
 * the whole burst quick and the page is calm again once the reader slows down.
 *
 * COST: passive listeners and timers; no frame loop, no layout read. A scroll event reads `scrollY` (clean in the scroll
 * event) and `performance.now()`. The DOM is written at most once per level change.
 *
 * Under Still (`data-jelly-motion='still'`) and reduced motion the entrances are already off; tempo still runs, and
 * changes nothing that is not moving.
 */

export type TempoLevel = 'calm' | 'brisk' | 'rush';

const RANK: Record<TempoLevel, number> = { calm: 0, brisk: 1, rush: 2 };
const LEVELS: readonly TempoLevel[] = ['calm', 'brisk', 'rush'];
export const TEMPO_SCALE: Record<TempoLevel, number> = { calm: 1, brisk: 0.55, rush: 0.25 };

/** How long a level holds after the last signal that raised it, ms. */
export const TEMPO_SETTLE_MS = 1100;
const NAV_RUSH_MS = 1400;
const NAV_BRISK_MS = 3500;
const SCROLL_RUSH = 4; // px per ms
const SCROLL_BRISK = 1.8;
const PRESS_GAP_MS = 300;

/** The level a navigation at `now` implies, given the time of the previous one. Pure, for tests. */
export function levelForNavigation(prev: number | null, now: number): TempoLevel {
  if (prev == null) return 'calm';
  const gap = now - prev;
  if (gap < NAV_RUSH_MS) return 'rush';
  if (gap < NAV_BRISK_MS) return 'brisk';
  return 'calm';
}

/** The level a scroll speed implies, px per ms. Pure, for tests. */
export function levelForScrollSpeed(speed: number): TempoLevel {
  if (speed > SCROLL_RUSH) return 'rush';
  if (speed > SCROLL_BRISK) return 'brisk';
  return 'calm';
}

/** One level down, for the settle. */
export function settle(level: TempoLevel): TempoLevel {
  return LEVELS[Math.max(0, RANK[level] - 1)]!;
}

export interface TempoTarget {
  set(level: TempoLevel): void;
}

/**
 * The pace reader. `target` is told each new level; `schedule`/`cancel` are the timers (injected so tests can drive
 * them).
 */
export class Tempo {
  level: TempoLevel = 'calm';
  private lastNav: number | null = null;
  private lastScroll = { y: 0, t: 0 };
  private presses: number[] = [];
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private readonly target: TempoTarget,
    private readonly schedule: (fn: () => void, ms: number) => ReturnType<typeof setTimeout> = (fn, ms) =>
      setTimeout(fn, ms),
    private readonly cancel: (id: ReturnType<typeof setTimeout>) => void = (id) => clearTimeout(id),
  ) {}

  /** A committed navigation at `now`. */
  navigated(now: number): void {
    this.raise(levelForNavigation(this.lastNav, now));
    this.lastNav = now;
  }

  /** A scroll event: the page's offset `y` at `now`. */
  scrolled(y: number, now: number): void {
    const { y: py, t: pt } = this.lastScroll;
    this.lastScroll = { y, t: now };
    const dt = now - pt;
    // A first event, or one after a pause, has no speed worth reading.
    if (pt === 0 || dt <= 0 || dt > 120) return;
    this.raise(levelForScrollSpeed(Math.abs(y - py) / dt));
  }

  /** A press (pointerdown or a key that acts) at `now`. */
  pressed(now: number): void {
    this.presses = this.presses.filter((t) => now - t < PRESS_GAP_MS * 2).concat(now);
    const p = this.presses;
    if (p.length >= 3 && p[p.length - 1]! - p[p.length - 3]! < PRESS_GAP_MS * 2) this.raise('brisk');
  }

  dispose(): void {
    if (this.timer) this.cancel(this.timer);
    this.timer = null;
  }

  private raise(level: TempoLevel): void {
    if (level === 'calm') return;
    if (RANK[level] > RANK[this.level]) {
      this.level = level;
      this.target.set(level);
    }
    // Any fast signal at or above the current level holds it a while longer.
    this.arm();
  }

  private arm(): void {
    if (this.timer) this.cancel(this.timer);
    this.timer = this.schedule(() => {
      this.timer = null;
      const next = settle(this.level);
      if (next === this.level) return;
      this.level = next;
      this.target.set(next);
      if (next !== 'calm') this.arm();
    }, TEMPO_SETTLE_MS);
  }
}

/** The target that writes the level on <html>: `data-tempo` (absent when calm) and `--tempo`. */
export function rootTempoTarget(root: HTMLElement): TempoTarget {
  return {
    set(level) {
      if (level === 'calm') {
        root.removeAttribute('data-tempo');
        root.style.removeProperty('--tempo');
      } else {
        root.setAttribute('data-tempo', level);
        root.style.setProperty('--tempo', String(TEMPO_SCALE[level]));
      }
    },
  };
}

/** The current scale, for script-driven motion (a spring or a tween started from JS). 1 on the server. */
export function tempoScale(): number {
  if (typeof document === 'undefined') return 1;
  const level = document.documentElement.getAttribute('data-tempo') as TempoLevel | null;
  return level ? TEMPO_SCALE[level] : 1;
}
