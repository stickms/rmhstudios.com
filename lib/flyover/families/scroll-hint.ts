/**
 * The scroll hint (Sprint 16, 08, FR-3; REF-E24): a double chevron beside the surface's first row, drawn on the sheet
 * in the margin lane while the page is within a quarter of a viewport of its top, fading out as the page scrolls. It is
 * decorative (the layer is `aria-hidden`) and asks the lane for room like every other mark (P-7): without a slot it is
 * not drawn. Settled at the top, or scrolled past, a frame compares two numbers.
 */
import type { DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginSlot } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';

/** The hint shows while `scrollY` is under this share of the viewport's height, fading to nothing at it. */
export const HINT_UNTIL = 0.25;
export const HINT_SIZE = 28;
const PRIORITY = 60;

/** 0..1: how much of the hint shows at this scroll. */
export function hintOpacity(scrollY: number, h: number, rise = 1): number {
  const fade = 1 - Math.min(1, Math.max(0, scrollY / (HINT_UNTIL * h)));
  return Math.min(1, Math.max(0, fade * rise));
}

/** The chevron pair's path in a `HINT_SIZE` box: two stacked chevrons, pointing down. */
export function chevronPath(size: number = HINT_SIZE): string {
  const c = size / 2;
  const half = size * 0.28;
  const rise = size * 0.2;
  const a = size * 0.24;
  const b = a + size * 0.26;
  return `M${c - half} ${a}l${half} ${rise}l${half} ${-rise}M${c - half} ${b}l${half} ${rise}l${half} ${-rise}`;
}

/** The hint's top, document px: just under the head, where the first row begins. */
export function hintTop(f: FrameContext): number {
  let top = Number.POSITIVE_INFINITY;
  for (const p of f.planes) if (p.kind === 'row' && p.rect.y < top) top = p.rect.y;
  return (Number.isFinite(top) ? top : f.strip.top + 40) + 6;
}

const SVG_NS = 'http://www.w3.org/2000/svg';
let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
let slot: MarginSlot | null = null;
let plane: DrawingPlane | null = null;
let lastOpacity = -1;
let asked = false;

function release(): void {
  slot?.release();
  plane?.remove();
  slot = null;
  plane = null;
  lastOpacity = -1;
}

function ask(c: FamilyContext, f: FrameContext): void {
  const y = hintTop(f);
  slot = c.margins.reserve({
    family: 'scroll-hint',
    side: 'either',
    y,
    h: HINT_SIZE,
    w: HINT_SIZE,
    priority: PRIORITY,
  });
  asked = true;
}

function show(c: FamilyContext, f: FrameContext, opacity: number): void {
  const r = slot?.rect;
  const hidden =
    !slot || !r || r.w < HINT_SIZE || guard?.blocked('hint', f, { x: r.x, y: r.y, w: HINT_SIZE, h: HINT_SIZE });
  if (!slot || !r || hidden) {
    if (plane) (plane.el as HTMLElement).style.display = 'none';
    return;
  }
  const rect = { x: r.x + (r.w - HINT_SIZE) / 2, y: r.y, w: HINT_SIZE, h: HINT_SIZE };
  if (!plane) {
    plane = c.plane({ layer: 'margin', kind: 'svg', rect });
    const el = plane.el as SVGSVGElement;
    (el as unknown as HTMLElement).style.transform = f.geometry.planeMatrix(
      rect,
      { lift: 0, stand: 0, yaw: 0, raise: 0 },
      f.cam,
      f.vp,
    );
    el.setAttribute('class', 'fly-plane fly-sh');
    el.setAttribute('data-fly-name', c.labels['rulers-scroll-hint'] ?? '');
    const path = el.ownerDocument.createElementNS(SVG_NS, 'path');
    path.setAttribute('class', 'fly-sh-chevron');
    path.setAttribute('d', chevronPath());
    el.appendChild(path);
  } else if (plane.rect.x !== rect.x || plane.rect.y !== rect.y) plane.setRect(rect);
  (plane.el as HTMLElement).style.display = '';
  (plane.el as HTMLElement).style.opacity = String(opacity);
  lastOpacity = opacity;
}

export const family: DrawingFamily = {
  id: 'scroll-hint',
  minTier: 0,
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
  },
  layout(f) {
    guard?.sample(f.vp.h);
    // The picture changed: ask again (the first row may have moved, or room may have appeared).
    release();
    asked = false;
  },
  frame(f) {
    const c = ctx;
    if (!c) return false;
    const opacity = hintOpacity(f.vp.scrollY, f.vp.h, f.cam.rise);
    if (opacity <= 0) {
      if (slot || plane) release();
      asked = false;
      return false;
    }
    if (!asked) ask(c, f);
    if (opacity !== lastOpacity || !plane) show(c, f, opacity);
    return false;
  },
  unmount() {
    release();
    asked = false;
    guard = null;
    ctx = null;
  },
};
