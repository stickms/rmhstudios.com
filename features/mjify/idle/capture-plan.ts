/**
 * The capture's pure decisions (spec 8.2 steps 1 to 3): which layers there are room for, in what order they paint,
 * and what a covering layer makes unnecessary. Kept free of the DOM so they are tested with plain objects.
 */

import { clamp01 } from '@/lib/core/math';

export interface PlanLayer {
  fixed: boolean;
  /** Computed `z-index`, `auto` as 0. */
  z: number;
  /** Document order of the element. */
  order: number;
  /** Result of `isCover` for this layer. */
  covers: boolean;
}

/**
 * Alpha of a computed CSS color: `rgb(...)` without one is 1, `rgba(...)` takes its fourth component, and the
 * space-separated forms (`color(...)`, `oklch(...)`, `rgb(0 0 0 / 50%)`) take what follows the slash.
 */
export function alphaOf(color: string): number {
  const c = color.trim().toLowerCase();
  if (c === 'transparent') return 0;
  const slash = /\/\s*([\d.]+)(%?)\s*\)$/.exec(c);
  if (slash) return unit(Number.parseFloat(slash[1]) / (slash[2] ? 100 : 1));
  if (c.startsWith('rgba(') || c.startsWith('hsla(')) {
    const parts = c.slice(c.indexOf('(') + 1, -1).split(',');
    if (parts.length >= 4) return unit(Number.parseFloat(parts[3]));
  }
  return 1;
}

const unit = (n: number) => (Number.isFinite(n) ? clamp01(n) : 1);

/** Fixed layers below zero paint before the base; every other layer, fixed and sticky, after it. */
export function paintOrder<L extends Pick<PlanLayer, 'fixed' | 'z' | 'order'>>(
  layers: readonly L[],
): { below: L[]; above: L[] } {
  const byZ = (a: L, b: L) => a.z - b.z || a.order - b.order;
  return {
    below: layers.filter((l) => l.fixed && l.z < 0).sort(byZ),
    above: layers.filter((l) => !(l.fixed && l.z < 0)).sort(byZ),
  };
}

/** A layer hides what is before it only when it is opaque and contains the whole square, and is not a canvas. */
export function isCover(l: {
  canvas: boolean;
  containsSquare: boolean;
  opacity: number;
  backgroundAlpha: number;
}): boolean {
  return !l.canvas && l.containsSquare && l.opacity === 1 && l.backgroundAlpha === 1;
}

/**
 * Drops everything painted before the last cover. When the cover comes after the base the base is dropped too, and
 * the sticky layers (the base's own bars) go with it.
 */
export function applyCover<L extends Pick<PlanLayer, 'fixed' | 'covers'>>(
  below: readonly L[],
  above: readonly L[],
): { below: L[]; base: boolean; above: L[] } {
  const j = above.findLastIndex((l) => l.covers);
  if (j >= 0) {
    const cover = above[j];
    return { below: [], base: false, above: above.slice(j).filter((l) => l === cover || l.fixed) };
  }
  const i = below.findLastIndex((l) => l.covers);
  if (i >= 0) return { below: below.slice(i), base: true, above: [...above] };
  return { below: [...below], base: true, above: [...above] };
}

/** Sticky layers fill what is left of the layer limit, in document order; the rest stay ordinary elements. */
export function stickyBudget<T>(fixedCount: number, sticky: readonly T[], maxLayers: number): T[] {
  return sticky.slice(0, Math.max(0, maxLayers - fixedCount));
}
