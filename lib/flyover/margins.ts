/**
 * Margin lanes, keep-outs and reservations (FR-7; plan §Margins, O-16-6, validation V-17).
 *
 * The lanes are the parts of the sheet beside the reading strip. On desktop a lane runs from the strip's edge outward;
 * on a phone it is the 18 px gutter plus an edge band that overlaps the strip's outer 24 px (annotations may lie over
 * the content's padding, never over text). The sheet runs on without end across its width (V-17), so a lane's outer
 * edge at a document row is the sheet `x` whose projection meets the viewport edge there (a bisection on
 * `geometry.project`), never nearer than the viewport edge: away from the reading row the camera sees far more of the
 * sheet than the viewport is wide, and that is where a phone's formulas, solids and cubes go.
 *
 * Families `reserve()` a slot and get one or `null`; reservations never overlap and higher priority wins, equal
 * priorities going by family name rather than by which family asked first (every
 * reservation is re-allocated in priority order whenever the picture changes, so a slot's rect can move; a slot that
 * lost its place has a zero rect and `granted` false). Keep-outs are registered rectangles (the sidebar and margin
 * columns, the globe's lane, the pill's lane, an open menu, the game's pad). They are sampled in the read phase only
 * (`refresh`), never when a family asks, so reserving never forces a layout. A tall keep-out (a column) excludes its
 * x-range from every row; a short one (a docked globe, the pill) only the rows it covered when it was sampled.
 * RTL mirrors `start` and `end`.
 */
import type { Camera, DocRect, Geometry, MarginRequest, MarginSlot, Strip, Viewport } from './types';

/** How far the phone's edge band reaches in over the strip (Q8), px. */
export const EDGE_BAND = 24;
/** A keep-out at least this share of the viewport's height is a column: it excludes its x-range at every row. */
const TALL_SHARE = 0.8;
/** The bisection's search reach beyond the viewport edge, in viewport widths. */
const REACH = 8;

export interface MarginSlotRec extends MarginSlot {
  /** False once the reservation lost its place to a higher priority one or no longer fits. */
  readonly granted: boolean;
}

interface Rec {
  owner: string;
  req: MarginRequest;
  seq: number;
  rect: DocRect;
  side: 'start' | 'end';
  granted: boolean;
  slot: MarginSlot & { granted: boolean };
}

interface Out {
  id: string;
  left: number;
  right: number;
  top: number;
  bottom: number;
  tall: boolean;
}

export interface MarginsOptions {
  geometry(): Geometry;
}

export interface Margins {
  reserve(owner: string, req: MarginRequest): MarginSlotRec | null;
  releaseOwner(owner: string): void;
  addKeepOut(owner: string, id: string, rect: () => DOMRect | null): () => void;
  /** Read phase: sample the keep-outs and take the picture (viewport, strip, camera), then re-allocate. */
  refresh(vp: Viewport, strip: Strip, cam: Camera): void;
  /** The widened lane edges at document row `y`: physical x of the outer edge on each side (V-17). */
  laneEdges(y: number): { left: number; right: number };
  count(): number;
  /** 23: every reservation with its place and whether it holds it (the debug view outlines them), document px. */
  list(): Array<{ family: string; side: 'start' | 'end'; rect: DocRect; granted: boolean }>;
}

export function createMargins(opts: MarginsOptions): Margins {
  const recs: Rec[] = [];
  const providers = new Map<string, { owner: string; id: string; rect: () => DOMRect | null }>();
  let outs: Out[] = [];
  let vp: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };
  let strip: Strip = { left: 0, right: 0, top: 0, bottom: 0 };
  let cam: Camera | null = null;
  let seq = 0;
  let cache = new Map<number | string, { left: number; right: number }>();
  let spans = new Map<string, [number, number]>();

  function bisect(f: (x: number) => number, lo: number, hi: number, target: number): number {
    // f is increasing; find x in [lo, hi] with f(x) = target, on a half-pixel grid.
    for (let i = 0; i < 40 && hi - lo > 0.05; i += 1) {
      const mid = (lo + hi) / 2;
      if (f(mid) < target) lo = mid;
      else hi = mid;
    }
    return Math.round(((lo + hi) / 2) * 2) / 2 + 0;
  }

  function edgesAt(y: number, z = 0): { left: number; right: number } {
    const row = Math.round(y / 40);
    const key = z === 0 ? row : `${row}@${Math.round(z)}`;
    const hit = cache.get(key);
    if (hit) return hit;
    // On the sheet a lane never ends nearer than the viewport's edge; a floating mark's lane ends where the mark itself
    // leaves the screen, which can be inside it.
    let left = z === 0 ? Math.min(0, strip.left) : strip.left;
    let right = z === 0 ? Math.max(vp.w, strip.right) : strip.right;
    if (cam) {
      const geometry = opts.geometry();
      const px = (x: number): number => {
        const p = geometry.project(x, y, z, cam as Camera, vp);
        return Number.isFinite(p.x) ? p.x : x;
      };
      const reach = REACH * vp.w;
      if (px(strip.left) > 0) {
        const edge = bisect(px, strip.left - reach, strip.left, 0);
        left = z === 0 ? Math.min(0, edge) : edge;
      }
      if (px(strip.right) < vp.w) {
        const edge = bisect(px, strip.right, strip.right + reach, vp.w);
        right = z === 0 ? Math.max(vp.w, edge) : edge;
      }
    }
    const edges = { left, right };
    cache.set(key, edges);
    return edges;
  }

  /**
   * The sheet x a tall keep-out covers at row `y` (at height `z`): a column (the sidebar) stands still on the screen, and
   * the sheet is seen foreshortened away from the reading row, so the part of the sheet under it is wider there than the
   * box is (the same inversion as a lane's outer edge). Cutting the box's own x-range from every row left a lane beside
   * the strip only as wide as the screen gap, a 55 px one at 1280 where far rows show 200 px or more of room.
   */
  function sheetSpan(o: Out, y: number, z: number): [number, number] {
    const key = `${o.id}|${Math.round(y / 40)}|${Math.round(z)}`;
    const hit = spans.get(key);
    if (hit) return hit;
    let span: [number, number] = [o.left, o.right];
    if (cam) {
      const geometry = opts.geometry();
      const px = (x: number): number => {
        const p = geometry.project(x, y, z, cam as Camera, vp);
        return Number.isFinite(p.x) ? p.x : x;
      };
      const reach = REACH * vp.w;
      const lo = Math.min(0, strip.left) - reach;
      const hi = Math.max(vp.w, strip.right) + reach;
      const at = (target: number): number =>
        target <= px(lo) ? lo : target >= px(hi) ? hi : bisect(px, lo, hi, target);
      span = [at(o.left), at(o.right)];
    }
    spans.set(key, span);
    return span;
  }

  function sides(req: MarginRequest): Array<'start' | 'end'> {
    return req.side === 'either' ? ['start', 'end'] : [req.side];
  }

  /** The widest free interval of a lane at the request's rows, and where the slot goes in it. */
  function place(
    req: MarginRequest,
    side: 'start' | 'end',
    taken: Rec[],
  ): { x: number; w: number; free: number } | null {
    const physicalLeft = (side === 'start') !== vp.rtl;
    const samples = [req.y, req.y + req.h / 2, req.y + req.h];
    let outerLeft = Number.NEGATIVE_INFINITY;
    let outerRight = Number.POSITIVE_INFINITY;
    for (const y of samples) {
      const e = edgesAt(y, req.z ?? 0);
      outerLeft = Math.max(outerLeft, e.left);
      outerRight = Math.min(outerRight, e.right);
    }
    const band = vp.phone ? EDGE_BAND : 0;
    let intervals: Array<[number, number]> = physicalLeft
      ? [[outerLeft, strip.left + band]]
      : [[strip.right - band, outerRight]];
    const cut = (from: number, to: number): void => {
      const next: Array<[number, number]> = [];
      for (const [a, b] of intervals) {
        if (to <= a || from >= b) next.push([a, b]);
        else {
          if (from > a) next.push([a, from]);
          if (to < b) next.push([to, b]);
        }
      }
      intervals = next;
    };
    for (const o of outs) {
      if (o.tall) {
        let from = Number.POSITIVE_INFINITY;
        let to = Number.NEGATIVE_INFINITY;
        for (const y of samples) {
          const [a, b] = sheetSpan(o, y, req.z ?? 0);
          from = Math.min(from, a);
          to = Math.max(to, b);
        }
        cut(from, to);
      } else if (o.top < req.y + req.h && o.bottom > req.y) cut(o.left, o.right);
    }
    for (const t of taken) {
      if (t.rect.w > 0 && t.rect.y < req.y + req.h && t.rect.y + t.rect.h > req.y) cut(t.rect.x, t.rect.x + t.rect.w);
    }
    // The interval nearest the strip that holds the whole request; failing that, the widest (down to `minW`). A mark
    // given the widest room alone can land beyond a chrome column, out where the sheet is wide but the screen's edge is
    // near (a solid's tile was seated 300 px past the margin column's lists and left the viewport).
    let best: [number, number] | null = null;
    let nearest: [number, number] | null = null;
    for (const iv of intervals) {
      if (iv[1] - iv[0] > (best ? best[1] - best[0] : 0)) best = iv;
      if (iv[1] - iv[0] >= req.w) {
        const closer = !nearest || (physicalLeft ? iv[1] > nearest[1] : iv[0] < nearest[0]);
        if (closer) nearest = iv;
      }
    }
    if (nearest) best = nearest;
    if (!best) return null;
    const free = best[1] - best[0];
    const needed = req.minW ?? req.w;
    if (free < needed || free <= 0) return null;
    const w = Math.min(req.w, free);
    // Hug the strip: the inner end of a left lane, the inner start of a right one.
    return { x: physicalLeft ? best[1] - w : best[0], w, free };
  }

  function allocate(): void {
    // Priority first; between equals (the graphs and the scroll hint are both 60) the family's name, and only within one
    // family the order of asking (a family asks in its own fixed order), so a tier round-trip that remounts the families
    // in another order gives every family the same place again (25's review: the slot order followed mount order).
    const order = [...recs].sort(
      (a, b) =>
        b.req.priority - a.req.priority ||
        (a.req.family < b.req.family ? -1 : a.req.family > b.req.family ? 1 : 0) ||
        a.seq - b.seq,
    );
    const placed: Rec[] = [];
    for (const rec of order) {
      let chosen: { side: 'start' | 'end'; spot: { x: number; w: number; free: number } } | null = null;
      for (const side of sides(rec.req)) {
        const spot = place(rec.req, side, placed);
        if (spot && (!chosen || spot.free > chosen.spot.free)) chosen = { side, spot };
      }
      if (chosen) {
        rec.rect = { x: chosen.spot.x, y: rec.req.y, w: chosen.spot.w, h: rec.req.h };
        rec.side = chosen.side;
        rec.granted = true;
        placed.push(rec);
      } else {
        rec.rect = { x: 0, y: rec.req.y, w: 0, h: 0 };
        rec.granted = false;
      }
      rec.slot.granted = rec.granted;
      (rec.slot as { side: 'start' | 'end' }).side = rec.side;
      (rec.slot as { rect: DocRect }).rect = rec.rect;
    }
  }

  function sample(): void {
    outs = [];
    for (const p of providers.values()) {
      const r = p.rect();
      if (!r || r.width <= 0 || r.height <= 0) continue;
      outs.push({
        id: p.id,
        left: r.left,
        right: r.right,
        top: r.top + vp.scrollY,
        bottom: r.bottom + vp.scrollY,
        tall: r.height >= vp.h * TALL_SHARE,
      });
    }
  }

  return {
    reserve(owner, req) {
      const rec: Rec = {
        owner,
        req,
        seq: (seq += 1),
        rect: { x: 0, y: req.y, w: 0, h: 0 },
        side: req.side === 'end' ? 'end' : 'start',
        granted: false,
        slot: undefined as unknown as Rec['slot'],
      };
      const slot = {
        side: rec.side,
        rect: rec.rect,
        granted: false,
        release() {
          const i = recs.indexOf(rec);
          if (i >= 0) recs.splice(i, 1);
          slot.granted = false;
          (slot as { rect: DocRect }).rect = { x: 0, y: req.y, w: 0, h: 0 };
        },
      };
      rec.slot = slot;
      recs.push(rec);
      allocate();
      if (!rec.granted) {
        const i = recs.indexOf(rec);
        if (i >= 0) recs.splice(i, 1);
        return null;
      }
      return slot;
    },

    releaseOwner(owner) {
      for (let i = recs.length - 1; i >= 0; i -= 1) {
        const rec = recs[i] as Rec;
        if (rec.owner === owner) {
          rec.slot.release();
        }
      }
    },

    addKeepOut(owner, id, rect) {
      const key = `${owner}\u0000${id}`;
      providers.set(key, { owner, id, rect });
      return () => {
        providers.delete(key);
      };
    },

    refresh(nextVp, nextStrip, nextCam) {
      vp = nextVp;
      strip = nextStrip;
      cam = nextCam;
      cache = new Map();
      spans = new Map();
      sample();
      allocate();
    },

    laneEdges: (y) => edgesAt(y),
    count: () => recs.filter((r) => r.granted).length,
    list: () => recs.map((r) => ({ family: r.owner, side: r.side, rect: { ...r.rect }, granted: r.granted })),
  };
}
