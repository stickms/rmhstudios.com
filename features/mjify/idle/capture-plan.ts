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
  /** The page paints its own content over this layer (the hit test says so). */
  under: boolean;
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

/**
 * Fixed layers below zero and the layers the page paints over paint before the base; every other layer, fixed and
 * sticky, after it. Each side is ordered by z-index, then document order.
 */
export function paintOrder<L extends Pick<PlanLayer, 'fixed' | 'z' | 'order' | 'under'>>(
  layers: readonly L[],
): { below: L[]; above: L[] } {
  const byZ = (a: L, b: L) => a.z - b.z || a.order - b.order;
  return {
    below: layers.filter((l) => (l.fixed && l.z < 0) || l.under).sort(byZ),
    above: layers.filter((l) => !((l.fixed && l.z < 0) || l.under)).sort(byZ),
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

/** Centers of an n x n grid over the part of `rect` inside the square, row by row; empty when they do not overlap. */
export function hitGrid(
  rect: Box,
  square: { left: number; top: number; size: number },
  n = 3,
): { x: number; y: number }[] {
  const left = Math.max(rect.left, square.left);
  const top = Math.max(rect.top, square.top);
  const right = Math.min(rect.right, square.left + square.size);
  const bottom = Math.min(rect.bottom, square.top + square.size);
  if (right <= left || bottom <= top) return [];
  const points: { x: number; y: number }[] = [];
  for (let row = 0; row < n; row++) {
    for (let col = 0; col < n; col++) {
      points.push({ x: left + ((col + 0.5) * (right - left)) / n, y: top + ((row + 0.5) * (bottom - top)) / n });
    }
  }
  return points;
}

/**
 * `z-index` only orders layers of one stacking context, so the browser settles whether the page paints its own content
 * over a layer. Each sample is one hit test, topmost first. A sample votes only when it lists an element of the layer
 * and one of the base: "under" when an element of the base comes before the layer's first element, "over" when the
 * base is only behind it. A sample with nothing of the base says nothing about the order (rows that scroll over a
 * sticky stage cover part of it, and the rest of the stage shows no row at all). The layer is under the base when the
 * under votes outnumber the over votes. A layer the hit test never lists (it takes no pointer events), a tie and no
 * votes keep the layer in its place.
 */
export function baseOverLayer<T>(
  samples: readonly (readonly T[])[],
  inLayer: (el: T) => boolean,
  inBase: (el: T) => boolean,
): boolean {
  let under = 0;
  let over = 0;
  for (const hits of samples) {
    const layer = hits.findIndex(inLayer);
    if (layer < 0) continue;
    const base = hits.findIndex(inBase);
    if (base < 0) continue;
    if (base < layer) under++;
    else over++;
  }
  return under > over;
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
 * to the measured gap. `contentTop` is the container's content edge, or null where its first box does not start
 * there (a table cell sets its content down by its alignment, and by the half of a collapsed border that its own
 * style does not name); `children` are its child nodes in order.
 */
export function marginPins(contentTop: number | null, children: readonly FlowChild[]): MarginPin[] {
  const pins = new Map<number, MarginPin>();
  const pin = (index: number) => {
    let p = pins.get(index);
    if (!p) pins.set(index, (p = { index }));
    return p;
  };
  // The edge the next block is measured from: the container's content edge (index -1) or the last block with height.
  let anchor: { bottom: number; index: number; marginBottom: number } | null =
    contentTop === null ? null : { bottom: contentTop, index: -1, marginBottom: 0 };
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

/** Elements that show something other than their children. */
export const REPLACED_TAGS: ReadonlySet<string> = new Set([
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

/** The names of a `font-family` value, each as written: a comma inside a quoted name does not end it. */
export function familyList(value: string): string[] {
  const names: string[] = [];
  let quote = '';
  let start = 0;
  for (let i = 0; i < value.length; i++) {
    const ch = value[i]!;
    if (quote) {
      if (ch === '\\') i++;
      else if (ch === quote) quote = '';
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === ',') {
      names.push(value.slice(start, i).trim());
      start = i + 1;
    }
  }
  names.push(value.slice(start).trim());
  return names.filter(Boolean);
}

/**
 * How many names at the head of a family list are web families, `max` at most and never the whole list: the ones
 * a capture measures the text without. `web` has the page's web families as fontFamilyNames writes them.
 */
export function leadingWebFamilies(names: readonly string[], web: { has(name: string): boolean }, max: number): number {
  let lead = 0;
  while (lead < max && lead < names.length - 1 && web.has(fontFamilyNames(names[lead]!)[0] ?? '')) lead++;
  return lead;
}

/**
 * How many families at the head of a list the page does not draw a text in. `same[j - 1]` says a line of the text
 * measures the same without the first `j`. The text is drawn in the first family that has it, so the line is the
 * same without every family before that one, and the answer is the longest such cut. A shorter cut can still
 * differ: a font that arrived too late for the text is drawn by a line laid out now, when it heads the list.
 */
export function familiesNotDrawn(same: readonly boolean[]): number {
  for (let j = same.length; j >= 1; j--) if (same[j - 1]) return j;
  return 0;
}

/** One `@font-face` rule of a stylesheet text, with what tells it from the others. */
export interface FontFaceRule {
  text: string;
  family: string;
  /** `font-style`, `normal` when the rule has none. */
  style: string;
  /** `font-weight` as written (a number, a range or a keyword), `400` when the rule has none. */
  weight: string;
  /** `unicode-range` as written, empty when the rule has none. */
  range: string;
}

const FONT_FACE = /@font-face\s*\{[^}]*\}/g;

const descriptor = (rule: string, name: string) => new RegExp(`${name}\\s*:\\s*([^;}]+)`).exec(rule)?.[1]?.trim() ?? '';

/** The `@font-face` rules in a stylesheet text, in order. */
export function fontFaceRules(css: string): FontFaceRule[] {
  return (css.match(FONT_FACE) ?? []).map((text) => ({
    text,
    family: descriptor(text, 'font-family').replace(/"|'/g, ''),
    style: descriptor(text, 'font-style') || 'normal',
    weight: descriptor(text, 'font-weight') || '400',
    range: descriptor(text, 'unicode-range'),
  }));
}

/** The code point intervals of a `unicode-range` value, in order and merged. Empty for none or for every code point. */
export function unicodeRanges(value: string): [number, number][] {
  const found: [number, number][] = [];
  for (const part of value.split(',')) {
    const m = /^u\+([0-9a-f?]{1,6})(?:-([0-9a-f]{1,6}))?$/i.exec(part.trim());
    if (!m) continue;
    const start = Number.parseInt(m[1]!.replace(/\?/g, '0'), 16);
    const end = Math.min(Number.parseInt(m[2] ?? m[1]!.replace(/\?/g, 'f'), 16), 0x10ffff);
    if (start <= end) found.push([start, end]);
  }
  found.sort((a, b) => a[0] - b[0]);
  const merged: [number, number][] = [];
  for (const [start, end] of found) {
    const last = merged[merged.length - 1];
    if (last && start <= last[1] + 1) last[1] = Math.max(last[1], end);
    else merged.push([start, end]);
  }
  return merged.length === 1 && merged[0]![0] === 0 && merged[0]![1] >= 0x10ffff ? [] : merged;
}

const FONT_WEIGHT_NAMES: Record<string, string> = { normal: '400', bold: '700' };

/**
 * One name for a face however it is written: a stylesheet rule (`"Inter"`, `U+0000-00FF`) and the browser's own
 * record of the same face (`Inter`, `U+0-FF`) give the same text.
 */
export function faceIdentity(face: { family: string; style: string; weight: string; range: string }): string {
  const family = face.family.trim().replace(/"|'/g, '').toLowerCase();
  const weight = face.weight
    .trim()
    .split(/\s+/)
    .map((part) => FONT_WEIGHT_NAMES[part] ?? part)
    .join(' ');
  const range = unicodeRanges(face.range)
    .map(([start, end]) => `${start.toString(16)}-${end.toString(16)}`)
    .join(',');
  return `${family}|${face.style.trim() || 'normal'}|${weight || '400'}|${range}`;
}

/** Code points that draw nothing by themselves: controls, spaces, combining marks, joiners, selectors, surrogates. */
function drawsNothing(cp: number): boolean {
  return (
    cp < 0x21 ||
    (cp >= 0x7f && cp <= 0xa0) ||
    cp === 0xad ||
    (cp >= 0x300 && cp <= 0x36f) ||
    (cp >= 0x2000 && cp <= 0x200f) ||
    (cp >= 0x2028 && cp <= 0x202f) ||
    (cp >= 0x2060 && cp <= 0x206f) ||
    (cp >= 0xd800 && cp <= 0xdfff) ||
    (cp >= 0xfe00 && cp <= 0xfe0f) ||
    cp === 0xfeff
  );
}

const PROBE_RANGES = 8;
const PROBE_PAGE_CHARACTERS = 32;

/**
 * Text to measure a face with. `seen` is the code points the page's text has, in the order met. Where the page has
 * characters the face covers, those alone: they say whether this face is the one drawn. Where it has none (the
 * character is in generated content, or nothing needs the face), `base` and a few characters from the face's first
 * ranges, which say whether the family is drawn at all. A face for Cyrillic or for icons has no glyph of a Latin
 * sample, and measured with one alone would always look unused.
 */
export function probeText(range: string, base: string, seen: Iterable<number>): string {
  const ranges = unicodeRanges(range);
  const covers = (cp: number) => !ranges.length || ranges.some(([start, end]) => cp >= start && cp <= end);
  const own: number[] = [];
  for (const cp of seen) {
    // A face with no range is asked for every character; what tells it apart is the text beyond Latin.
    if (drawsNothing(cp) || !covers(cp) || (!ranges.length && cp < 0x100)) continue;
    own.push(cp);
    if (own.length >= PROBE_PAGE_CHARACTERS) break;
  }
  if (!ranges.length) return base + String.fromCodePoint(...own);
  if (own.length) return String.fromCodePoint(...own);
  const sample = new Set<number>();
  for (const [start, end] of ranges.slice(0, PROBE_RANGES)) {
    const span = end - start;
    for (const cp of [start, start + Math.floor(span / 3), start + Math.floor((2 * span) / 3), end]) {
      if (!drawsNothing(cp)) sample.add(cp);
    }
  }
  return base + String.fromCodePoint(...sample);
}

/**
 * The stylesheet text with the `@font-face` rules `failed` picks left without a font to load. Where a family has a
 * face for a style and the browser could not use it, text in that style falls to the next family of its list;
 * with the rule removed the browser would instead slant or embolden another face of the family. The other faces are
 * ones the page draws with, and wait for their font: a picture lays its text out before an embedded font is ready,
 * and a face that may give up on it (`font-display: optional` or `fallback`) sets the text in the next family for
 * good.
 */
export function withFailedFontFaces(css: string, failed: (rule: FontFaceRule) => boolean): string {
  let out = css;
  for (const rule of fontFaceRules(css)) {
    if (!failed(rule)) {
      const waiting = rule.text.replace(/(font-display\s*:\s*)(optional|fallback)\b/i, '$1block');
      if (waiting !== rule.text) out = out.replace(rule.text, waiting);
      continue;
    }
    const range = rule.range;
    const stretch = descriptor(rule.text, 'font-stretch');
    out = out.replace(
      rule.text,
      `@font-face { font-family: "${rule.family}"; font-style: ${rule.style}; font-weight: ${rule.weight}; ` +
        `${stretch ? `font-stretch: ${stretch}; ` : ''}${range ? `unicode-range: ${range}; ` : ''}` +
        `src: local("mjify-unapplied"); }`,
    );
  }
  return out;
}

/** A weight inside a `font-weight` descriptor to measure the face at: 400 where it has it, else its nearer end. */
export function probeWeight(weight: string): string {
  const named: Record<string, number> = { normal: 400, bold: 700 };
  const parts = weight
    .split(/\s+/)
    .map((part) => named[part] ?? Number.parseFloat(part))
    .filter(Number.isFinite);
  if (!parts.length) return '400';
  const low = Math.min(...parts);
  const high = Math.max(...parts);
  return String(Math.min(high, Math.max(low, 400)));
}

/**
 * A CSS value with the references inside its inline SVG images shielded from the capture library. An SVG written
 * into a `data:` URL points at its own parts with `url(%23id)` (a filter, a gradient, a clip), and the library reads
 * every `url(...)` in a style as a file to fetch: it fetched that one, failed, and put a blank pixel in its place, so
 * a grain texture became a flat wash. With the brackets percent-encoded the image decodes to the same SVG and the
 * library sees no `url(` to replace.
 */
export function shieldInnerReferences(value: string): string {
  if (!value.includes('data:image/svg+xml')) return value;
  return value.replace(/url\((['"]?)(%23[^)'"\s]*)\1\)/g, 'url%28$1$2$1%29');
}

/**
 * Whether a box projects its content (a 3D transform, or perspective for its children). The rectangle the browser
 * reports for a box under one can lie outside the window while the box is drawn in it.
 */
export function projects(s: { transform: string; perspective: string }): boolean {
  return s.transform.startsWith('matrix3d(') || (s.perspective !== '' && s.perspective !== 'none');
}

/**
 * A computed size in px that the browser reads back as the size it laid out, or null when the value already does.
 * Layout is on a grid of `grid` steps to the CSS pixel: 64, times the zoom the box is laid out at. The browser
 * reports a size to six digits and reads one by dropping what is under a step, so a size that was rounded down comes
 * back a step narrower and a row that fit exactly wraps. The answer is the smallest six-digit value at or above the
 * laid-out size.
 */
export function layoutPx(value: string, grid = 64): string | null {
  if (!value.endsWith('px') || !value.includes('.')) return null;
  const n = Number.parseFloat(value);
  if (!Number.isFinite(n) || n <= 0 || n >= 10_000) return null;
  const step = Math.round(n * grid);
  const laidOut = step / grid;
  if (laidOut <= n) return null;
  const decimals = Math.min(6, 5 - Math.floor(Math.log10(Math.max(n, 1))));
  const unit = 10 ** decimals;
  const up = Math.ceil(laidOut * unit) / unit;
  return up < (step + 1) / grid ? `${up}px` : null;
}

/**
 * The rules of a picture's generated boxes with their sizes and border widths as the page laid them out (see
 * layoutPx). The library writes a `::before` or `::after` into a sheet with its computed style, and nothing visits it
 * as a clone is visited: a box 121 device pixels wide on a screen with three to the CSS pixel is reported as
 * 40.3333px, read back a step short, and where it starts on the middle of a pixel it ends a whole pixel early. The
 * logical sizes are put right with the physical ones, since they come after them and win.
 */
export function layoutSizesIn(css: string, zoom: number): string {
  return css.replace(
    /(^|[;{\s])(width|height|inline-size|block-size|border-[a-z-]+-width)(\s*:\s*)([\d.]+px)(?=\s*(?:[;}!]|$))/g,
    (all: string, lead: string, prop: string, colon: string, value: string) => {
      const border = prop.startsWith('border');
      if (border && zoom === 1) return all;
      const exact = layoutPx(value, border ? zoom : 64 * zoom);
      return exact ? `${lead}${prop}${colon}${exact}` : all;
    },
  );
}

/** How many of the steps a computed length in px is reported in make a pixel: six digits' worth. Null for no length. */
function reportedIn(value: string): number | null {
  if (!value.endsWith('px')) return null;
  const n = Math.abs(Number.parseFloat(value));
  if (!Number.isFinite(n)) return null;
  return 10 ** Math.min(6, 5 - Math.floor(Math.log10(Math.max(n, 1))));
}

/**
 * Of the two offsets that hold a box from opposite sides, the one to keep (0 or 1) where the other is too long for
 * its six digits to carry the layout grid and it is not; null where neither or both are, or either is not a length.
 */
export function nearSide(a: string, b: string, grid = 64): 0 | 1 | null {
  const [fineA, fineB] = [reportedIn(a), reportedIn(b)];
  if (fineA === null || fineB === null || fineA > grid === fineB > grid) return null;
  return fineA > grid ? 0 : 1;
}

/**
 * A computed size in px as the page laid it out, where the six digits the browser reports cannot tell: from a
 * thousand pixels up on a dense screen, and from ten thousand up on any, sizes a layout step apart are reported as
 * one, and the copy would be laid out a step short. `measured` is the size the box has on the page. Null when the
 * report already reads back as that size, when six digits can carry the grid (see layoutPx), or when the measure is
 * not of the reported size (a box drawn scaled).
 */
export function measuredPx(reported: string, measured: number, grid = 64): string | null {
  const unit = reportedIn(reported);
  if (unit === null || unit > grid) return null;
  return readBack(reported, unit, measured, grid);
}

/**
 * A computed offset in px as the page placed the box by it, where the value the browser reports does not read back
 * as that place. An offset is reported to six digits as given, and laid out cut down to a step: one on the grid that
 * is rounded down (359.8125px, reported as 359.812px) comes back a step short, at any length. `measured` is the
 * offset the box has on the page, from its containing block's padding edge. Null when the report reads back as it,
 * or when the two are further apart than the report's rounding (an offset off the grid, or a wrong containing block).
 */
export function measuredOffset(reported: string, measured: number, grid = 64): string | null {
  const unit = reportedIn(reported);
  // A negative offset is cut toward zero, and not down.
  if (unit === null || Number.parseFloat(reported) < 0) return null;
  return readBack(reported, unit, measured, grid);
}

function readBack(reported: string, unit: number, measured: number, grid: number): string | null {
  if (!Number.isFinite(measured)) return null;
  const n = Number.parseFloat(reported);
  const step = Math.round(measured * grid);
  if (Math.abs(measured * grid - step) > 0.25 || Math.abs(step / grid - n) > 0.5 / unit + 1e-9) return null;
  if (Math.floor(n * grid + 1e-9) === step) return null;
  // A quarter of a step in: the browser holds the size in single precision before it cuts it down to a step.
  return `${((step + 0.25) / grid).toFixed(5)}px`;
}

/**
 * The height of a line whose `line-height` is the number `n`, in layout units of which `grid` make a CSS pixel:
 * the font size rounded to a unit, times the number, cut down to a unit. The browser multiplies in single
 * precision, by the number as a percentage.
 */
export function numberLineHeightUnits(n: number, fontSize: number, grid: number): number {
  const size = Math.round(fontSize * grid);
  return Math.floor(Math.fround((size * Math.fround(n * 100)) / 100) + 1e-4);
}

/** Lengths, in CSS pixels, that sit on neither a 1/64 CSS pixel grid nor a 1/60 one. */
export const GRID_PROBE_SIZES: readonly number[] = [10.37, 7.13];

/**
 * Whether the page is laid out in device pixels: `readBack` holds the sizes the browser reports for boxes set to
 * `GRID_PROBE_SIZES`, and `ratio` is the device pixel ratio. A browser that lays out in CSS pixels keeps every size on
 * its own grid whatever the screen; one that lays out in device pixels keeps it on that grid divided by the ratio.
 */
export function laidOutInDevicePixels(readBack: readonly number[], ratio: number): boolean {
  if (!(ratio > 0) || ratio === 1 || readBack.length === 0) return false;
  const whole = (v: number) => Math.abs(v - Math.round(v)) < 1e-3;
  return readBack.every((v) => v > 0 && whole(v * ratio * 64)) && readBack.some((v) => !whole(v * 64));
}

/** A box the capture clones: its parent's place in the same list (-1 for the first), and how it sets its text. */
export interface TextBox {
  parent: number;
  /** The box's computed `text-rendering`, as the browser spells it. */
  rendering: string;
  /** Whether `geometricPrecision` leaves text in the box's font as it is on the page. */
  unmoved: boolean;
}

/**
 * The `text-rendering` to write on clones, by index. A picture is drawn as on a plain screen whatever the page's own
 * screen is, and a browser can measure a font differently there: one device pixel between a line's top and its
 * baseline. `geometricPrecision` asks for one way of measuring on any screen, so a clone takes it wherever it changes
 * nothing on the page. The property is inherited, and a clone names the page's value for itself or leaves it to its
 * parent (the library writes it with any other `text-` property it writes), so a box is written wherever either
 * would give it another value than it should have: `boxes` are in document order, parents first.
 */
export function renderingMarks(boxes: readonly TextBox[]): Map<number, string> {
  const marks = new Map<number, string>();
  const settled: string[] = [];
  boxes.forEach((box, i) => {
    // `optimizeSpeed` also sets text without kerning, which `geometricPrecision` would bring back.
    const wanted = box.unmoved && box.rendering !== 'optimizespeed' ? 'geometricprecision' : box.rendering;
    if (wanted !== box.rendering || wanted !== (settled[box.parent] ?? 'auto'))
      marks.set(i, wanted === 'geometricprecision' ? 'geometricPrecision' : wanted);
    settled[i] = wanted;
  });
  return marks;
}

/**
 * A picture's side in CSS pixels, for a box `length` long: as many whole picture pixels at `scale` as the box
 * touches. The library cuts a side down to whole pixels, which would trim a box that ends between two, and a
 * measured length that should be whole can read a hair under it.
 */
export function wholePictureSide(length: number, scale: number): number {
  const pixels = length * scale;
  const whole = Math.abs(pixels - Math.round(pixels)) < 1e-3 ? Math.round(pixels) : Math.ceil(pixels);
  // Half a pixel over, so that the cut lands on the whole number whatever the division rounds to.
  return (whole + 0.5) / scale;
}

/**
 * How far into a pixel of `grid` steps to the CSS pixel a position lies, in CSS pixels: what is left of `at` after
 * the last whole step.
 */
export function pastGrid(at: number, grid: number): number {
  const steps = at * grid;
  return (steps - Math.floor(steps + 1e-9)) / grid;
}

/** The terms of a transform matrix that decide depth and perspective, named as `DOMMatrix` names them. */
export interface DepthTerms {
  m13: number;
  m23: number;
  m33: number;
  m43: number;
  m14: number;
  m24: number;
  m34: number;
  m44: number;
}

/**
 * How far in front of the eye a box is at a point of its own area, as `a * x + b * y + c` with x and y measured from
 * the box's corner: one at the screen, zero at the plane of the eye, negative behind it. `perspective` is the
 * distance the box's parent gives it, null for none.
 */
function depthPlane(
  m: DepthTerms,
  origin: { x: number; y: number; z: number },
  perspective: number | null,
): { a: number; b: number; c: number } {
  // w - z / perspective, where moving back to the origin adds its depth to z once per unit of w.
  const k = perspective ? 1 - origin.z / perspective : 1;
  const q = perspective ? 1 / perspective : 0;
  const a = k * m.m14 - q * m.m13;
  const b = k * m.m24 - q * m.m23;
  const c = k * (m.m44 - m.m34 * origin.z) - q * (m.m43 - m.m33 * origin.z) - a * origin.x - b * origin.y;
  return { a, b, c };
}

/**
 * Whether a transformed box reaches the plane of the viewer's eye or passes behind it. `perspective` is the
 * distance its parent gives it, null for none. A browser draws the part in front. A picture of the page (an SVG
 * image) draws what such a box holds in some cases and leaves it out in others.
 */
export function reachesBehindViewer(
  m: DepthTerms,
  origin: { x: number; y: number; z: number },
  size: { width: number; height: number },
  perspective: number | null,
): boolean {
  const { a, b, c } = depthPlane(m, origin, perspective);
  for (const x of [0, size.width]) {
    for (const y of [0, size.height]) {
      if (a * x + b * y + c <= 0) return true;
    }
  }
  return false;
}

/**
 * How near the plane of the eye the kept part of a box may come. A point there is drawn fifty times its size, which
 * puts it far outside any window unless it sits on the line of sight.
 */
const EYE_MARGIN = 0.02;

/**
 * The part of a box that reaches behind the viewer which stays in front, as a rectangle of the box's own area, or
 * null when no rectangle is that part: the box crosses the eye's plane at a slant, or nothing a pixel deep is left.
 * A plane tilted about a horizontal or a vertical line (a floor, a ceiling, a wall) crosses it along a straight edge.
 */
export function partInFront(
  m: DepthTerms,
  origin: { x: number; y: number; z: number },
  size: { width: number; height: number },
  perspective: number | null,
): { x: number; y: number; width: number; height: number } | null {
  const { a, b, c } = depthPlane(m, origin, perspective);
  const acrossX = Math.abs(a) * size.width;
  const acrossY = Math.abs(b) * size.height;
  // Level along an axis: the depth changes by less than a thousandth of the margin from one edge to the other.
  const level = EYE_MARGIN / 1000;
  if (acrossX > level && acrossY > level) return null;
  if (acrossX > level) {
    const cut = keptSpan(a, c, size.width);
    return cut && { x: cut.start, y: 0, width: cut.length, height: size.height };
  }
  if (acrossY <= level) return null;
  const cut = keptSpan(b, c, size.height);
  return cut && { x: 0, y: cut.start, width: size.width, height: cut.length };
}

/** The whole pixels of [0, length] where `slope * t + at0` is at least the eye margin. */
function keptSpan(slope: number, at0: number, length: number): { start: number; length: number } | null {
  const edge = (EYE_MARGIN - at0) / slope;
  const start = slope > 0 ? Math.max(0, Math.ceil(edge)) : 0;
  const end = slope > 0 ? length : Math.min(length, Math.floor(edge));
  return end - start >= 1 ? { start, length: end - start } : null;
}

const LOCAL_URL = /url\(\s*["']?#([^"')\s]+)/g;

/** The ids a style or attribute text points at with `url(#id)`, in order, each once. */
export function localReferences(text: string): string[] {
  const ids = new Set<string>();
  for (const match of text.matchAll(LOCAL_URL)) if (match[1]) ids.add(match[1]);
  return [...ids];
}

/** A selector list split at the commas outside its brackets. */
function selectorParts(list: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < list.length; i++) {
    const c = list[i];
    if (c === '(' || c === '[') depth++;
    else if (c === ')' || c === ']') depth--;
    else if (c === ',' && depth === 0) {
      parts.push(list.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(list.slice(start));
  return parts.map((part) => part.trim()).filter(Boolean);
}

/**
 * A nested rule's selector written out in full: `&` stands for the parent rule's selector, and a selector without
 * one is a descendant of it. With no parent the selector is returned as it is.
 */
export function nestedSelector(selector: string, parent: string): string {
  if (!parent) return selector;
  const scope = `:is(${parent})`;
  return selectorParts(selector)
    .map((part) => (part.includes('&') ? part.replaceAll('&', scope) : `${scope} ${part}`))
    .join(', ');
}

/** The pseudo-elements of a box's first letter and first line, which the library does not clone. */
export type FirstPseudo = '::first-letter' | '::first-line';

/**
 * The selectors of the boxes whose first letter (or first line, or another pseudo-element) a rule styles: each
 * selector of the list that ends in the pseudo-element, without it.
 */
export function firstLetterHosts(selector: string, pseudo: string = '::first-letter'): string[] {
  const ending = new RegExp(`::?${pseudo.slice(2)}$`, 'i');
  return selectorParts(selector)
    .filter((part) => ending.test(part))
    .map((part) => {
      const host = part.replace(ending, '');
      return host === '' || /[\s>+~]$/.test(host) ? `${host}*` : host;
    });
}

const VARIABLE = /var\(\s*(--[\w-]+)\s*(?:,\s*((?:[^()]|\([^()]*\))*?))?\s*\)/g;

/**
 * Declarations with the values of their variables written in, as `read` gives them (the box's own), and a variable
 * that is not set given its fallback. A rule copied into the picture has none of the page's variables to read.
 */
export function withVariables(css: string, read: (name: string) => string): string {
  let out = css;
  for (let pass = 0; pass < 8; pass++) {
    const next = out.replace(VARIABLE, (whole, name: string, fallback?: string) => {
      const value = read(name).trim();
      return value || (fallback === undefined ? whole : fallback.trim());
    });
    if (next === out) break;
    out = next;
  }
  return out;
}

const PLAIN = (v: string) => v === '' || v === 'none';

/** How far something drawn around a box reaches past each of its sides, in CSS pixels. */
export interface Reach {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

/**
 * How far the outer shadows of a computed `box-shadow` reach past each side of the box: the blur and the spread,
 * moved by the offset. An inset shadow stays inside.
 */
export function shadowReach(value: string): Reach {
  const reach = { top: 0, right: 0, bottom: 0, left: 0 };
  if (PLAIN(value)) return reach;
  for (const shadow of selectorParts(value)) {
    // The color may be a function with numbers of its own.
    let plain = shadow;
    for (let stripped = ''; stripped !== plain;) {
      stripped = plain;
      plain = plain.replace(/\([^()]*\)/g, ' ');
    }
    if (/\binset\b/.test(plain)) continue;
    const [x = 0, y = 0, blur = 0, spread = 0] = [...plain.matchAll(/(-?[\d.]+(?:e-?\d+)?)px/g)].map((m) =>
      Number(m[1]),
    );
    const around = blur + spread;
    reach.top = Math.max(reach.top, around - y);
    reach.right = Math.max(reach.right, around + x);
    reach.bottom = Math.max(reach.bottom, around + y);
    reach.left = Math.max(reach.left, around - x);
  }
  return reach;
}

const ANGLE = /^(-?[\d.]+(?:e-?\d+)?)(deg|rad|grad|turn)$/;
const DEGREES = { deg: 1, rad: 180 / Math.PI, grad: 0.9, turn: 360 } as const;

/**
 * The axis and angle of a computed `rotate` value (`45deg`, `y 180deg`, `1 1 0 0.5turn`), null for none and for a
 * value that is not one.
 */
export function rotateOf(value: string): { x: number; y: number; z: number; degrees: number } | null {
  if (PLAIN(value)) return null;
  let degrees: number | null = null;
  const axis: string[] = [];
  for (const part of value.trim().split(/\s+/)) {
    const angle = ANGLE.exec(part);
    if (angle) degrees = Number(angle[1]) * DEGREES[angle[2] as keyof typeof DEGREES];
    else axis.push(part);
  }
  if (degrees === null || !Number.isFinite(degrees)) return null;
  if (axis.length === 0) return { x: 0, y: 0, z: 1, degrees };
  if (axis.length === 1) {
    const name = axis[0]?.toLowerCase();
    if (name !== 'x' && name !== 'y' && name !== 'z') return null;
    return { x: name === 'x' ? 1 : 0, y: name === 'y' ? 1 : 0, z: name === 'z' ? 1 : 0, degrees };
  }
  const [x, y, z] = axis.map(Number);
  if (axis.length !== 3 || ![x, y, z].every(Number.isFinite)) return null;
  return { x: x ?? 0, y: y ?? 0, z: z ?? 0, degrees };
}

/** The factors of a computed `scale` value (`2`, `-1 1`, `1 1 2`), null for none and for a value that is not one. */
export function scaleOf(value: string): { x: number; y: number; z: number } | null {
  if (PLAIN(value)) return null;
  const parts = value
    .trim()
    .split(/\s+/)
    .map((part) => (part.endsWith('%') ? Number(part.slice(0, -1)) / 100 : Number(part)));
  if (parts.length < 1 || parts.length > 3 || !parts.every(Number.isFinite)) return null;
  const x = parts[0] ?? 1;
  return { x, y: parts[1] ?? x, z: parts[2] ?? 1 };
}

/**
 * How far a box is drawn from where the flow put it, for one that is only moved: a `transform` that is a 2D move (or
 * none), a `translate` in pixels, no rotation and no scale. Null for any other transform. A moved box keeps its place
 * in the flow, so its margins are measured from where it would be without the move. A 3D matrix counts as a move where
 * it carries every point of the box's own plane in that plane, without scaling it: its only other terms act on depth
 * (the perspective the flyover gives its rows), which the box's own face does not have.
 */
export function movedBy(s: {
  transform: string;
  translate: string;
  rotate: string;
  scale: string;
}): { x: number; y: number } | null {
  if (!PLAIN(s.rotate) || !PLAIN(s.scale)) return null;
  let x = 0;
  let y = 0;
  if (!PLAIN(s.transform)) {
    const m = /^matrix\(1, 0, 0, 1, ([^,]+), ([^,]+)\)$/.exec(s.transform);
    const flat = m ? null : flatMove(s.transform);
    if (!m && !flat) return null;
    x += m ? Number(m[1]) : flat!.x;
    y += m ? Number(m[2]) : flat!.y;
  }
  if (!PLAIN(s.translate)) {
    const parts = s.translate.split(/\s+/);
    if (parts.length > 3 || !parts.every((part) => /^-?[\d.]+(e-?\d+)?px$/.test(part))) return null;
    if (Number.parseFloat(parts[2] ?? '0') !== 0) return null;
    x += Number.parseFloat(parts[0]!);
    y += Number.parseFloat(parts[1] ?? '0');
  }
  return Number.isFinite(x) && Number.isFinite(y) ? { x, y } : null;
}

/**
 * The move of a `matrix3d(...)` that carries the plane z = 0 into itself by a move alone, or null. Its sixteen terms
 * are written a column at a time: a point (x, y, 0) goes to (x + m41, y + m42, m13 x + m23 y + m43) over
 * m14 x + m24 y + m44, so those depth and divisor terms must be 0 and 1, and the rest of the first two columns those
 * of no turn. The third column's terms act on depth alone.
 */
function flatMove(transform: string): { x: number; y: number } | null {
  const m = /^matrix3d\((.*)\)$/.exec(transform);
  if (!m) return null;
  const t = m[1]!.split(',').map(Number);
  if (t.length !== 16 || !t.every(Number.isFinite)) return null;
  const [m11, m12, m13, m14, m21, m22, m23, m24, , , , , m41, m42, m43, m44] = t as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const plane = m11 === 1 && m12 === 0 && m21 === 0 && m22 === 1;
  const flat = m13 === 0 && m23 === 0 && m43 === 0 && m14 === 0 && m24 === 0 && m44 === 1;
  return plane && flat ? { x: m41, y: m42 } : null;
}

/** The turning part of a 3D transform: the nine terms of a DOMMatrix that carry no move and no perspective. */
export interface TurnTerms {
  m11: number;
  m12: number;
  m13: number;
  m21: number;
  m22: number;
  m23: number;
  m31: number;
  m32: number;
  m33: number;
}

/**
 * Whether a box under this transform shows its back to the viewer, which is when `backface-visibility: hidden` stops
 * a browser painting it. A picture of the page (an SVG image) paints it regardless. A mirror (`scaleX(-1)`) shows
 * the front, reversed. Perspective is left out: it changes the answer only for a box seen almost edge-on.
 */
export function showsBack(m: TurnTerms): boolean {
  const facing = m.m11 * m.m22 - m.m12 * m.m21;
  const handed =
    m.m11 * (m.m22 * m.m33 - m.m23 * m.m32) -
    m.m12 * (m.m21 * m.m33 - m.m23 * m.m31) +
    m.m13 * (m.m21 * m.m32 - m.m22 * m.m31);
  return facing * handed < -1e-9;
}

/**
 * Whether a box draws its content at the size it is laid out: no transform other than a move, no rotation, scale
 * or zoom. Inside any other box a distance measured on screen is not a distance in CSS pixels.
 */
export function keepsScale(s: { transform: string; rotate: string; scale: string; zoom: string }): boolean {
  const moved =
    s.transform === 'none' || s.transform === '' || /^matrix\(1, 0, 0, 1, [^,]+, [^,]+\)$/.test(s.transform);
  return moved && PLAIN(s.rotate) && PLAIN(s.scale) && (s.zoom === '' || s.zoom === '1' || s.zoom === 'normal');
}
