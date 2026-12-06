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

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Center of the part of `rect` inside the square, in viewport coordinates; null when they do not overlap. */
export function hitPoint(
  rect: Box,
  square: { left: number; top: number; size: number },
): { x: number; y: number } | null {
  const left = Math.max(rect.left, square.left);
  const top = Math.max(rect.top, square.top);
  const right = Math.min(rect.right, square.left + square.size);
  const bottom = Math.min(rect.bottom, square.top + square.size);
  if (right <= left || bottom <= top) return null;
  return { x: (left + right) / 2, y: (top + bottom) / 2 };
}

/**
 * `z-index` only orders layers of one stacking context, so the browser settles the rest: a layer after the cover is
 * hidden by it when the hit test, topmost first, lists an element of the cover before any element of the layer. A
 * layer the list does not contain (it takes no pointer events) keeps its place, and so does one with no cover listed.
 */
export function coverHidesLayer<T>(
  hits: readonly T[],
  inCover: (el: T) => boolean,
  inLayer: (el: T) => boolean,
): boolean {
  const layer = hits.findIndex(inLayer);
  const cover = hits.findIndex(inCover);
  return layer >= 0 && cover >= 0 && cover < layer;
}

/** One child node of a block container, as the margin pin sees it. */
export interface FlowChild {
  /**
   * block: a block-level box in the flow. inline: text or an inline-level box, so a line sits here. out: takes no
   * part in the flow (absolute or fixed). stop: the walk cannot reason past it (display: contents, a float).
   */
  kind: 'block' | 'inline' | 'out' | 'stop';
  /** Block only. False when the box is not where the flow put it (sticky, offset, transformed, cleared). */
  still: boolean;
  top: number;
  bottom: number;
  marginTop: number;
  marginBottom: number;
}

/** Margins to write on the clone of child `index`, in CSS pixels. */
export interface MarginPin {
  index: number;
  marginTop?: number;
  marginBottom?: number;
}

const PIN_TOLERANCE = 0.05;

/** The gap two adjoining vertical margins collapse to. */
export const collapsedMargin = (a: number, b: number) => Math.max(0, a, b) + Math.min(0, a, b);

/**
 * The clone gives every element an explicit height and empties the ones outside the square, so a margin that
 * collapsed out of a box on the page is lost in the clone and what follows moves. This compares the gap measured
 * between neighboring block boxes with the gap their own margins make, and where they differ pins the clone's margins
 * to the measured gap. `contentTop` is the container's content edge; `children` are its child nodes in order.
 */
export function marginPins(contentTop: number, children: readonly FlowChild[]): MarginPin[] {
  const pins = new Map<number, MarginPin>();
  const pin = (index: number) => {
    let p = pins.get(index);
    if (!p) pins.set(index, (p = { index }));
    return p;
  };
  // The edge the next block is measured from: the container's content edge (index -1) or the last block with height.
  let anchor: { bottom: number; index: number; marginBottom: number } | null = {
    bottom: contentTop,
    index: -1,
    marginBottom: 0,
  };
  for (let i = 0; i < children.length; i++) {
    const c = children[i]!;
    if (c.kind === 'out') continue;
    if (c.kind === 'stop') break;
    if (c.kind === 'inline' || !c.still) {
      anchor = null;
      continue;
    }
    if (anchor) {
      const gap = c.top - anchor.bottom;
      // Against the content edge a gap of zero is a margin that collapsed through the container, or no margin.
      const differs =
        anchor.index < 0
          ? Math.abs(gap) > PIN_TOLERANCE && Math.abs(gap - c.marginTop) > PIN_TOLERANCE
          : Math.abs(gap - collapsedMargin(anchor.marginBottom, c.marginTop)) > PIN_TOLERANCE;
      if (differs) {
        pin(i).marginTop = gap;
        if (anchor.index >= 0) {
          pin(anchor.index).marginBottom = 0;
          anchor.marginBottom = 0;
        }
      }
    }
    // Margins collapse through a box with no height, so it never becomes the edge.
    if (c.bottom > c.top) anchor = { bottom: c.bottom, index: i, marginBottom: c.marginBottom };
  }
  return [...pins.values()].sort((a, b) => a.index - b.index);
}

const REPLACED_TAGS = new Set([
  'IMG',
  'SVG',
  'CANVAS',
  'VIDEO',
  'IFRAME',
  'OBJECT',
  'EMBED',
  'INPUT',
  'TEXTAREA',
  'SELECT',
]);

/**
 * Whether an element takes part in baseline alignment. Emptying such a box moves its baseline (or, for inline text,
 * its width), which moves its neighbors, so it and everything under it is cloned whole even outside the square.
 */
export function keepsWhole(
  el: { tag: string; display: string; alignSelf: string; hasChildren: boolean },
  parent: { display: string; alignItems: string },
): boolean {
  if (!el.hasChildren || REPLACED_TAGS.has(el.tag.toUpperCase())) return false;
  if (el.display.startsWith('inline')) return true;
  const p = parent.display;
  if (p !== 'flex' && p !== 'inline-flex' && p !== 'grid' && p !== 'inline-grid') return false;
  if (el.alignSelf.includes('baseline')) return true;
  return (el.alignSelf === 'auto' || el.alignSelf === 'normal') && parent.alignItems.includes('baseline');
}

/** The family names in a `font-family` value, written the way the capture library keys the fonts it embeds. */
export function fontFamilyNames(value: string): string[] {
  return value
    .split(',')
    .map((name) => name.trim().replace(/"|'/g, '').toLowerCase())
    .filter(Boolean);
}

/**
 * Whether a box draws its content at the size it is laid out: no transform other than a move, no rotation, scale
 * or zoom. Inside any other box a distance measured on screen is not a distance in CSS pixels.
 */
export function keepsScale(s: { transform: string; rotate: string; scale: string; zoom: string }): boolean {
  const moved =
    s.transform === 'none' || s.transform === '' || /^matrix\(1, 0, 0, 1, [^,]+, [^,]+\)$/.test(s.transform);
  const plain = (v: string) => v === '' || v === 'none';
  return moved && plain(s.rotate) && plain(s.scale) && (s.zoom === '' || s.zoom === '1' || s.zoom === 'normal');
}
