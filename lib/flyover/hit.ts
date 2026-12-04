/**
 * Hit regions for drawings (FR-8; plan §Hit regions, validation V-6 and V-20).
 *
 * Content planes need nothing: the browser hit-tests, hovers, focuses and selects them natively (P-2). A drawing that
 * can be touched (a solid to throw, a cube to knock, a graph node to drag, a model's lamp to swing) registers a region
 * with a cursor and handlers. The layers stay `pointer-events: none`; this module's one set of listeners is on `window`
 * in the capture phase (V-6) and tests the regions, topmost (latest added) first.
 *
 * Content wins (V-20): a region is tested only when the event's target is outside `main#main-content` (a lane, the
 * run-out) or inside it but in no content plane (the sheet between rows), or inside a `station` or `title` plane. Over
 * any other plane (a row, a key, a composer) the region is skipped and the content keeps its native hit testing.
 *
 * The cursor is written on `<html>` only while the pointer is over a region (`grab`, `grabbing` while dragging,
 * `pointer`) and restored when it leaves. `preventDefault` and `stopPropagation` are called only on a `pointerdown`
 * a region claimed and on the `click` that ends a claimed gesture (a drag past `DRAG_SLOP`, and a tap too: a knock's
 * click is the drawing's, never the page's, 17); every other event reaches the page untouched. A region that tells a tap
 * from a drag does so itself, against `DRAG_SLOP`.
 *
 * A touch on a region must not also scroll the page (16's review: dragging a solid on a tablet scrolled). The layers are
 * `pointer-events: none`, so the touch lands on the page under the drawing and that element's `touch-action` (auto)
 * lets the browser pan, and a `pointerdown`'s `preventDefault` does not stop a pan. What does is cancelling the
 * `touchstart` (and each `touchmove`) of a gesture a region claimed: Chromium and WebKit dispatch the `pointerdown`
 * first, so the claim is known by then. Those two listeners are not passive, so they hold back the start of every touch
 * scroll until the main thread answers; they are attached only while at least one region exists, and only touch
 * gestures a region claimed are cancelled.
 */
import type { StyleSaver } from './styles';
import type { HitRegion, PlaneKind } from './types';

export interface HitOptions {
  win: Window;
  doc: Document;
  saver: StyleSaver;
  /** The content plane containing `target`, as its kind, or null when it is in none. */
  planeKindAt(target: Element): PlaneKind | null;
  /** Every pointer move, down, up and cancel the listener sees. */
  onPointer(e: PointerEvent): void;
  /** A click that hit no content and no region. */
  onSheetClick(e: MouseEvent): void;
}

export interface Hit {
  add(owner: string, region: HitRegion): () => void;
  removeOwner(owner: string): void;
  /** True while a region has claimed the current gesture. */
  dragging(): boolean;
  dispose(): void;
}

interface Rec {
  owner: string;
  region: HitRegion;
}

const STRUCTURAL =
  ".site-shell, .site-shell__frame, #main-content, .site-main, [data-slot='site-main-column'], [data-flyover-host], [data-flyover-tail], [data-fly-layer]";

export function createHit(opts: HitOptions): Hit {
  const { win, doc, saver } = opts;
  const html = doc.documentElement;
  let regions: Rec[] = [];
  let hovered: Rec | null = null;
  let gesture: { rec: Rec } | null = null;
  let swallowClick = false;
  let lastDownClaimed = false;
  let disposed = false;

  const find = (x: number, y: number): Rec | null => {
    for (let i = regions.length - 1; i >= 0; i -= 1) {
      const rec = regions[i] as Rec;
      if (rec.region.contains(x, y)) return rec;
    }
    return null;
  };

  const eligible = (target: EventTarget | null): boolean => {
    const el = target as Element | null;
    if (!el || typeof el.closest !== 'function') return true;
    const main = doc.getElementById('main-content');
    if (!main || !main.contains(el)) return true;
    const kind = opts.planeKindAt(el);
    return kind === null || kind === 'station' || kind === 'title';
  };

  const setCursor = (cursor: string | null): void => {
    if (cursor === null) saver.restore(html, 'cursor');
    else saver.set(html, 'cursor', cursor);
  };

  const setHover = (next: Rec | null): void => {
    if (next === hovered) return;
    hovered?.region.onHover?.(false);
    hovered = next;
    next?.region.onHover?.(true);
    if (!gesture) setCursor(next ? next.region.cursor : null);
  };

  const onMove = (e: Event): void => {
    const pe = e as PointerEvent;
    opts.onPointer(pe);
    if (gesture) {
      gesture.rec.region.onMove?.(pe);
      return;
    }
    if (regions.length === 0) return;
    setHover(eligible(pe.target) ? find(pe.clientX, pe.clientY) : null);
  };

  const onDown = (e: Event): void => {
    const pe = e as PointerEvent;
    opts.onPointer(pe);
    swallowClick = false;
    lastDownClaimed = false;
    if (regions.length === 0 || !eligible(pe.target)) return;
    const rec = find(pe.clientX, pe.clientY);
    if (!rec) return;
    if (rec.region.onDown?.(pe) === true) {
      gesture = { rec };
      lastDownClaimed = true;
      pe.preventDefault();
      pe.stopPropagation();
      if (rec.region.cursor === 'grab') setCursor('grabbing');
    } else {
      lastDownClaimed = true;
    }
  };

  const finish = (e: Event, cancelled: boolean): void => {
    const pe = e as PointerEvent;
    opts.onPointer(pe);
    if (!gesture) return;
    const g = gesture;
    gesture = null;
    g.rec.region.onUp?.(pe);
    // The page saw no `pointerdown` of a claimed gesture, so it gets none of its `click` either (17: the knock
    // swallows its click).
    swallowClick = !cancelled;
    setCursor(hovered ? hovered.region.cursor : null);
  };

  const onClick = (e: Event): void => {
    const ce = e as MouseEvent;
    if (swallowClick) {
      swallowClick = false;
      ce.preventDefault();
      ce.stopPropagation();
      return;
    }
    if (lastDownClaimed) {
      lastDownClaimed = false;
      return;
    }
    const target = ce.target as Element | null;
    if (!target || typeof target.matches !== 'function') return;
    if (find(ce.clientX, ce.clientY) && eligible(target)) return;
    if (target === html || target === doc.body || target.matches(STRUCTURAL)) opts.onSheetClick(ce);
  };

  const listeners: Array<[string, (e: Event) => void, boolean]> = [
    ['pointermove', onMove, true],
    ['pointerdown', onDown, false],
    ['pointerup', (e) => finish(e, false), true],
    ['pointercancel', (e) => finish(e, true), true],
    ['click', onClick, false],
  ];
  for (const [type, fn, passive] of listeners) win.addEventListener(type, fn, { capture: true, passive });

  /** Cancels the touch's default (the pan) while a region holds the gesture the touch began. */
  const onTouch = (e: Event): void => {
    if (gesture && e.cancelable) e.preventDefault();
  };
  let touchOn = false;
  const syncTouch = (): void => {
    const want = !disposed && regions.length > 0;
    if (want === touchOn) return;
    touchOn = want;
    for (const type of ['touchstart', 'touchmove']) {
      if (want) win.addEventListener(type, onTouch, { capture: true, passive: false });
      else win.removeEventListener(type, onTouch, { capture: true });
    }
  };

  return {
    add(owner, region) {
      const rec: Rec = { owner, region };
      regions.push(rec);
      syncTouch();
      return () => {
        regions = regions.filter((r) => r !== rec);
        syncTouch();
        if (hovered === rec) setHover(null);
        if (gesture?.rec === rec) {
          gesture = null;
          setCursor(hovered ? hovered.region.cursor : null);
        }
      };
    },
    removeOwner(owner) {
      const mine = regions.filter((r) => r.owner === owner);
      regions = regions.filter((r) => r.owner !== owner);
      syncTouch();
      if (hovered && mine.includes(hovered)) setHover(null);
      if (gesture && mine.includes(gesture.rec)) {
        gesture = null;
        setCursor(hovered ? hovered.region.cursor : null);
      }
    },
    dragging: () => gesture !== null,
    dispose() {
      if (disposed) return;
      disposed = true;
      for (const [type, fn] of listeners) win.removeEventListener(type, fn, { capture: true });
      regions = [];
      syncTouch();
      hovered = null;
      gesture = null;
      saver.restore(html, 'cursor');
    },
  };
}
