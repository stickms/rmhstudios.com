/**
 * The client side of the glass: which mode the page is in, the filters in the shared `<defs>`, and which controls get
 * one. Client-only in effect (nothing here runs at import; every DOM touch is inside a function called from an
 * effect). No frame loop: work happens when a control mounts, resizes, enters or leaves the screen, or the mode changes.
 *
 * Budget: at most `MAX_LIVE` controls refract at once, chosen among the ones on screen by preset priority (bars, then
 * controls in the top bar or rail, then CTAs, then chips) and then by mount order. The rest keep the frosted look, which is
 * what the CSS falls back to whenever `--rc-glass-filter` is unset. At most `MAX_FILTERS` `<filter>`s are kept; an
 * unused one is dropped oldest first.
 *
 * The filter chain follows shuding/liquid-glass (MIT, (c) 2025 Shu Ding); the per-channel aberration passes follow
 * rdev/liquid-glass-react (MIT, (c) 2025 Max Rovensky). Notices in glass/LICENSE-liquid-glass.md.
 */
import { BAR_MAP_WIDTH, GLASS_PRESETS, bezelMap, glassKey } from './displacement';
import type { GlassPreset, Radii } from './displacement';

export type GlassMode = 'pending' | 'frost' | 'refract';

/** Controls refracting at once, across the page (rail 3, top bar 2, about 7 in the page). */
export const MAX_LIVE = 12;
/** Filters kept in the shared defs, in use or not. */
export const MAX_FILTERS = 24;

const SVG_NS = 'http://www.w3.org/2000/svg';

interface Entry {
  el: HTMLElement;
  preset: GlassPreset;
  order: number;
  /** Preset priority, less 0.5 for a control in the top bar or the rail: chrome is always on screen. */
  rank: number;
  visible: boolean;
  w: number;
  h: number;
  radii: Radii;
  /** The filter key it holds, if live. */
  held: string | null;
}

interface FilterRec {
  id: string;
  node: SVGFilterElement;
  refs: number;
  used: number;
}

const state = {
  mode: 'pending' as GlassMode,
  defs: null as SVGDefsElement | null,
  entries: new Map<HTMLElement, Entry>(),
  filters: new Map<string, FilterRec>(),
  order: 0,
  tick: 0,
  queued: false,
  ro: null as ResizeObserver | null,
  io: null as IntersectionObserver | null,
};

export function glassMode(): GlassMode {
  return state.mode;
}

/** Called by GlassFilters: the defs element to write filters into (null on unmount) and the decided mode. */
export function setGlassHost(defs: SVGDefsElement | null, mode: GlassMode): void {
  state.defs = defs;
  state.mode = defs ? mode : 'pending';
  if (!defs) {
    for (const rec of state.filters.values()) rec.node.remove();
    state.filters.clear();
    for (const e of state.entries.values()) {
      e.held = null;
      unmark(e.el);
    }
  }
  schedule();
}

/** Live counts, for tests and the scratch checks. */
export function glassStats(): { entries: number; live: number; filters: number; mode: GlassMode } {
  let live = 0;
  for (const e of state.entries.values()) if (e.held) live++;
  return { entries: state.entries.size, live, filters: state.filters.size, mode: state.mode };
}

function px(v: string): number {
  const n = parseFloat(v);
  return Number.isFinite(n) ? n : 0;
}

function readRadii(el: HTMLElement): Radii {
  const cs = getComputedStyle(el);
  return [
    px(cs.borderTopLeftRadius),
    px(cs.borderTopRightRadius),
    px(cs.borderBottomRightRadius),
    px(cs.borderBottomLeftRadius),
  ];
}

function dpr(): number {
  return Math.min(2, Math.max(1, window.devicePixelRatio || 1));
}

function observers(): { ro: ResizeObserver; io: IntersectionObserver } {
  if (!state.ro) {
    state.ro = new ResizeObserver((records) => {
      for (const r of records) {
        const e = state.entries.get(r.target as HTMLElement);
        if (!e) continue;
        const box = r.borderBoxSize?.[0];
        e.w = box ? box.inlineSize : (r.target as HTMLElement).offsetWidth;
        e.h = box ? box.blockSize : (r.target as HTMLElement).offsetHeight;
        // borderBoxSize is logical; in a horizontal writing mode inline is the width.
        e.radii = readRadii(e.el);
      }
      schedule();
    });
  }
  if (!state.io) {
    state.io = new IntersectionObserver(
      (records) => {
        for (const r of records) {
          const e = state.entries.get(r.target as HTMLElement);
          if (e) e.visible = r.isIntersecting;
        }
        schedule();
      },
      { rootMargin: '32px' },
    );
  }
  return { ro: state.ro, io: state.io };
}

/** Start managing a control. Returns the function that stops it. */
export function registerGlass(el: HTMLElement, preset: GlassPreset): () => void {
  const { ro, io } = observers();
  const entry: Entry = {
    el,
    preset,
    order: state.order++,
    rank: GLASS_PRESETS[preset].priority - (el.closest('.rc-top, .rc-rail') ? 0.5 : 0),
    visible: false,
    w: el.offsetWidth,
    h: el.offsetHeight,
    radii: readRadii(el),
    held: null,
  };
  state.entries.set(el, entry);
  ro.observe(el);
  io.observe(el);
  return () => {
    ro.unobserve(el);
    io.unobserve(el);
    release(entry);
    unmark(el);
    state.entries.delete(el);
    schedule();
  };
}

function schedule(): void {
  if (state.queued) return;
  state.queued = true;
  queueMicrotask(() => {
    state.queued = false;
    allocate();
  });
}

function unmark(node: HTMLElement): void {
  node.style.removeProperty('--rc-glass-filter');
  node.removeAttribute('data-rc-glass-live');
}

function release(e: Entry): void {
  if (!e.held) return;
  const rec = state.filters.get(e.held);
  if (rec) rec.refs--;
  e.held = null;
}

function allocate(): void {
  const on = state.mode === 'refract' && state.defs !== null;
  const ranked = [...state.entries.values()]
    .filter((e) => on && e.visible && e.w >= 8 && e.h >= 8)
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .slice(0, MAX_LIVE);
  const live = new Set(ranked);
  const ratio = on ? dpr() : 1;
  for (const e of state.entries.values()) {
    if (!live.has(e)) {
      if (e.held) {
        release(e);
        unmark(e.el);
      }
      continue;
    }
    const key = glassKey(e.w, e.h, e.radii, e.preset, ratio);
    if (e.held === key) continue;
    release(e);
    const rec = ensureFilter(key, e, ratio);
    rec.refs++;
    rec.used = ++state.tick;
    e.held = key;
    e.el.style.setProperty('--rc-glass-filter', `url(#${rec.id})`);
    e.el.setAttribute('data-rc-glass-live', '');
  }
  prune();
}

function prune(): void {
  if (state.filters.size <= MAX_FILTERS) return;
  const idle = [...state.filters.entries()].filter(([, r]) => r.refs <= 0).sort((a, b) => a[1].used - b[1].used);
  for (const [key, rec] of idle) {
    if (state.filters.size <= MAX_FILTERS) break;
    rec.node.remove();
    state.filters.delete(key);
  }
}

function mapUrl(w: number, h: number, radii: Radii, preset: GlassPreset, ratio: number): string {
  const p = GLASS_PRESETS[preset];
  const map = bezelMap({ width: w, height: h, radius: radii, bezel: p.bezel(h), dpr: ratio, edges: p.edges });
  const canvas = document.createElement('canvas');
  canvas.width = map.width;
  canvas.height = map.height;
  const ctx = canvas.getContext('2d');
  if (!ctx) return '';
  const img = ctx.createImageData(map.width, map.height);
  img.data.set(map.data);
  ctx.putImageData(img, 0, 0);
  return canvas.toDataURL('image/png');
}

function svgEl<K extends keyof SVGElementTagNameMap>(
  tag: K,
  attrs: Record<string, string | number>,
): SVGElementTagNameMap[K] {
  const n = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) n.setAttribute(k, String(v));
  return n;
}

const CHANNEL = {
  r: '1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0',
  g: '0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0',
  b: '0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0',
};

/**
 * One filter: frost (blur of the backdrop), the map, the displacement (optionally once per channel, recombined with
 * screen), then saturation. userSpaceOnUse throughout, origin at the element's border box. A bar's filter is as long
 * as any screen and its map is stretched along it.
 */
function ensureFilter(key: string, e: Entry, ratio: number): FilterRec {
  const have = state.filters.get(key);
  if (have) return have;
  const p = GLASS_PRESETS[e.preset];
  const bar = p.edges !== 'all';
  // The key's bucketed size: the filter and its map always cover the element.
  const m = /-(\d+)x(\d+)-/.exec(key);
  const w = bar ? 16384 : Number(m?.[1] ?? Math.ceil(e.w));
  const h = Number(m?.[2] ?? Math.ceil(e.h));
  const id = `rc-glass-${key}`;
  const f = svgEl('filter', {
    id,
    x: 0,
    y: 0,
    width: w,
    height: h,
    filterUnits: 'userSpaceOnUse',
    primitiveUnits: 'userSpaceOnUse',
    'color-interpolation-filters': 'sRGB',
  });
  const href = mapUrl(bar ? BAR_MAP_WIDTH : w, h, e.radii, e.preset, ratio);
  f.append(
    svgEl('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: p.frost, edgeMode: 'duplicate', result: 'soft' }),
  );
  f.append(svgEl('feImage', { href, x: 0, y: 0, width: w, height: h, preserveAspectRatio: 'none', result: 'map' }));
  const disp = (scale: number, result: string) =>
    svgEl('feDisplacementMap', { in: 'soft', in2: 'map', scale, xChannelSelector: 'R', yChannelSelector: 'G', result });
  if (p.aberration > 0) {
    const parts: Array<[keyof typeof CHANNEL, number]> = [
      ['r', p.scale],
      ['g', p.scale * (1 + p.aberration)],
      ['b', p.scale * (1 + 2 * p.aberration)],
    ];
    for (const [c, s] of parts) {
      f.append(disp(s, `d${c}`));
      f.append(svgEl('feColorMatrix', { in: `d${c}`, type: 'matrix', values: CHANNEL[c], result: c }));
    }
    f.append(svgEl('feBlend', { in: 'r', in2: 'g', mode: 'screen', result: 'rg' }));
    f.append(svgEl('feBlend', { in: 'rg', in2: 'b', mode: 'screen', result: 'bent' }));
  } else {
    f.append(disp(p.scale, 'bent'));
  }
  f.append(svgEl('feColorMatrix', { in: 'bent', type: 'saturate', values: p.saturate }));
  state.defs!.append(f);
  const rec: FilterRec = { id, node: f, refs: 0, used: 0 };
  state.filters.set(key, rec);
  return rec;
}
