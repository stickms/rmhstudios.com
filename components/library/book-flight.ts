/**
 * THE BOOK FLIGHT: a shelf book is carried into the reader by one body-level layer that outlives the route change,
 * so the navigation happens underneath a single continuous movement instead of between two pages. The object is in
 * library/book-flight.css (with the full description and its cost); this file is the timeline.
 *
 *   0ms     the volume leaves its plinth: it flies to the middle of the screen and turns to face the reader, the
 *           ground darkening to the reader's own background behind it;
 *   ~480ms  the front board swings open on the spine, light spilling from the pages, and the leaves riffle after it;
 *           the route changes now, under an opaque ground, while the reader loads;
 *   ready   when the reader has drawn its first spread (`signalBookReady`), the open book settles onto it and the
 *           layer fades away, revealing the same book, readable.
 *
 * A phone reads one page at a time, so there the book stays centred and the board swings away out of sight.
 * Under the Globe motion setting Still (or without the Web Animations API) `flyBookOpen` returns false and the
 * caller opens the book as before.
 */
import { motionStill } from '@/lib/appearance/prefs';

const READY_EVENT = 'rmh:book-ready';
/** Give up waiting for the reader after this long and simply reveal it. */
const READY_CAP_MS = 4_000;

let readyAt = 0;

/** The reader calls this once its first spread is on screen. */
export function signalBookReady(): void {
  readyAt = performance.now();
  window.dispatchEvent(new Event(READY_EVENT));
}

/** Reads a timing token (an `--ease-*` custom property) so the motion stays on the site's curves. */
function ease(name: string, fallback = 'ease-out'): string {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}

/** The rectangle the reader's book occupies: its page or spread, contained in the canvas wrap. */
function readerBookRect(): { left: number; top: number; width: number; height: number; single: boolean } | null {
  const wrap = document.querySelector<HTMLElement>('.lib-canvas-wrap');
  if (!wrap) return null;
  const r = wrap.getBoundingClientRect();
  if (r.width < 10 || r.height < 10) return null;
  const aspect = Number(wrap.dataset.pageAspect) || 0.72;
  const single = wrap.dataset.single === 'true';
  const contentW = single ? aspect : 2 * aspect;
  const scale = Math.min(r.width / contentW, r.height);
  const width = contentW * scale;
  const height = scale;
  return { left: r.left + (r.width - width) / 2, top: r.top + (r.height - height) / 2, width, height, single };
}

const LEAVES = 5;

/**
 * Fly `cover` (a shelf book's `.lib-book__cover`) open, calling `go` to change the route once the ground is opaque.
 * Returns false, having done nothing, when the flight does not run; the caller then navigates itself.
 */
export function flyBookOpen(cover: HTMLElement, go: () => unknown): boolean {
  if (typeof document === 'undefined' || motionStill() || typeof Element.prototype.animate !== 'function') {
    return false;
  }
  document.querySelector('.lib-flight')?.remove();

  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const from = cover.getBoundingClientRect();
  const w0 = cover.offsetWidth || from.width;
  const h0 = cover.offsetHeight || from.height;
  const aspect = w0 / Math.max(1, h0);
  // The reader's own rule for one page against two (BookReader), read with the cover's proportions.
  const single = vw <= 820 || vw / vh < 2 * aspect;
  const h = Math.min(vh * (single ? 0.6 : 0.66), (vw * (single ? 0.72 : 0.38)) / aspect);
  const w = h * aspect;
  const left = (vw - w) / 2;
  const top = (vh - h) / 2;

  const layer = document.createElement('div');
  layer.className = 'lib-flight';
  layer.setAttribute('aria-hidden', 'true');
  const hue = getComputedStyle(cover).getPropertyValue('--book-hue').trim();
  if (hue) layer.style.setProperty('--book-hue', hue);

  const scrim = document.createElement('div');
  scrim.className = 'lib-flight__scrim';
  const rig = document.createElement('div');
  rig.className = 'lib-flight__rig';
  const stage = document.createElement('div');
  stage.className = 'lib-flight__stage';
  Object.assign(stage.style, { left: `${left}px`, top: `${top}px`, width: `${w}px`, height: `${h}px` });
  const book = document.createElement('div');
  book.className = 'lib-flight__book';

  const block = document.createElement('div');
  block.className = 'lib-flight__block';
  const glow = document.createElement('div');
  glow.className = 'lib-flight__glow';

  const leaves = Array.from({ length: LEAVES }, (_, i) => {
    const leaf = document.createElement('div');
    leaf.className = 'lib-flight__leaf';
    leaf.style.setProperty('--i', String(LEAVES - i));
    return leaf;
  });

  const board = document.createElement('div');
  board.className = 'lib-flight__board';
  const front = document.createElement('div');
  front.className = 'lib-flight__front';
  const clone = cover.cloneNode(true) as HTMLElement;
  clone.removeAttribute('style');
  clone.classList.add('lib-flight__cover');
  Object.assign(clone.style, { width: `${w0}px`, height: `${h0}px`, transform: `scale(${w / w0})` });
  front.append(clone);
  const inside = document.createElement('div');
  inside.className = 'lib-flight__inside';
  board.append(front, inside);

  book.append(block, ...leaves, board);
  stage.append(glow, book);
  rig.append(stage);
  layer.append(scrim, rig);
  document.body.append(layer);

  const orbit = ease('--ease-orbit');
  const smooth = ease('--ease-smooth');
  const inOut = ease('--ease-in-out', 'ease-in-out');
  const opts = (duration: number, delay: number, easing: string): KeyframeAnimationOptions => ({
    duration,
    delay,
    easing,
    fill: 'both',
  });

  // 1. The flight: from the shelf pose (lifted, three-quarter) to facing the reader, with a swing past square.
  const dx = from.left + from.width / 2 - vw / 2;
  const dy = from.top + from.height / 2 - vh / 2;
  const s = w0 / w;
  const fly = book.animate(
    [
      { transform: `translate3d(${dx}px, ${dy}px, 0) scale(${s}) rotateX(6deg) rotateY(-32deg)` },
      // Picked up: it rises off the plinth and leans back before it travels.
      {
        transform: `translate3d(${dx}px, ${dy - 0.12 * h * s}px, 40px) scale(${s * 1.08}) rotateX(10deg) rotateY(-38deg)`,
        offset: 0.16,
      },
      { transform: `translate3d(0, ${-0.03 * h}px, 120px) scale(1.02) rotateX(-5deg) rotateY(12deg)`, offset: 0.7 },
      { transform: 'none' },
    ],
    opts(760, 0, inOut),
  );
  scrim.animate([{ opacity: 0 }, { opacity: 1 }], opts(520, 60, smooth));

  // 2. The opening. On a spread the book slides right so the open spread is centred; on one page it stays.
  const OPEN_AT = 600;
  const animations: Animation[] = [fly];
  if (!single) {
    animations.push(
      stage.animate([{ transform: 'none' }, { transform: `translateX(${w / 2}px)` }], opts(760, OPEN_AT, inOut)),
    );
  }
  const away = single ? -118 : -178;
  animations.push(
    board.animate(
      [
        { transform: 'rotateY(0deg)' },
        { transform: 'rotateY(-14deg)', offset: 0.18 },
        { transform: `rotateY(${away}deg)` },
      ],
      opts(820, OPEN_AT, inOut),
    ),
    glow.animate(
      [
        { opacity: 0, transform: 'translateZ(-60px) scale(0.6)' },
        { opacity: 1, transform: 'translateZ(-60px) scale(1.05)', offset: 0.4 },
        { opacity: 0.35, transform: 'translateZ(-60px) scale(1.2)' },
      ],
      opts(1200, OPEN_AT - 80, smooth),
    ),
  );
  if (single) animations.push(board.animate([{ opacity: 1 }, { opacity: 0 }], opts(360, OPEN_AT + 440, smooth)));
  leaves.forEach((leaf, i) => {
    const z = `translateZ(${-(LEAVES - i)}px)`;
    const land = single ? -118 : -178 + (i + 1) * 0.6;
    animations.push(
      leaf.animate(
        [{ transform: `${z} rotateY(0deg)` }, { transform: `translateZ(${i + 1}px) rotateY(${land}deg)` }],
        opts(560, OPEN_AT + 220 + i * 70, inOut),
      ),
    );
    if (single) animations.push(leaf.animate([{ opacity: 1 }, { opacity: 0 }], opts(260, OPEN_AT + 520 + i * 70, smooth)));
  });

  // The route changes once the ground is opaque, so the swap is never seen.
  let navigated = false;
  const startedAt = performance.now();
  const navTimer = window.setTimeout(() => {
    navigated = true;
    go();
  }, 580);

  let gone = false;
  const remove = () => {
    if (gone) return;
    gone = true;
    window.clearTimeout(navTimer);
    window.clearTimeout(capTimer);
    window.removeEventListener(READY_EVENT, onReady);
    window.removeEventListener('popstate', remove);
    layer.remove();
  };

  // 3. The landing: settle the open book onto the reader's own, then let the layer go.
  let landing = false;
  const land = async () => {
    if (landing || gone) return;
    landing = true;
    await Promise.all(animations.map((a) => a.finished.catch(() => undefined)));
    if (gone) return;
    const target = readerBookRect();
    if (target) {
      // The spine of the flown book: the middle of the screen on a spread, the page's left edge on one page.
      const spineX = single ? left : vw / 2;
      const k = target.height / h;
      const tx = (target.single ? target.left : target.left + target.width / 2) - spineX;
      const ty = target.top + target.height / 2 - vh / 2;
      rig.style.transformOrigin = `${spineX}px ${vh / 2}px`;
      rig.animate(
        [{ transform: 'none' }, { transform: `translate(${tx}px, ${ty}px) scale(${k})` }],
        opts(420, 0, orbit),
      );
    }
    await layer.animate([{ opacity: 1 }, { opacity: 0 }], opts(380, target ? 220 : 0, smooth)).finished.catch(
      () => undefined,
    );
    remove();
  };
  const onReady = () => {
    if (navigated) void land();
  };
  window.addEventListener(READY_EVENT, onReady);
  // Going back mid-flight drops the layer at once.
  window.addEventListener('popstate', remove);
  const capTimer = window.setTimeout(() => void land(), READY_CAP_MS);
  // A reader that was already up (a quick re-open) may have signalled before we listened.
  void Promise.all(animations.map((a) => a.finished.catch(() => undefined))).then(() => {
    if (readyAt > startedAt) void land();
  });
  return true;
}
