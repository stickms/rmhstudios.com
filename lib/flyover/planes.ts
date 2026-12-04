/**
 * Plane discovery, measuring and posing (FR-5, FR-6a; plan §The plane model).
 *
 * The main column is partitioned into content planes: walk its element children; an element is a plane if it matches a
 * plane selector or is a leaf block, or has inline content of its own, or is no taller than `PLANE_MAX_H` viewport
 * heights; otherwise descend. An element whose painted box is empty or clipped away is skipped; one that already carries
 * a `transform` the engine did not write (a virtualiser's `translateY` wrapper) is never a plane and is descended into;
 * `data-fly="none"` is never a plane and never descended (it stays flat).
 *
 * Reads happen only in `measure()` and `runQueued()` (the frame's read phase): every transform the engine wrote is
 * cleared first, then everything is read, and only then does the write phase pose the planes again, so layout is never
 * forced between writes. Planes inside the window (`WINDOW_ABOVE` / `WINDOW_BELOW` viewport heights around the scroll
 * position) are posed with `geometry.planeMatrix`; one that leaves it has every write taken back.
 *
 * Framework-free and DOM-light: the partition reads the DOM only through `Probe`, so it is tested on synthetic trees.
 */
import { PLANE_MAX_H, REMEASURE_BUSY_MS, REMEASURE_IDLE_MS, WINDOW_ABOVE, WINDOW_BELOW } from './constants';
import { StyleSaver } from './styles';
import type {
  Band,
  BandSource,
  Camera,
  ChildPlane,
  DocRect,
  Geometry,
  Plane,
  PlaneKind,
  Strip,
  Viewport,
} from './types';

// ── The probe: everything the partition reads from the page ─────────────────────────────────────────────────────────

export interface Probe {
  /** Document rect of the painted box with no flyover transform on it; null when empty, clipped away or hidden. */
  rect(el: HTMLElement): DocRect | null;
  /** `display: contents`: no box of its own, so its children are the candidates. */
  isContents(el: HTMLElement): boolean;
  /** The element carries a `transform` the engine did not write. */
  foreignTransform(el: HTMLElement): boolean;
  /** What the element paints for itself: 'background', 'border', 'outline', '::before', '::after'. */
  paints(el: HTMLElement): string[];
  /** The content box of the reading column, document px. */
  contentBox(el: HTMLElement): Strip | null;
  /** Computed `overflow` is `visible` on both axes. */
  overflowVisible(el: HTMLElement): boolean;
}

export function domProbe(win: Window): Probe {
  return {
    rect(el) {
      const r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) return null;
      const cs = win.getComputedStyle(el);
      if (cs.visibility === 'hidden') return null;
      if (
        (cs.position === 'absolute' || cs.position === 'fixed') &&
        ((r.width <= 1 && r.height <= 1) || (cs.clip !== 'auto' && cs.clip !== ''))
      ) {
        return null;
      }
      return { x: r.left + win.scrollX, y: r.top + win.scrollY, w: r.width, h: r.height };
    },
    isContents: (el) => win.getComputedStyle(el).display === 'contents',
    foreignTransform: (el) => {
      const t = win.getComputedStyle(el).transform;
      return t !== 'none' && t !== '';
    },
    paints(el) {
      const cs = win.getComputedStyle(el);
      const out: string[] = [];
      const bg = cs.backgroundColor;
      if (
        (bg !== '' && bg !== 'transparent' && !/^rgba\(\s*\d+,\s*\d+,\s*\d+,\s*0\s*\)$/.test(bg)) ||
        (cs.backgroundImage !== 'none' && cs.backgroundImage !== '')
      ) {
        out.push('background');
      }
      const sides = ['Top', 'Right', 'Bottom', 'Left'] as const;
      if (
        sides.some(
          (s) =>
            cs.getPropertyValue(`border-${s.toLowerCase()}-style`) !== 'none' &&
            parseFloat(cs.getPropertyValue(`border-${s.toLowerCase()}-width`)) > 0,
        )
      ) {
        out.push('border');
      }
      if (cs.outlineStyle !== 'none' && parseFloat(cs.outlineWidth) > 0) out.push('outline');
      for (const pseudo of ['::before', '::after'] as const) {
        const c = win.getComputedStyle(el, pseudo).content;
        if (c !== 'none' && c !== 'normal' && c !== '') out.push(pseudo);
      }
      return out;
    },
    contentBox(el) {
      const r = el.getBoundingClientRect();
      if (r.width <= 0 && r.height <= 0) return null;
      const cs = win.getComputedStyle(el);
      const pad = (side: string): number => parseFloat(cs.getPropertyValue(`padding-${side}`)) || 0;
      return {
        left: r.left + win.scrollX + pad('left'),
        right: r.right + win.scrollX - pad('right'),
        top: r.top + win.scrollY + pad('top'),
        bottom: r.bottom + win.scrollY - pad('bottom'),
      };
    },
    overflowVisible(el) {
      const cs = win.getComputedStyle(el);
      return cs.overflowX === 'visible' && cs.overflowY === 'visible';
    },
  };
}

// ── The partition (pure over a Probe) ───────────────────────────────────────────────────────────────────────────────

export interface Candidate {
  el: HTMLElement;
  kind: PlaneKind;
  rect: DocRect;
}
/** A descended container that paints itself (V-19): its paint stays flat while its children bend. */
export interface PaintReport {
  el: HTMLElement;
  reasons: string[];
}
export interface Partition {
  planes: Candidate[];
  /** Boxes left flat on purpose (`data-fly="none"`). */
  flat: DocRect[];
  paints: PaintReport[];
}

const KINDS: ReadonlySet<string> = new Set([
  'row',
  'station',
  'title',
  'heading',
  'key',
  'media',
  'feature',
  'prose',
  'composer',
]);

function isTablistWrapper(el: HTMLElement): boolean {
  if (el.matches("[role='tablist']")) return true;
  const first = el.children[0];
  return el.children.length === 1 && first !== undefined && first.matches("[role='tablist']");
}

/** The plane kind a selector gives an element, or null when it only qualifies by size or shape. */
export function kindOf(el: HTMLElement): PlaneKind | null {
  const hint = el.getAttribute('data-fly');
  if (hint !== null && hint !== 'none') return KINDS.has(hint) ? (hint as PlaneKind) : 'row';
  if (el.matches('.spine-station')) return 'station';
  if (el.matches("[data-slot='page-header']") || el.matches('h1')) return 'title';
  if (el.matches('h2, h3, h4')) return 'heading';
  if (el.matches('.spine-item') || isTablistWrapper(el)) return 'row';
  return null;
}

function hasOwnText(el: HTMLElement): boolean {
  for (const node of Array.from(el.childNodes)) {
    if (node.nodeType === 3 && (node.textContent ?? '').trim() !== '') return true;
  }
  return false;
}

// ── Prose (the `reading` kind: articles, the news, the library; Sprint 16, 26) ──────────────────────────────────────────

/** The blocks of running prose that are planes of kind `prose` on a reading surface. */
const PROSE_TAGS: ReadonlySet<string> = new Set([
  'P',
  'UL',
  'OL',
  'DL',
  'BLOCKQUOTE',
  'PRE',
  'FIGURE',
  'TABLE',
  'DETAILS',
]);
/** A figure, a code block or a table is one plane of its own up to this many viewport heights; taller, it is descended. */
export const PROSE_ATOM_MAX_H = 1;

const ATOMS: ReadonlySet<string> = new Set(['PRE', 'FIGURE', 'TABLE']);

export interface PartitionOptions {
  /** The surface is a reading surface (`data-flyover-surface="reading"`): running prose gets the `prose` kind. */
  reading?: boolean;
}

/**
 * The kind of a plane the partition found by size or shape, on a reading surface. Each paragraph, list, quote, figure
 * and code block is a `prose` plane; a list item of a list the walk descended into is one too. Anything else keeps the
 * generic `row`. Nothing is merged across a heading, a figure or a code block: those are planes of their own, and a
 * wrapper is a plane only when its whole box fits `PLANE_MAX_H` (the grouping rule: a short run of paragraphs that one
 * element holds is one plane; the flat page gives no other element to hold a run, and a plane is exactly one element).
 */
export function proseKind(el: HTMLElement): PlaneKind {
  if (PROSE_TAGS.has(el.tagName)) return 'prose';
  if (el.tagName === 'LI') return 'prose';
  if (el.children.length > 0 && Array.from(el.children).every((c) => PROSE_TAGS.has(c.tagName))) return 'prose';
  return 'row';
}

export function partition(
  column: HTMLElement,
  viewportH: number,
  probe: Probe,
  options: PartitionOptions = {},
): Partition {
  const out: Partition = { planes: [], flat: [], paints: [] };
  const maxH = PLANE_MAX_H * viewportH;
  const reading = options.reading === true;

  const walk = (parent: HTMLElement): void => {
    for (const child of Array.from(parent.children) as HTMLElement[]) {
      if (child.getAttribute('data-fly') === 'none') {
        const flat = probe.rect(child);
        if (flat) out.flat.push(flat);
        continue;
      }
      if (probe.isContents(child)) {
        walk(child);
        continue;
      }
      const rect = probe.rect(child);
      if (!rect) continue;
      if (probe.foreignTransform(child)) {
        descend(child);
        continue;
      }
      const kind = kindOf(child);
      if (kind) {
        out.planes.push({ el: child, kind, rect });
        continue;
      }
      if (reading && ATOMS.has(child.tagName) && rect.h <= PROSE_ATOM_MAX_H * viewportH) {
        out.planes.push({ el: child, kind: 'prose', rect });
        continue;
      }
      if (hasOwnText(child) || child.children.length === 0 || rect.h <= maxH) {
        out.planes.push({ el: child, kind: reading ? proseKind(child) : 'row', rect });
        continue;
      }
      descend(child);
    }
  };

  const descend = (container: HTMLElement): void => {
    const reasons = probe.paints(container).filter((r) => !(r === '::before' && container.matches('.spine')));
    if (reasons.length > 0) out.paints.push({ el: container, reasons });
    walk(container);
  };

  walk(column);
  return out;
}

/** The share of the column's height its planes (and deliberately flat boxes) account for, 0..1. */
export function coverageRatio(part: Partition, column: Strip): number {
  const height = column.bottom - column.top;
  if (height <= 0) return 1;
  let covered = 0;
  for (const p of part.planes) covered += p.rect.h;
  for (const f of part.flat) covered += f.h;
  return Math.min(1, covered / height);
}

/**
 * Every painted box of the column ends up in a plane, a deliberately flat box or a descended container by construction;
 * what the walk cannot survive is a column that is taller than half a viewport and yet yields neither a plane nor a flat
 * box (the surface was replaced by something the partition cannot see into). A windowed list that renders a few rows of
 * a very tall column is covered: its rows are planes, and the unrendered rest is empty, not painted.
 */
export function coverageOk(part: Partition, column: Strip, viewportH: number): boolean {
  const height = column.bottom - column.top;
  if (height <= viewportH * 0.5) return true;
  return part.planes.length > 0 || part.flat.length > 0;
}

// ── Throttling (REF-N03) ────────────────────────────────────────────────────────────────────────────────────────────

/**
 * When the next full re-measure may run, ms from `now`: at once when the last one is long past (`REMEASURE_IDLE_MS`),
 * otherwise no sooner than `REMEASURE_BUSY_MS` after it, so a burst of changes coalesces into one trailing pass.
 */
export function remeasureDelay(now: number, lastMeasure: number): number {
  const since = now - lastMeasure;
  if (since >= REMEASURE_IDLE_MS) return 0;
  return Math.max(0, REMEASURE_BUSY_MS - since);
}

// ── Plane meta and bands ────────────────────────────────────────────────────────────────────────────────────────────

function metaOf(el: HTMLElement): Plane['meta'] {
  const nameEl = el.querySelector("[data-slot='author-name'], [data-fly-label], h1, h2, h3, h4, [role='heading']");
  const label = (nameEl?.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 80);
  // The plane's own `<time dateTime>`, else the instant its row carries as a `data-fly-time` hint (24: a row that shows no
  // time; an attribute on the row, so the flat DOM gains no node, and a child plane of the row reads it too).
  const timeEl = el.querySelector('time[datetime]');
  const raw = timeEl ? timeEl.getAttribute('datetime') : el.closest('[data-fly-time]')?.getAttribute('data-fly-time');
  const parsed = raw ? Date.parse(raw) : Number.NaN;
  const interactive = el.matches("a, [role='link']") || el.querySelector("a[href], [role='link']") !== null;
  const meta: { label?: string; time?: number; interactive: boolean } = { interactive };
  if (label !== '') meta.label = label;
  if (Number.isFinite(parsed)) meta.time = parsed;
  return meta;
}

function textOf(el: HTMLElement): string {
  return (el.textContent ?? '').trim().replace(/\s+/g, ' ').slice(0, 80);
}

// ── The plane set ───────────────────────────────────────────────────────────────────────────────────────────────────

interface PlaneRec extends Plane {
  posed: boolean;
  /**
   * Whether the plane's own overflow is visible in both axes, read in the layout pass's read phase (null before the first).
   * `child()` runs in the write phase, after poses are written: a `getComputedStyle` there forces a style recalc of the
   * whole document each time, and a fast camera (22's run) asks for several new children every frame.
   */
  overflow: boolean | null;
  lastMatrix: string;
  lastFace: string;
}
interface ChildRec {
  el: HTMLElement;
  parent: PlaneRec;
  local: string | null;
  released: boolean;
  api: ChildPlane;
  /** The boxes between the child and its row that pass the 3D context on while it is posed (11's nested keys). */
  chain: HTMLElement[];
}

export interface PlaneSetOptions {
  win: Window;
  doc: Document;
  saver: StyleSaver;
  probe: Probe;
  /** The reading column: `[data-slot='site-main-column']` inside `main`, else `main`. */
  column(): HTMLElement | null;
  bandSource(): BandSource | undefined;
  /** An engine fault from user code (a measure callback). */
  onError(error: unknown): void;
}

export interface PlaneSet {
  readonly planes: readonly Plane[];
  readonly bands: readonly Band[];
  readonly strip: Strip;
  readonly paints: readonly PaintReport[];
  readonly coverage: boolean;
  /** Read phase: clear every pose, partition, measure, bands, queued callbacks. */
  measure(vp: Viewport): void;
  /** Read phase without a re-partition: just the queued `measure(fn)` callbacks (with poses cleared). */
  runQueued(): void;
  queue(fn: () => void): void;
  hasQueued(): boolean;
  inWindow(vp: Viewport): Plane[];
  /** Write phase: pose the window, release what left it. */
  pose(visible: readonly Plane[], geometry: Geometry, cam: Camera, vp: Viewport): void;
  child(el: HTMLElement, parent: Plane): ChildPlane | null;
  planeOf(el: Element | null): Plane | null;
  releaseAll(): void;
}

export function createPlaneSet(opts: PlaneSetOptions): PlaneSet {
  const { saver, probe } = opts;
  const doc = opts.doc;
  const byEl = new Map<HTMLElement, PlaneRec>();
  const children = new Map<HTMLElement, ChildRec>();
  const queued: Array<() => void> = [];
  let planes: PlaneRec[] = [];
  let bands: Band[] = [];
  let strip: Strip = { left: 0, right: 0, top: 0, bottom: 0 };
  let paints: PaintReport[] = [];
  let coverage = true;
  let nextId = 1;
  const parentPosed = new Map<PlaneRec, number>();
  /** How many posed children each box between a child and its row is passing the 3D context on for. */
  const chainPosed = new Map<HTMLElement, number>();

  const originalTransform = (el: HTMLElement): string => saver.original(el, 'transform');

  /** Take every engine transform off the page so reads see flat document geometry (V-5). */
  function clearForRead(): void {
    for (const p of planes) {
      if (p.posed) {
        const original = originalTransform(p.el);
        if (original === '') p.el.style.removeProperty('transform');
        else p.el.style.setProperty('transform', original);
        p.lastMatrix = '';
      }
    }
    for (const c of children.values()) {
      if (c.released || c.local === null) continue;
      const original = saver.original(c.el, 'transform');
      if (original === '') c.el.style.removeProperty('transform');
      else c.el.style.setProperty('transform', original);
    }
  }

  function reapplyChildren(): void {
    for (const c of children.values()) {
      if (!c.released && c.local !== null) c.el.style.setProperty('transform', c.local);
    }
  }

  function runQueuedCallbacks(): void {
    for (const fn of queued.splice(0)) {
      try {
        fn();
      } catch (error) {
        opts.onError(error);
      }
    }
  }

  function release(p: PlaneRec): void {
    for (const c of [...children.values()]) if (c.parent === p) releaseChild(c);
    if (p.posed) {
      saver.restore(p.el, 'transform');
      saver.restore(p.el, 'transform-origin');
      saver.restore(p.el, 'content-visibility');
      p.el.removeAttribute('data-fly-face');
      p.posed = false;
      p.lastMatrix = '';
      p.lastFace = '';
    }
  }

  function releaseChild(c: ChildRec): void {
    if (c.released) return;
    c.released = true;
    children.delete(c.el);
    saver.restore(c.el, 'transform');
    saver.restore(c.el, 'transform-origin');
    if (c.local !== null) {
      decrement(c.parent);
      unchain(c);
    }
    c.local = null;
  }

  /**
   * A child nested below its row (a button in a group in a post's body) is flattened by every box between them unless each
   * passes the 3D context on, so those boxes get `transform-style: preserve-3d` too, only while the child is posed, saved
   * and restored like the row's (V-5: the engine owns every such write). A box that groups its subtree (overflow,
   * opacity, …) flattens it regardless; the family checks the chain before it asks.
   */
  function chain(c: ChildRec): void {
    const boxes: HTMLElement[] = [];
    let node = c.el.parentElement;
    while (node && node !== c.parent.el) {
      boxes.push(node);
      node = node.parentElement;
    }
    if (!node) return;
    for (const box of boxes) {
      const n = chainPosed.get(box) ?? 0;
      if (n === 0) saver.set(box, 'transform-style', 'preserve-3d');
      chainPosed.set(box, n + 1);
    }
    c.chain = boxes;
  }

  function unchain(c: ChildRec): void {
    for (const box of c.chain) {
      const n = (chainPosed.get(box) ?? 1) - 1;
      if (n <= 0) {
        chainPosed.delete(box);
        saver.restore(box, 'transform-style');
      } else chainPosed.set(box, n);
    }
    c.chain = [];
  }

  function rebuildBands(source: BandSource | undefined, part: Candidate[], columnBottom: number): void {
    const starts: Array<{ start: number; label: string; id: string }> = [];
    let n = 0;
    for (const c of part) {
      if (c.kind === 'station') starts.push({ start: c.rect.y, label: textOf(c.el), id: `station-${n++}` });
    }
    const column = opts.column();
    if (column) {
      for (const marker of Array.from(column.querySelectorAll('[data-fly-band]')) as HTMLElement[]) {
        const r = probe.rect(marker);
        if (!r) continue;
        const value = marker.getAttribute('data-fly-band') ?? '';
        starts.push({
          start: r.y,
          label: value !== '' ? value : textOf(marker),
          id: value !== '' ? value : `band-${n++}`,
        });
      }
    }
    starts.sort((a, b) => a.start - b.start);
    const own: Band[] = starts.map((s, i) => ({
      id: s.id,
      start: s.start,
      end: i + 1 < starts.length ? (starts[i + 1] as { start: number }).start : columnBottom,
      label: s.label,
      tone: (i % 2) as 0 | 1,
    }));
    const derived = source ? source(planes, Date.now(), zone()) : [];
    bands = derived.length > 0 ? [...own, ...derived].sort((a, b) => a.start - b.start) : own;
    for (const p of planes) {
      const mid = p.rect.y + 0.5;
      let found = -1;
      for (let i = 0; i < bands.length; i += 1) {
        const b = bands[i] as Band;
        if (mid >= b.start && mid < b.end) found = i;
      }
      p.band = found;
    }
  }

  const zone = (): string => {
    try {
      return Intl.DateTimeFormat().resolvedOptions().timeZone;
    } catch {
      return 'UTC';
    }
  };

  const api: PlaneSet = {
    get planes() {
      return planes;
    },
    get bands() {
      return bands;
    },
    get strip() {
      return strip;
    },
    get paints() {
      return paints;
    },
    get coverage() {
      return coverage;
    },

    measure(vp) {
      clearForRead();
      const column = opts.column();
      if (!column) {
        planes = [];
        bands = [];
        for (const p of byEl.values()) release(p);
        byEl.clear();
        runQueuedCallbacks();
        return;
      }
      const box = probe.contentBox(column);
      strip = box ?? strip;
      const part = partition(column, vp.h, probe, {
        reading: doc.querySelector('[data-flyover-surface]')?.getAttribute('data-flyover-surface') === 'reading',
      });
      paints = part.paints;
      coverage = coverageOk(part, strip, vp.h);

      const seen = new Set<HTMLElement>();
      const next: PlaneRec[] = [];
      for (const c of part.planes) {
        seen.add(c.el);
        let rec = byEl.get(c.el);
        if (!rec) {
          rec = {
            id: nextId++,
            el: c.el,
            kind: c.kind,
            rect: c.rect,
            pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
            band: -1,
            meta: metaOf(c.el),
            overflow: null,
            posed: false,
            lastMatrix: '',
            lastFace: '',
          };
          byEl.set(c.el, rec);
        } else {
          rec.rect = c.rect;
        }
        rec.overflow = probe.overflowVisible(c.el);
        next.push(rec);
      }
      for (const [el, rec] of [...byEl]) {
        if (!seen.has(el)) {
          release(rec);
          byEl.delete(el);
        }
      }
      next.sort((a, b) => a.rect.y - b.rect.y);
      planes = next;
      rebuildBands(opts.bandSource(), part.planes, strip.bottom);
      runQueuedCallbacks();
    },

    runQueued() {
      clearForRead();
      runQueuedCallbacks();
    },

    queue(fn) {
      queued.push(fn);
    },
    hasQueued: () => queued.length > 0,

    inWindow(vp) {
      const lo = vp.scrollY - WINDOW_ABOVE * vp.h;
      const hi = vp.scrollY + WINDOW_BELOW * vp.h;
      return planes.filter((p) => p.rect.y + p.rect.h >= lo && p.rect.y <= hi);
    },

    pose(visible, geometry, cam, vp) {
      const set = new Set<Plane>(visible);
      for (const p of planes) if (!set.has(p) && (p.posed || hasChildren(p))) release(p);
      for (const plane of visible) {
        const p = plane as PlaneRec;
        if (!p.posed) {
          saver.set(p.el, 'transform-origin', '0 0');
          saver.set(p.el, 'content-visibility', 'visible');
          saver.remember(p.el, 'transform');
          p.posed = true;
        }
        const face = String(bandTone(p));
        if (face !== p.lastFace) {
          p.el.setAttribute('data-fly-face', face);
          p.lastFace = face;
        }
        const matrix = geometry.planeMatrix(p.rect, p.pose, cam, vp);
        if (matrix !== p.lastMatrix) {
          p.el.style.setProperty('transform', matrix);
          p.lastMatrix = matrix;
        }
      }
      reapplyChildren();
    },

    child(el, parent) {
      const rec = byEl.get(parent.el);
      if (!rec || rec.el !== parent.el || !rec.posed) return null;
      const existing = children.get(el);
      if (existing && !existing.released) return existing.api;
      if (!(rec.overflow ?? probe.overflowVisible(rec.el))) return null;
      saver.remember(el, 'transform');
      saver.remember(el, 'transform-origin');
      const record: ChildRec = {
        el,
        parent: rec,
        local: null,
        released: false,
        api: undefined as unknown as ChildPlane,
        chain: [],
      };
      const handle: ChildPlane = {
        el,
        parent: rec,
        setLocal(m) {
          if (record.released) return;
          const had = record.local !== null;
          record.local = m;
          if (m === null) {
            if (had) {
              const original = saver.original(el, 'transform');
              if (original === '') el.style.removeProperty('transform');
              else el.style.setProperty('transform', original);
              decrement(rec);
              unchain(record);
            }
            return;
          }
          el.style.setProperty('transform-origin', '0 0');
          el.style.setProperty('transform', m);
          if (!had) {
            parentPosed.set(rec, (parentPosed.get(rec) ?? 0) + 1);
            saver.set(rec.el, 'transform-style', 'preserve-3d');
            chain(record);
          }
        },
        release() {
          releaseChild(record);
        },
      };
      record.api = handle;
      children.set(el, record);
      return handle;
    },

    planeOf(el) {
      let node: Element | null = el;
      while (node) {
        const rec = byEl.get(node as HTMLElement);
        if (rec) return rec;
        node = node.parentElement;
      }
      return null;
    },

    releaseAll() {
      for (const c of [...children.values()]) releaseChild(c);
      for (const p of byEl.values()) release(p);
      byEl.clear();
      planes = [];
      bands = [];
      queued.length = 0;
    },
  };

  function decrement(p: PlaneRec): void {
    const count = (parentPosed.get(p) ?? 1) - 1;
    if (count <= 0) {
      parentPosed.delete(p);
      saver.restore(p.el, 'transform-style');
    } else parentPosed.set(p, count);
  }

  function hasChildren(p: PlaneRec): boolean {
    for (const c of children.values()) if (c.parent === p) return true;
    return false;
  }

  function bandTone(p: PlaneRec): 0 | 1 {
    const band = p.band >= 0 ? bands[p.band] : undefined;
    return band ? band.tone : 0;
  }

  return api;
}
