/**
 * Chrome stays chrome, as the eye sees it (Sprint 16, 08; P-7). The margin lanes keep marks out of the sidebar, the margin
 * column, the globe's lane and the pill's in document x, but the sheet is seen in perspective: a mark in a lane near the
 * strip lands further out on the screen where the sheet is near the camera, and can reach under a box that sits flat on
 * the screen. The guard samples the same boxes the engine treats as chrome (in the read phase, through `ctx.measure`, so
 * a layout is never forced) and answers whether a plane's projected corners meet one, or, when asked (`edges`), leave
 * the viewport (a phone's lane reaches past its edge, where nothing can be read).
 *
 * A tall box (a column) closes its x-range at every height; a short one only the rows it covers. A box that is sticky
 * or fixed (or inside one: the sidebar, the dock, the globe, the pill) holds still on the screen while the page scrolls,
 * so its rows are kept in viewport px; any other (the margin column's search and lists scroll with the page) is kept in
 * document px and moved by the current scroll when asked, so a sample taken at the top still holds further down.
 */
import type { DocRect, FamilyContext, FrameContext } from '../types';

/**
 * The engine's keep-outs (`KEEP_OUTS` in `engine.ts`), asked for here again in screen space, plus the margin column's
 * lists (`.site-margin__group`, one box per list), which the engine's table does not name but the specification keeps
 * clear ("nothing in ... the margin column's lists"). Every match of a selector counts, not only the first.
 */
const CHROME: readonly string[] = [
  '.site-sidebar',
  '.site-margin__search',
  '.site-margin__group',
  '.site-margin__page',
  '.site-margin__rail',
  '.site-margin__dock',
  '.fab-lane',
  '.globe-nav__dock',
];
/** A box at least this share of the viewport's height is a column. */
const TALL = 0.8;
/** A mark this close to a box (px) counts as touching it. */
const SLACK = 2;

interface Box {
  l: number;
  /** Viewport px for a pinned box, document px for one that scrolls with the page (`scrolls`). */
  t: number;
  r: number;
  b: number;
  tall: boolean;
  scrolls: boolean;
}

type Styled = { parentElement?: unknown };
/** True when the element or an ancestor is fixed or sticky: it does not move with the page's scroll. */
function pinned(el: Styled, view: NonNullable<ChromeDoc['defaultView']>): boolean {
  for (let n: Styled | null | undefined = el; n; n = n.parentElement as Styled | null | undefined) {
    const position = view.getComputedStyle(n as Element).position;
    if (position === 'fixed' || position === 'sticky') return true;
  }
  return false;
}

export interface MarkGuard {
  /** Queue a sample of the chrome boxes (read phase of the next frame). */
  sample(vpH: number): void;
  /** True when the rect's projection meets chrome. `id` keys a cache that holds until the picture changes. */
  blocked(id: string, f: FrameContext, rect: DocRect, edges?: boolean): boolean;
  forget(id: string): void;
  count(): number;
}

/** What the guard reads of a document: every element a selector matches, and each one's box (a `Document` is one). */
export interface ChromeDoc {
  querySelectorAll(selector: string): Iterable<{
    getBoundingClientRect(): Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom' | 'width' | 'height'>;
  }>;
  /** Without a view (the tests' fake document) every box counts as pinned. */
  defaultView?: { scrollY: number; getComputedStyle(el: Element): { position: string } } | null;
}

export function createGuard(c: FamilyContext, doc: ChromeDoc | null): MarkGuard {
  let boxes: Box[] = [];
  let epoch = 0;
  const cache = new Map<string, { key: string; v: boolean }>();
  return {
    sample(vpH) {
      if (!doc) return;
      c.measure(() => {
        const next: Box[] = [];
        const view = doc.defaultView ?? null;
        const scrollY = view ? view.scrollY : 0;
        for (const selector of CHROME) {
          for (const el of doc.querySelectorAll(selector)) {
            const r = el.getBoundingClientRect();
            if (r.width <= 0 || r.height <= 0) continue;
            const scrolls = view !== null && !pinned(el as Styled, view);
            const dy = scrolls ? scrollY : 0;
            next.push({
              l: r.left,
              t: r.top + dy,
              r: r.right,
              b: r.bottom + dy,
              tall: r.height >= vpH * TALL,
              scrolls,
            });
          }
        }
        boxes = next;
        epoch += 1;
      });
    },
    blocked(id, f, rect, edges = false) {
      if (boxes.length === 0 && !edges) return false;
      const key = `${edges}|${epoch}|${f.vp.scrollY}|${f.cam.progress}|${f.vp.w}|${f.vp.h}|${rect.x}|${rect.y}|${rect.w}|${rect.h}`;
      const hit = cache.get(id);
      if (hit && hit.key === key) return hit.v;
      let l = Number.POSITIVE_INFINITY;
      let t = Number.POSITIVE_INFINITY;
      let r = Number.NEGATIVE_INFINITY;
      let b = Number.NEGATIVE_INFINITY;
      for (const [x, y] of [
        [rect.x, rect.y],
        [rect.x + rect.w, rect.y],
        [rect.x, rect.y + rect.h],
        [rect.x + rect.w, rect.y + rect.h],
      ] as const) {
        const p = f.geometry.project(x, y, 0, f.cam, f.vp);
        l = Math.min(l, p.x);
        r = Math.max(r, p.x);
        t = Math.min(t, p.y);
        b = Math.max(b, p.y);
      }
      const v =
        Number.isFinite(l + r + t + b) &&
        ((edges && (l < 0 || r > f.vp.w)) ||
          boxes.some((box) => {
            const dy = box.scrolls ? f.vp.scrollY : 0;
            return (
              l < box.r + SLACK && r > box.l - SLACK && (box.tall || (t < box.b - dy + SLACK && b > box.t - dy - SLACK))
            );
          }));
      cache.set(id, { key, v });
      return v;
    },
    forget(id) {
      cache.delete(id);
    },
    count: () => boxes.length,
  };
}
