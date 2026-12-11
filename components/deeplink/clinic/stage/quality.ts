/**
 * The clinic stage's quality ladder: three tiers, chosen once from cheap signals when the stage mounts and moved at run time by
 * the frame time the walk actually delivers. A tier is a bundle of things the stage can switch without rebuilding anything:
 * the pixel budget, whether the hero materials keep their clearcoat, anisotropy and sheen, whether the floor glows are drawn,
 * whether the architecture is lit by the cheap Lambert model, how many products are drawn, and whether (and how fast) the
 * products turn while the visitor is not scrolling.
 *
 * Testing override: `?clinicTier=high|medium|low` in the URL, or `localStorage['rmh-clinic-tier']`. The override fixes the tier
 * (the governor then only moves the pixel ratio inside it).
 */
import { clamp } from '@/lib/core/math';

export type Tier = 'high' | 'medium' | 'low';

export interface TierSpec {
  tier: Tier;
  /** The pixel ratio ceiling on a wide and on a narrow (<= 760 px) screen. */
  maxDpr: number;
  maxDprNarrow: number;
  /** The canvas never has more pixels than this, whatever the screen: it is what the fill rate pays for. */
  maxPixels: number;
  /** The hero materials keep clearcoat, anisotropy and sheen. */
  finish: boolean;
  /** The soft additive floor glows are drawn: all (2), the teal ones only (1), none (0). */
  glows: 0 | 1 | 2;
  /** The architecture is lit with the Lambert model (no specular, no image-based light: it gets a flat lift instead). */
  lambert: boolean;
  /** Products of the rooms ahead are drawn as well as the current room's. */
  ahead: boolean;
  /** Image-based light strength. */
  env: number;
  /** Frames a second the products turn at while the walk is still; 0 means they do not turn and nothing redraws. */
  idleFps: number;
}

export const TIERS: Record<Tier, TierSpec> = {
  high: { tier: 'high', maxDpr: 1.5, maxDprNarrow: 1.25, maxPixels: 2.5e6, finish: true, glows: 2, lambert: false, ahead: true, env: 0.8, idleFps: 30 },
  medium: { tier: 'medium', maxDpr: 1.25, maxDprNarrow: 1, maxPixels: 1.6e6, finish: false, glows: 1, lambert: false, ahead: true, env: 0.75, idleFps: 20 },
  low: { tier: 'low', maxDpr: 1, maxDprNarrow: 1, maxPixels: 0.9e6, finish: false, glows: 0, lambert: true, ahead: false, env: 0.75, idleFps: 0 },
};

export const TIER_KEY = 'rmh-clinic-tier';
const ORDER: Tier[] = ['high', 'medium', 'low'];

/** A tier fixed by the URL or by storage, for testing; null when none is set. */
export function tierOverride(): Tier | null {
  try {
    const q = new URLSearchParams(window.location.search).get('clinicTier') ?? window.localStorage.getItem(TIER_KEY);
    return q === 'high' || q === 'medium' || q === 'low' ? q : null;
  } catch {
    return null;
  }
}

interface Signals {
  memory?: number;
  cores?: number;
  mobile: boolean;
  /** Device pixels of the whole window: css size times the real pixel ratio. */
  pixels: number;
}

/** Where the ladder starts on this machine, from facts that do not change. Pure, so it can be tested. */
export function tierFor({ memory, cores, mobile, pixels }: Signals): Tier {
  if ((memory !== undefined && memory <= 2) || (cores !== undefined && cores <= 2)) return 'low';
  if (mobile || (memory !== undefined && memory <= 4) || (cores !== undefined && cores <= 4) || pixels > 8e6) return 'medium';
  return 'high';
}

export function startTier(): Tier {
  const forced = tierOverride();
  if (forced) return forced;
  const nav = navigator as Navigator & { deviceMemory?: number };
  const dpr = window.devicePixelRatio || 1;
  const mobile = window.matchMedia?.('(pointer: coarse)').matches === true && Math.min(window.innerWidth, window.innerHeight) <= 900;
  return tierFor({ memory: nav.deviceMemory, cores: nav.hardwareConcurrency, mobile, pixels: window.innerWidth * window.innerHeight * dpr * dpr });
}

/**
 * The pixel ratio for a canvas of `w` by `h` css pixels on a screen of ratio `real`, at governor step `sub` (0 full, 1 a fifth
 * fewer pixels along each side): under the tier's ceiling, and low enough that the canvas stays inside the tier's pixel budget.
 */
export function dprFor(spec: TierSpec, w: number, h: number, real: number, sub: number): number {
  const ceiling = w <= 760 ? spec.maxDprNarrow : spec.maxDpr;
  const budget = Math.sqrt(spec.maxPixels / Math.max(1, w * h));
  return clamp(Math.min(real, ceiling, budget) * (sub > 0 ? 0.8 : 1), 0.3, 2);
}

/** Multisampling is paid on every pixel of a big canvas and the sharp edges it saves are least visible there: only on a small, low-ratio one. */
export function wantsAntialias(spec: TierSpec, w: number, h: number, dpr: number): boolean {
  return spec.tier !== 'low' && dpr < 1.4 && w * h * dpr * dpr <= 2.2e6;
}

/** The steps of the ladder, best first: each tier at full pixels, then at a fifth fewer along each side. */
export const LEVELS: { tier: Tier; sub: number }[] = ORDER.flatMap((tier) => [
  { tier, sub: 0 },
  { tier, sub: 1 },
]);
export const levelOf = (tier: Tier) => ORDER.indexOf(tier) * 2;

/**
 * Moves along the ladder from measured frame times. It looks only at frames the walk was moving for (a still page redraws at
 * a capped rate and says nothing about the GPU). Down is quick: half a second of frames over budget. Up is slow: six seconds of
 * frames well inside the budget, and never back onto a step that was just found slow (that one is closed for sixty seconds, and
 * for good the second time). A fixed tier (the override) keeps its tier and only moves the pixel step.
 */
export class QualityGovernor {
  private sum = 0;
  private n = 0;
  private span = 0;
  private goodSpan = 0;
  private clock = 0;
  /** Set when the last move was up: a slow verdict soon after closes the step it came from. */
  private raisedAt = -Infinity;
  private closedUntil = new Map<number, number>();
  private closedTimes = new Map<number, number>();

  constructor(
    public level: number,
    private readonly floor: number,
    private readonly ceiling: number,
    /** Milliseconds a frame may take before the step is slow, and under which it is comfortably fast. */
    private readonly slowMs = 23,
    private readonly fastMs = 19,
  ) {}

  /** Feeds one frame's interval while the walk moved; returns the new level when it changes. */
  push(dtMs: number): number | null {
    const dt = Math.min(100, dtMs);
    this.clock += dt;
    this.sum += dt;
    this.n++;
    this.span += dt;
    if (this.n < 4 || this.span < 500) return null;
    const avg = this.sum / this.n;
    this.sum = this.n = this.span = 0;
    if (avg > this.slowMs) {
      this.goodSpan = 0;
      if (this.level >= this.ceiling) return null;
      if (this.clock - this.raisedAt < 10000) {
        // The step just tried up is too slow: shut it for a minute, for good the second time.
        const times = (this.closedTimes.get(this.level) ?? 0) + 1;
        this.closedTimes.set(this.level, times);
        this.closedUntil.set(this.level, times >= 2 ? Infinity : this.clock + 60000);
      }
      this.raisedAt = -Infinity;
      return ++this.level;
    }
    if (avg < this.fastMs) {
      this.goodSpan += 500;
      if (this.goodSpan >= 6000 && this.level > this.floor && this.clock >= (this.closedUntil.get(this.level - 1) ?? 0)) {
        this.goodSpan = 0;
        this.raisedAt = this.clock;
        return --this.level;
      }
    } else this.goodSpan = 0;
    return null;
  }
}
