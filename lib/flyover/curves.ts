/**
 * The flyover's curves (Sprint 16 Wave 0, complete and frozen; REF-F10, REF-F14). Pure functions of numbers.
 */
import { clamp01 } from '@/lib/core/math';
import { FADE_UNTIL, RISE_FROM, SHARPNESS } from './constants';

/** Camera and bend progress over the transition (REF-F10). */
export function easeInOutCubic(t: number): number {
  const x = clamp01(t);
  return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
}

/** Rise of slabs, headings, keys and annotations (REF-F10). */
export function easeOutCubic(t: number): number {
  const x = clamp01(t);
  return 1 - Math.pow(1 - x, 3);
}

/** Where `t` lies between `from` and `to`, clamped to 0..1 (0 when the span is empty and t is below it). */
export function remap(t: number, from: number, to: number): number {
  if (to === from) return t < from ? 0 : 1;
  return clamp01((t - from) / (to - from));
}

/** Nothing rises during the first RISE_FROM of the transition, then everything rises on easeOutCubic. */
export function rise(t: number): number {
  return easeOutCubic(remap(t, RISE_FROM, 1));
}

/** The flat chrome's fade: 0 at the start, 1 at FADE_UNTIL (a third) and after. */
export function fade(t: number): number {
  return remap(t, 0, FADE_UNTIL);
}

/** The exponential curl (REF-F14): (e^(S·u) − 1) / (e^S − 1), u clamped to 0..1; 0 at 0, 1 at 1. */
export function expCurl(u: number, sharpness: number = SHARPNESS): number {
  const x = clamp01(u);
  if (sharpness === 0) return x;
  return Math.expm1(sharpness * x) / Math.expm1(sharpness);
}
