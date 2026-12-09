/**
 * Every ink element on the page, which of them are on screen, and the maths that copies each one's rectangle out of
 * the shared field. No three import: the entry and the tests read this module.
 *
 * A frame is one read pass (every visible element's getBoundingClientRect), then the render, then one write pass
 * (canvas resizes and drawImage copies): `runFrame` keeps that order, so the copies never force a second layout.
 */

export type InkTone = 'paper' | 'deep';

/** The detached field canvas: rows of the paper field, the deep field, then the hero's window. */
export interface FieldLayout {
  /** The viewport, CSS px. */
  vw: number;
  vh: number;
  /** How far the field reaches past each side of the viewport, CSS px (an element sliding in is already covered). */
  mx: number;
  my: number;
  /** Field px per CSS px. */
  scale: number;
  /** One tone's rows: the viewport plus margins at `scale`. */
  W: number;
  H: number;
  /** The most the hero window may take. */
  heroW: number;
  heroH: number;
  /** The canvas. */
  width: number;
  height: number;
  /** Each region's top row, counted from the canvas top (drawImage's origin; GL counts from the bottom). */
  rows: { paper: number; deep: number; hero: number };
}

export interface FieldOptions {
  scale: number;
  maxW: number;
  maxH: number;
  marginX: number;
  marginY: number;
  heroMaxW: number;
  heroMaxH: number;
}

/** A third of the viewport, at most 720 x 420 per tone; 10% of the width and 5% of the height past each side. */
export const FIELD_OPTIONS: FieldOptions = {
  scale: 0.33,
  maxW: 720,
  maxH: 420,
  marginX: 0.1,
  marginY: 0.05,
  heroMaxW: 1400,
  heroMaxH: 640,
};
/** The hero window's resolution: three quarters of its CSS size (capped by heroMaxW x heroMaxH). */
export const HERO_SCALE = 0.75;
/** The canvas sits this far inside the bleed: on the bleed's edge it leaves a hairline frame. */
export const CANVAS_INSET = 2;
/** The white (on deep, black) spread around each ink box, in em: glyph overhang stays inside it. */
export const BLEED_EM = 0.3;

export function fieldLayout(vw: number, vh: number, o: FieldOptions = FIELD_OPTIONS): FieldLayout {
  const w = Math.max(1, vw);
  const h = Math.max(1, vh);
  const mx = Math.round(w * o.marginX);
  const my = Math.round(h * o.marginY);
  const scale = Math.min(o.scale, o.maxW / (w + 2 * mx), o.maxH / (h + 2 * my));
  const W = Math.ceil((w + 2 * mx) * scale);
  const H = Math.ceil((h + 2 * my) * scale);
  const heroW = o.heroMaxW;
  const heroH = o.heroMaxH;
  return {
    vw: w,
    vh: h,
    mx,
    my,
    scale,
    W,
    H,
    heroW,
    heroH,
    width: Math.max(W, heroW),
    height: 2 * H + heroH,
    rows: { paper: 0, deep: H, hero: 2 * H },
  };
}

export interface Rect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** One drawImage: source in field px, destination in the copy canvas's backing px, and that canvas's size. */
export interface CopyOp {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
  dx: number;
  dy: number;
  dw: number;
  dh: number;
  /** The copy canvas's backing size. */
  cw: number;
  ch: number;
  /** True when part of the canvas lies past the field (that part is filled with the tone's middle colour). */
  partial: boolean;
}

/** The copy canvas's box in viewport px: the element's border box grown by the bleed, less the inset. */
export function canvasBox(rect: Rect, bleed: number, inset = CANVAS_INSET): Rect {
  return {
    left: rect.left - bleed + inset,
    top: rect.top - bleed + inset,
    width: rect.width + 2 * bleed - 2 * inset,
    height: rect.height + 2 * bleed - 2 * inset,
  };
}

/**
 * Where one element's copy comes from in the field and where it lands in its own canvas. The canvas covers the
 * element plus its bleed, less the inset; its backing store is that box at the field's scale (CSS upscales it; the
 * glyph edges stay sharp because they are the DOM text). The part of the box outside the field is left out. Null when
 * nothing of it is inside the field.
 */
export function copyRect(rect: Rect, bleed: number, L: FieldLayout, tone: InkTone, inset = CANVAS_INSET): CopyOp | null {
  const box = canvasBox(rect, bleed, inset);
  if (box.width <= 0 || box.height <= 0) return null;
  const s = L.scale;
  const cw = Math.max(1, Math.round(box.width * s));
  const ch = Math.max(1, Math.round(box.height * s));
  const x0 = Math.max(box.left, -L.mx);
  const x1 = Math.min(box.left + box.width, L.vw + L.mx);
  const y0 = Math.max(box.top, -L.my);
  const y1 = Math.min(box.top + box.height, L.vh + L.my);
  if (x1 <= x0 || y1 <= y0) return null;
  const kx = cw / box.width;
  const ky = ch / box.height;
  return {
    sx: (x0 + L.mx) * s,
    sy: L.rows[tone] + (y0 + L.my) * s,
    sw: (x1 - x0) * s,
    sh: (y1 - y0) * s,
    dx: (x0 - box.left) * kx,
    dy: (y0 - box.top) * ky,
    dw: (x1 - x0) * kx,
    dh: (y1 - y0) * ky,
    cw,
    ch,
    partial: x0 > box.left || y0 > box.top || x1 < box.left + box.width || y1 < box.top + box.height,
  };
}

/** The hero's own window: the camera's view offset (in the field's virtual viewport) and the region it renders to. */
export interface HeroOp {
  /** For camera.setViewOffset(fullW, fullH, x, y, w, h). */
  full: { w: number; h: number };
  view: Rect;
  /** The rendered region (top-left origin) and the copy canvas's backing size: the same numbers. */
  sx: number;
  sy: number;
  cw: number;
  ch: number;
}

export function heroRect(rect: Rect, bleed: number, L: FieldLayout, inset = CANVAS_INSET): HeroOp | null {
  const box = canvasBox(rect, bleed, inset);
  if (box.width <= 0 || box.height <= 0) return null;
  const k = Math.min(HERO_SCALE, L.heroW / box.width, L.heroH / box.height);
  return {
    full: { w: L.vw + 2 * L.mx, h: L.vh + 2 * L.my },
    view: { left: box.left + L.mx, top: box.top + L.my, width: box.width, height: box.height },
    sx: 0,
    sy: L.rows.hero,
    cw: Math.max(1, Math.round(box.width * k)),
    ch: Math.max(1, Math.round(box.height * k)),
  };
}

/**
 * One frame, in the only order that does not thrash layout: measure every entry, then render once, then paint every
 * entry. `measure` may return null to skip an entry.
 */
export function runFrame<E, M, R>(
  entries: Iterable<E>,
  measure: (e: E) => M | null,
  render: (measured: ReadonlyArray<readonly [E, M]>) => R,
  paint: (e: E, m: M, r: R) => void,
): R {
  const measured: Array<readonly [E, M]> = [];
  for (const e of entries) {
    const m = measure(e);
    if (m !== null) measured.push([e, m]);
  }
  const r = render(measured);
  for (const [e, m] of measured) paint(e, m, r);
  return r;
}

/* ── is the element's blend safe? ─────────────────────────────────────────────────────────────────────────────── */

/** The computed properties that decide whether an ancestor isolates the heading's blend from its ground. */
export interface PaintStyle {
  position?: string;
  zIndex?: string;
  opacity?: string;
  transform?: string;
  translate?: string;
  rotate?: string;
  scale?: string;
  filter?: string;
  backdropFilter?: string;
  perspective?: string;
  isolation?: string;
  mixBlendMode?: string;
  clipPath?: string;
  maskImage?: string;
  contain?: string;
  contentVisibility?: string;
  willChange?: string;
  viewTransitionName?: string;
  backgroundColor?: string;
  backgroundImage?: string;
  /** The parent's display: a flex or grid item with a z-index is a stacking context. */
  parentDisplay?: string;
}

const set = (v: string | undefined, none = 'none') => v !== undefined && v !== '' && v !== none;

/** True when an element with this style starts a stacking context (and so an isolated blend group). */
export function createsStackingContext(s: PaintStyle): boolean {
  const pos = s.position ?? 'static';
  if (pos === 'fixed' || pos === 'sticky') return true;
  const z = s.zIndex ?? 'auto';
  if (z !== 'auto' && (pos !== 'static' || /flex|grid/.test(s.parentDisplay ?? ''))) return true;
  if (s.opacity !== undefined && s.opacity !== '' && parseFloat(s.opacity) < 1) return true;
  if (set(s.transform) || set(s.translate) || set(s.rotate) || set(s.scale)) return true;
  if (set(s.filter) || set(s.backdropFilter) || set(s.perspective)) return true;
  if (s.isolation === 'isolate') return true;
  if (set(s.mixBlendMode, 'normal')) return true;
  if (set(s.clipPath) || set(s.maskImage)) return true;
  if (/paint|layout|strict|content/.test(s.contain ?? '')) return true;
  if (s.contentVisibility === 'auto') return true;
  if (/transform|translate|rotate|scale|opacity|filter|isolation|mix-blend-mode|clip-path|mask|perspective|contain/.test(s.willChange ?? '')) return true;
  if (set(s.viewTransitionName)) return true;
  return false;
}

/** True when the element paints an opaque ground of its own. */
export function paintsGround(s: PaintStyle): boolean {
  if (set(s.backgroundImage)) return true;
  const bg = (s.backgroundColor ?? '').trim();
  if (!bg || bg === 'transparent') return false;
  const m = /^rgba?\(([^)]*)\)$/.exec(bg);
  if (!m) return true;
  const parts = m[1].replace('/', ' ').split(/[\s,]+/).filter(Boolean);
  if (parts.length < 4) return true;
  const a = parts[3].endsWith('%') ? parseFloat(parts[3]) / 100 : parseFloat(parts[3]);
  return a >= 0.999;
}

/**
 * The heading's group multiplies (on deep: screens) onto whatever its nearest isolating ancestor has painted below it.
 * If that ancestor (a sticky frame, a transformed column, a clipped wipe) paints no ground of its own and nothing
 * between paints one, the backdrop is transparent and the white (black) box would show. `chain` runs from the
 * element's parent up to the root. True when the blend lands on a painted ground.
 */
export function blendSafe(chain: readonly PaintStyle[]): boolean {
  for (const s of chain) {
    if (paintsGround(s)) return true;
    if (createsStackingContext(s)) return false;
  }
  return true;
}

/* ── the element set ──────────────────────────────────────────────────────────────────────────────────────────── */

export interface InkEntry {
  el: HTMLElement;
  tone: InkTone;
  hero: boolean;
  visible: boolean;
  /** 0.3em in px, read on registration and on resize. */
  bleed: number;
  /** null until checked. */
  safe: boolean | null;
  canvas: HTMLCanvasElement | null;
  ctx: CanvasRenderingContext2D | null;
  /** True once its canvas holds a copy and `data-rc-live` is set. */
  live: boolean;
}

const entries = new Set<InkEntry>();
const listeners = new Set<() => void>();
let io: IntersectionObserver | null = null;
const byEl = new WeakMap<Element, InkEntry>();

function emit() {
  for (const fn of listeners) fn();
}

/** Called when an entry is added, removed or changes visibility. */
export function onRegistryChange(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

function observer(): IntersectionObserver | null {
  if (io || typeof IntersectionObserver === 'undefined') return io;
  io = new IntersectionObserver(
    (records) => {
      let changed = false;
      for (const r of records) {
        const e = byEl.get(r.target);
        if (e && e.visible !== r.isIntersecting) {
          e.visible = r.isIntersecting;
          changed = true;
        }
      }
      if (changed) emit();
    },
    // The field's own margins: an element is copied before it slides on screen.
    { rootMargin: '5% 10% 5% 10%' },
  );
  return io;
}

/** The tone of the panel an element sits in, when the author did not say. */
export function detectTone(el: Element): InkTone {
  const host = el.closest('.rc-tone-deep, .rc-tone-paper, .rc-tone-tint, [data-tone]');
  if (!host) return 'paper';
  if (host.classList.contains('rc-tone-deep')) return 'deep';
  return host.getAttribute('data-tone') === 'deep' ? 'deep' : 'paper';
}

function readBleed(el: HTMLElement): number {
  const fs = parseFloat(getComputedStyle(el).fontSize);
  return Number.isFinite(fs) ? fs * BLEED_EM : 16 * BLEED_EM;
}

function styleChain(el: HTMLElement): PaintStyle[] {
  const out: PaintStyle[] = [];
  for (let n = el.parentElement; n; n = n.parentElement) {
    const cs = getComputedStyle(n);
    const parent = n.parentElement;
    out.push({
      position: cs.position,
      zIndex: cs.zIndex,
      opacity: cs.opacity,
      transform: cs.transform,
      translate: cs.translate,
      rotate: cs.rotate,
      scale: cs.scale,
      filter: cs.filter,
      backdropFilter: cs.backdropFilter,
      perspective: cs.perspective,
      isolation: cs.isolation,
      mixBlendMode: cs.mixBlendMode,
      clipPath: cs.clipPath,
      maskImage: cs.maskImage,
      contain: cs.contain,
      contentVisibility: cs.getPropertyValue('content-visibility'),
      willChange: cs.willChange,
      viewTransitionName: cs.getPropertyValue('view-transition-name'),
      backgroundColor: cs.backgroundColor,
      backgroundImage: cs.backgroundImage,
      parentDisplay: parent ? getComputedStyle(parent).display : undefined,
    });
    // Nothing above the first painted ground matters to the blend.
    if (paintsGround(out[out.length - 1])) break;
  }
  return out;
}

export function register(el: HTMLElement, opts: { tone?: InkTone; hero?: boolean }): InkEntry {
  const tone = opts.tone ?? detectTone(el);
  const entry: InkEntry = {
    el,
    tone,
    hero: Boolean(opts.hero),
    visible: false,
    bleed: readBleed(el),
    safe: null,
    canvas: null,
    ctx: null,
    live: false,
  };
  el.setAttribute('data-rc-tone', tone);
  entries.add(entry);
  byEl.set(el, entry);
  observer()?.observe(el);
  emit();
  return entry;
}

export function unregister(entry: InkEntry): void {
  io?.unobserve(entry.el);
  entries.delete(entry);
  byEl.delete(entry.el);
  setLive(entry, false);
  entry.canvas = null;
  entry.ctx = null;
  emit();
}

export function registered(): ReadonlySet<InkEntry> {
  return entries;
}

export function anyVisible(): boolean {
  for (const e of entries) if (e.visible) return true;
  return false;
}

/** Re-reads every bleed and re-checks every blend (after a resize). */
export function remeasure(): void {
  for (const e of entries) {
    e.bleed = readBleed(e.el);
    e.safe = null;
  }
}

/** Whether the entry can show live ink: checked once (and after each resize), then cached. */
export function checkSafe(e: InkEntry): boolean {
  if (e.safe === null) e.safe = blendSafe(styleChain(e.el));
  return e.safe;
}

/** The entry's copy canvas, found as the element's own `.rc-ink-cv` child (Ink renders it once ink is armed). */
export function canvasOf(e: InkEntry): CanvasRenderingContext2D | null {
  if (e.canvas && e.canvas.parentElement === e.el && e.ctx) return e.ctx;
  const cv = e.el.querySelector<HTMLCanvasElement>(':scope > canvas.rc-ink-cv');
  e.canvas = cv;
  e.ctx = cv ? cv.getContext('2d', { alpha: false }) : null;
  return e.ctx;
}

export function setLive(e: InkEntry, on: boolean): void {
  if (e.live === on) return;
  e.live = on;
  if (on) e.el.setAttribute('data-rc-live', '');
  else e.el.removeAttribute('data-rc-live');
}

/** Every element back to the CSS state (the field failed or ink was switched off). */
export function clearLive(): void {
  for (const e of entries) setLive(e, false);
}

/* ── armed: whether Ink elements render their copy canvas ─────────────────────────────────────────────────────── */

let armed = false;
const armedListeners = new Set<() => void>();
export const armedStore = {
  get: (): boolean => armed,
  set(v: boolean): void {
    if (armed === v) return;
    armed = v;
    for (const fn of armedListeners) fn();
  },
  subscribe(fn: () => void): () => void {
    armedListeners.add(fn);
    return () => {
      armedListeners.delete(fn);
    };
  },
};
