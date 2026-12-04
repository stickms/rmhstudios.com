/**
 * The ribbon (Sprint 16, feature 05; REF-F14, E4; plan §The ribbon; validation V-19).
 *
 * The sheet the content rests on: SEGMENTS tiles under the reading column in the `under` layer, each the page's own
 * ground (`--site-bg`, or `--site-bg-subtle` in an odd band), posed one by one on the bent sheet, with the strip's two
 * edges as 1px `--site-border` rules and, on each tile, its piece of the spine (the 1px line the flat page paints with
 * `.spine::before`, which the flyover hides while it is active), so the site's one structural signature runs down the
 * bend and into the wall. The tiles are SVG, not boxes, so their rules stay hairlines under projection.
 *
 * Band tones and band rules come from the `bands` family through `ctx.read('bands')` (it publishes them, so neither
 * family has to mount first). The edge rules' opacity follows `cam.fade` through the lift.
 */
import { SEGMENTS } from '../constants';
import type { DrawingFamily, DrawingPlane, FamilyContext, FrameContext, Ink } from '../types';
import { tileRows, toneSegments, type BandLayout } from './floor-math';

const SVG_NS = 'http://www.w3.org/2000/svg';
/** The overlap between neighbouring tiles, px: antialiasing never leaves a seam. */
const OVERLAP = 1;

/** What `bands` publishes under `ctx.share('bands', …)`. */
export interface BandsShare {
  version: number;
  layout: BandLayout;
}

export interface SpineLine {
  /** Document x of the line and the rows it spans. */
  x: number;
  top: number;
  bottom: number;
}

/** The spine lines of a column: each `.spine`'s start edge + 4 px (mirrored in RTL, as spine.css is), from 6 px down. */
export function measureSpines(root: ParentNode, scrollX: number, scrollY: number, rtl: boolean): SpineLine[] {
  const out: SpineLine[] = [];
  for (const el of Array.from(root.querySelectorAll('.site-main .spine'))) {
    const r = el.getBoundingClientRect();
    if (r.height <= 0) continue;
    const x = rtl ? r.right - 4 - 1 : r.left + 4;
    out.push({ x: x + scrollX, top: r.top + scrollY + 6, bottom: r.bottom + scrollY });
  }
  return out;
}

const sameSpines = (a: readonly SpineLine[], b: readonly SpineLine[]): boolean =>
  a.length === b.length && a.every((s, i) => s.x === b[i]?.x && s.top === b[i]?.top && s.bottom === b[i]?.bottom);

interface Tile {
  plane: DrawingPlane;
  svg: Element;
  edges: Element;
  key: string;
  fade: number;
}

const el = (doc: Document, name: string, attrs: Record<string, string>): Element => {
  const e = doc.createElementNS(SVG_NS, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  return e;
};

export function createRibbon(): DrawingFamily {
  const tiles = new Map<number, Tile>();
  let ctx: FamilyContext | null = null;
  let spines: SpineLine[] = [];
  let spineVersion = 0;
  let measuring = false;
  let seen = '';
  let dirty = true;
  let offs: Array<() => void> = [];
  let rtl = false;

  function makeTile(c: FamilyContext): Tile {
    const plane = c.plane({ layer: 'under', kind: 'svg', rect: { x: 0, y: 0, w: 1, h: 1 } });
    const svg = plane.el as unknown as Element;
    svg.setAttribute('class', 'fly-plane fly-tile');
    return { plane, svg, edges: el(svg.ownerDocument, 'g', { class: 'fly-tile-edges' }), key: '', fade: -1 };
  }

  function paint(tile: Tile, y: number, h: number, w: number, ink: Ink, layout: BandLayout, strip: number): void {
    const doc = tile.svg.ownerDocument;
    while (tile.svg.firstChild) tile.svg.removeChild(tile.svg.firstChild);
    // The ground, in as many pieces as there are tones in this tile (a band boundary falls inside one tile at most).
    for (const seg of toneSegments(layout, y, y + h)) {
      tile.svg.appendChild(
        el(doc, 'rect', {
          class: 'fly-tile-ground',
          x: '0',
          y: String(seg.y0 - y),
          width: String(w),
          height: String(seg.y1 - seg.y0),
          fill: seg.tone === 1 ? ink.subtle : ink.bg,
        }),
      );
    }
    // The band rules that start inside this tile.
    for (const b of layout.boundaries) {
      if (b < y || b >= y + h) continue;
      tile.svg.appendChild(
        el(doc, 'line', {
          class: 'fly-tile-band',
          x1: '0',
          x2: String(w),
          y1: String(b - y),
          y2: String(b - y),
          stroke: ink.muted,
        }),
      );
    }
    // The spine's piece.
    for (const s of spines) {
      const lx = s.x - strip;
      if (lx < 0 || lx > w) continue;
      const a = Math.max(s.top, y) - y;
      const b = Math.min(s.bottom, y + h) - y;
      if (b <= a) continue;
      tile.svg.appendChild(
        el(doc, 'line', {
          class: 'fly-tile-spine',
          x1: String(lx + 0.5),
          x2: String(lx + 0.5),
          y1: String(a),
          y2: String(b),
          stroke: ink.border,
        }),
      );
    }
    // The strip's two edges.
    tile.edges = el(doc, 'g', { class: 'fly-tile-edges' });
    tile.edges.appendChild(
      el(doc, 'line', { class: 'fly-tile-edge', x1: '0.5', x2: '0.5', y1: '0', y2: String(h), stroke: ink.border }),
    );
    tile.edges.appendChild(
      el(doc, 'line', {
        class: 'fly-tile-edge',
        x1: String(w - 0.5),
        x2: String(w - 0.5),
        y1: '0',
        y2: String(h),
        stroke: ink.border,
      }),
    );
    tile.svg.appendChild(tile.edges);
    tile.fade = -1;
  }

  function draw(c: FamilyContext, f: FrameContext, force: boolean): void {
    const shared = c.read<BandsShare>('bands');
    const layout: BandLayout = shared?.layout ?? { boundaries: [], tones: [], end: 0 };
    const inkKey = `${f.ink.bg}|${f.ink.subtle}|${f.ink.muted}|${f.ink.border}`;
    const rows = tileRows(f.vp, f.strip.top, f.strip.bottom);
    const used = new Set<number>();
    const w = f.strip.right - f.strip.left;
    for (const row of rows) {
      used.add(row.slot);
      let tile = tiles.get(row.slot);
      if (!tile) {
        tile = makeTile(c);
        tiles.set(row.slot, tile);
      }
      const style = (tile.plane.el as unknown as HTMLElement).style;
      if (style.display === 'none') style.display = '';
      // The first and last tiles stop at the strip's edges; every other one overlaps the next by a pixel.
      const y = Math.max(row.y, f.strip.top);
      const height = Math.min(row.y + row.h + OVERLAP, f.strip.bottom) - y;
      const key = [row.k, y, height, w, f.strip.left, spineVersion, shared?.version ?? 0, inkKey].join('|');
      if (force || key !== tile.key) {
        tile.key = key;
        tile.plane.setRect({ x: f.strip.left, y, w, h: height });
        paint(tile, y, height, w, f.ink, layout, f.strip.left);
      }
      // The edges come in with the lift (the flat chrome fades out as the sheet arrives).
      if (tile.fade !== f.cam.fade) {
        tile.fade = f.cam.fade;
        tile.edges.setAttribute('opacity', String(Math.round(f.cam.fade * 100) / 100));
      }
    }
    for (const [slot, tile] of tiles) {
      if (used.has(slot)) continue;
      const style = (tile.plane.el as unknown as HTMLElement).style;
      if (style.display !== 'none') style.display = 'none';
      tile.key = '';
    }
  }

  function measure(c: FamilyContext): void {
    if (measuring) return;
    measuring = true;
    c.measure(() => {
      measuring = false;
      if (!ctx) return;
      const next = measureSpines(document, window.scrollX, window.scrollY, rtl);
      if (!sameSpines(next, spines)) {
        spines = next;
        spineVersion += 1;
        dirty = true;
      }
    });
  }

  return {
    id: 'ribbon',
    minTier: 0,
    mount(c) {
      ctx = c;
      dirty = true;
      seen = '';
      spines = [];
      // The pool is made up front, so every strip tile sits below anything drawn in `under` later (a hole, V-12).
      for (let slot = 0; slot < SEGMENTS; slot += 1) {
        const tile = makeTile(c);
        (tile.plane.el as unknown as HTMLElement).style.display = 'none';
        tiles.set(slot, tile);
      }
      offs = [
        c.on('layout', () => {
          dirty = true;
        }),
        c.on('theme', () => {
          dirty = true;
          c.request('layout');
        }),
      ];
    },
    layout(f) {
      rtl = f.vp.rtl;
      dirty = true;
      if (ctx) measure(ctx);
    },
    frame(f) {
      if (!ctx) return false;
      const shared = ctx.read<BandsShare>('bands');
      const state = [
        f.strip.left,
        f.strip.right,
        f.strip.top,
        f.strip.bottom,
        f.vp.scrollY,
        f.vp.h,
        f.ink.bg,
        f.ink.subtle,
        f.ink.muted,
        f.ink.border,
        spineVersion,
        shared?.version ?? 0,
        f.cam.fade,
      ].join('|');
      if (!dirty && state === seen) return false;
      dirty = false;
      seen = state;
      draw(ctx, f, false);
      return false;
    },
    unmount() {
      for (const o of offs) o();
      offs = [];
      for (const t of tiles.values()) t.plane.remove();
      tiles.clear();
      ctx = null;
    },
  };
}

export const family: DrawingFamily = createRibbon();
