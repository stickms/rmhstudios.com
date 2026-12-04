/**
 * The holes (Sprint 16, feature 05; E29; validation V-12, V-22). Funnels in the sheet for the game (22): a hole deepens
 * the sheet at a document row, centred on the strip where the bead rolls. It is an SVG plane in the `under` layer, drawn
 * above the strip's tiles (anything beneath them is hidden by them): a disc of `--site-bg-subtle` inside a 1px rim, rings
 * of decreasing radius, and the strip's major grid continuing into it, bending down toward the middle.
 *
 * Nothing calls it but the game. It publishes its API with `ctx.share('holes', api)` on mount and withdraws it on
 * unmount, so the game reaches the mounted instance through `ctx.read<HolesApi>('holes')`.
 */
import type { DrawingFamily, DrawingPlane, FamilyContext, Ink, Strip } from '../types';
import { cellSize } from './floor-math';

const SVG_NS = 'http://www.w3.org/2000/svg';

export interface HolesApi {
  /** Deepen the sheet into a funnel of radius `r` px at document row `y` (reopening a hole at `y` resizes it). */
  open(y: number, r: number): void;
  close(y: number): void;
  closeAll(): void;
}

/** The rings of a funnel, outer to inner. */
export const RING_COUNT = 5;
export function funnelRings(r: number): number[] {
  return Array.from({ length: RING_COUNT }, (_, i) => (r * (RING_COUNT - i)) / RING_COUNT);
}

/** The strip's major lines that cross a disc: vertical columns and horizontal rows, as offsets from the centre. */
export function funnelLines(
  strip: Strip,
  cx: number,
  y: number,
  r: number,
): { cols: Array<{ dx: number; half: number }>; rows: Array<{ dy: number; half: number }> } {
  const cell = cellSize(strip);
  const cols: Array<{ dx: number; half: number }> = [];
  const rows: Array<{ dy: number; half: number }> = [];
  const k0 = Math.ceil((cx - r - strip.left) / cell);
  const k1 = Math.floor((cx + r - strip.left) / cell);
  for (let k = k0; k <= k1; k += 1) {
    const dx = strip.left + k * cell - cx;
    if (Math.abs(dx) < r) cols.push({ dx, half: Math.sqrt(r * r - dx * dx) });
  }
  const j0 = Math.ceil((y - r - strip.top) / cell);
  const j1 = Math.floor((y + r - strip.top) / cell);
  for (let j = j0; j <= j1; j += 1) {
    const dy = strip.top + j * cell - y;
    if (Math.abs(dy) < r) rows.push({ dy, half: Math.sqrt(r * r - dy * dy) });
  }
  return { cols, rows };
}

interface Hole {
  y: number;
  r: number;
  plane: DrawingPlane;
}

const n1 = (v: number): string => String(Math.round(v * 10) / 10);

function mk(doc: Document, name: string, attrs: Record<string, string>): Element {
  const e = doc.createElementNS(SVG_NS, name);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  return e;
}

export function createHoles(): DrawingFamily {
  const holes = new Map<number, Hole>();
  let ctx: FamilyContext | null = null;
  let strip: Strip | null = null;
  let ink: Ink | null = null;
  let drawn = '';

  function paint(h: Hole): void {
    const ink2 = ink;
    if (!strip || !ink2) return;
    const cx = (strip.left + strip.right) / 2;
    const pad = 1;
    const size = h.r * 2 + pad * 2;
    h.plane.setRect({ x: cx - h.r - pad, y: h.y - h.r - pad, w: size, h: size });
    const svg = h.plane.el as unknown as Element;
    const doc = svg.ownerDocument;
    while (svg.firstChild) svg.removeChild(svg.firstChild);
    const mid = h.r + pad;
    svg.appendChild(
      mk(doc, 'circle', {
        class: 'fly-hole-rim',
        cx: n1(mid),
        cy: n1(mid),
        r: n1(h.r),
        fill: ink2.subtle,
        stroke: ink2.text,
      }),
    );
    // The grid goes down into it: each line is pulled toward the middle, so the lattice narrows as the funnel deepens.
    const { cols, rows } = funnelLines(strip, cx, h.y, h.r);
    let d = '';
    for (const c of cols) {
      const x = mid + c.dx;
      d += `M${n1(x)} ${n1(mid - c.half)}Q${n1(mid + c.dx * 0.35)} ${n1(mid)} ${n1(x)} ${n1(mid + c.half)}`;
    }
    for (const r of rows) {
      const y = mid + r.dy;
      d += `M${n1(mid - r.half)} ${n1(y)}Q${n1(mid)} ${n1(mid + r.dy * 0.35)} ${n1(mid + r.half)} ${n1(y)}`;
    }
    svg.appendChild(mk(doc, 'path', { class: 'fly-hole-grid', d, stroke: ink2.border }));
    // The rings, each a little lower than the last (the floor of the funnel is nearer the camera than its rim).
    funnelRings(h.r).forEach((ring, i) => {
      if (i === 0) return;
      svg.appendChild(
        mk(doc, 'circle', {
          class: 'fly-hole-ring',
          cx: n1(mid),
          cy: n1(mid + (h.r - ring) * 0.12),
          r: n1(ring),
          stroke: i === RING_COUNT - 1 ? ink2.text : ink2.muted,
        }),
      );
    });
  }

  const api: HolesApi = {
    open(y, r) {
      if (!ctx || !(r > 0)) return;
      const existing = holes.get(y);
      if (existing) {
        existing.r = r;
        paint(existing);
        return;
      }
      // Created now, so after the strip's tiles; moved to the end of the layer in case a family has drawn since.
      const plane = ctx.plane({ layer: 'under', kind: 'svg', rect: { x: 0, y: y - r, w: r * 2, h: r * 2 } });
      const el = plane.el as unknown as Element;
      el.setAttribute('class', 'fly-plane fly-hole');
      el.parentNode?.appendChild(el);
      const hole: Hole = { y, r, plane };
      holes.set(y, hole);
      paint(hole);
    },
    close(y) {
      const h = holes.get(y);
      if (!h) return;
      h.plane.remove();
      holes.delete(y);
    },
    closeAll() {
      for (const h of holes.values()) h.plane.remove();
      holes.clear();
    },
  };

  const stripKey = (s: Strip): string => `${s.left}|${s.right}|${s.top}`;
  const inkKey = (i: Ink): string => `${i.subtle}|${i.text}|${i.muted}|${i.border}`;

  function follow(s: Strip, i: Ink): void {
    const next = `${stripKey(s)}|${inkKey(i)}`;
    strip = s;
    ink = i;
    if (next === drawn) return;
    drawn = next;
    for (const h of holes.values()) paint(h);
  }

  return {
    id: 'holes',
    minTier: 1,
    mount(c) {
      ctx = c;
      drawn = '';
      c.share<HolesApi>('holes', api);
    },
    layout(f) {
      follow(f.strip, f.ink);
    },
    frame(f) {
      follow(f.strip, f.ink);
      return false;
    },
    unmount() {
      api.closeAll();
      ctx?.share<HolesApi | undefined>('holes', undefined);
      ctx = null;
      strip = null;
      ink = null;
    },
  };
}

export const family: DrawingFamily = createHoles();
