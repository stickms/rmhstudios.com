/** CSS generators: box shadows, gradients, border radius, flexbox and fluid `clamp()` sizes. */

import { parseColor } from '@/lib/toolbox/contrast';

const trim = (n: number, places = 4) => String(Number(n.toFixed(places)));

/** A colour with an opacity (0 to 100) as `rgba()`, or the original text when it is not a colour. */
export function withOpacity(color: string, opacityPercent: number): string {
  const rgb = parseColor(color);
  if (!rgb) return color;
  return opacityPercent >= 100 ? color : `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${trim(opacityPercent / 100, 2)})`;
}

export interface ShadowLayer {
  x: number;
  y: number;
  blur: number;
  spread: number;
  color: string;
  opacity: number;
  inset: boolean;
}

export function boxShadow(layers: readonly ShadowLayer[]): string {
  if (layers.length === 0) return 'none';
  return layers
    .map((l) => `${l.inset ? 'inset ' : ''}${l.x}px ${l.y}px ${l.blur}px ${l.spread}px ${withOpacity(l.color, l.opacity)}`)
    .join(', ');
}

export type GradientKind = 'linear' | 'radial' | 'conic';

export interface GradientStop {
  color: string;
  /** 0 to 100. */
  position: number;
}

export function gradient(kind: GradientKind, angle: number, stops: readonly GradientStop[]): string {
  const list = [...stops].sort((a, b) => a.position - b.position).map((s) => `${s.color} ${trim(s.position, 1)}%`).join(', ');
  switch (kind) {
    case 'linear':
      return `linear-gradient(${trim(angle, 1)}deg, ${list})`;
    case 'radial':
      return `radial-gradient(circle, ${list})`;
    case 'conic':
      return `conic-gradient(from ${trim(angle, 1)}deg, ${list})`;
  }
}

export interface Corners {
  topLeft: number;
  topRight: number;
  bottomRight: number;
  bottomLeft: number;
}

/** The shortest `border-radius` value for the four corners. */
export function borderRadius(c: Corners, unit: 'px' | '%'): string {
  const v = [c.topLeft, c.topRight, c.bottomRight, c.bottomLeft].map((n) => `${trim(n)}${n === 0 ? '' : unit}`);
  const [tl, tr, br, bl] = v as [string, string, string, string];
  if (tl === tr && tr === br && br === bl) return tl;
  if (tl === br && tr === bl) return `${tl} ${tr}`;
  if (tr === bl) return `${tl} ${tr} ${br}`;
  return `${tl} ${tr} ${br} ${bl}`;
}

export interface FluidInput {
  /** The size at the smallest viewport, in px. */
  minPx: number;
  maxPx: number;
  /** The viewport widths those sizes apply at, in px. */
  minViewport: number;
  maxViewport: number;
  /** The root font size, in px. */
  rootPx: number;
}

/** A `clamp()` that scales linearly between two viewport widths. Null when the range is empty. */
export function fluidClamp(i: FluidInput): string | null {
  if (!(i.maxViewport > i.minViewport) || !(i.rootPx > 0)) return null;
  const slope = (i.maxPx - i.minPx) / (i.maxViewport - i.minViewport);
  const intercept = i.minPx - slope * i.minViewport;
  const rem = (px: number) => `${trim(px / i.rootPx)}rem`;
  const preferred = `${trim(intercept / i.rootPx)}rem ${slope < 0 ? '-' : '+'} ${trim(Math.abs(slope) * 100)}vw`;
  const [lo, hi] = i.minPx <= i.maxPx ? [i.minPx, i.maxPx] : [i.maxPx, i.minPx];
  return `clamp(${rem(lo)}, ${preferred}, ${rem(hi)})`;
}

export interface FlexOptions {
  direction: 'row' | 'row-reverse' | 'column' | 'column-reverse';
  wrap: 'nowrap' | 'wrap' | 'wrap-reverse';
  justify: 'flex-start' | 'center' | 'flex-end' | 'space-between' | 'space-around' | 'space-evenly';
  align: 'stretch' | 'flex-start' | 'center' | 'flex-end' | 'baseline';
  gap: number;
}

export function flexCss(o: FlexOptions): string {
  const lines = ['display: flex;'];
  if (o.direction !== 'row') lines.push(`flex-direction: ${o.direction};`);
  if (o.wrap !== 'nowrap') lines.push(`flex-wrap: ${o.wrap};`);
  if (o.justify !== 'flex-start') lines.push(`justify-content: ${o.justify};`);
  if (o.align !== 'stretch') lines.push(`align-items: ${o.align};`);
  if (o.gap > 0) lines.push(`gap: ${trim(o.gap)}px;`);
  return lines.join('\n');
}
