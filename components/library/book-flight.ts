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
import { inkPixels, type PictureBox } from '@/lib/library/page-ambience';
import type { PaperColors } from '@/lib/library/reader-look';
import { ease, findOnShelf, leaveShelf, settled, timing } from './flight-kit';

const READY_EVENT = 'rmh:book-ready';
/** Give up waiting for the reader after this long and simply reveal it. */
const READY_CAP_MS = 4_000;

let readyAt = 0;

/** The reader calls this once its first spread is on screen. */
export function signalBookReady(): void {
  readyAt = performance.now();
  window.dispatchEvent(new Event(READY_EVENT));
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
/** The shelf board's fore-edge corner and a typical shelf volume's width (bound-books.css `--book-r`). */
const SHELF_BOOK_R = 3;
const SHELF_BOOK_W = 150;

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
  const coverStyle = getComputedStyle(cover);
  const hue = coverStyle.getPropertyValue('--book-hue').trim();
  if (hue) layer.style.setProperty('--book-hue', hue);
  // The board's fore-edge corner (bound-books.css: the spine corners are half of it), grown with the board so the
  // flown book is the same shape. The larger of the two top corners, so it is the fore-edge's in either direction.
  const r0 =
    Math.max(parseFloat(coverStyle.borderTopLeftRadius) || 0, parseFloat(coverStyle.borderTopRightRadius) || 0) || 0;
  // A right-to-left shelf turns its books the other way (`--side`), so the pick-up starts from that pose.
  const side = coverStyle.direction === 'rtl' ? -1 : 1;
  layer.style.setProperty('--book-r', `${(r0 * w) / w0}px`);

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
  clone.style.setProperty('--book-r', `${r0}px`);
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
  const opts = timing;

  // 1. The flight: from the shelf pose (lifted, three-quarter) to facing the reader, with a swing past square.
  const dx = from.left + from.width / 2 - vw / 2;
  const dy = from.top + from.height / 2 - vh / 2;
  const s = w0 / w;
  const fly = book.animate(
    [
      { transform: `translate3d(${dx}px, ${dy}px, 0) scale(${s}) rotateX(6deg) rotateY(${-32 * side}deg)` },
      // Picked up: it rises off the shelf and leans back before it travels.
      {
        transform: `translate3d(${dx}px, ${dy - 0.12 * h * s}px, 40px) scale(${s * 1.08}) rotateX(10deg) rotateY(${-38 * side}deg)`,
        offset: 0.16,
      },
      {
        transform: `translate3d(0, ${-0.03 * h}px, 120px) scale(1.02) rotateX(-5deg) rotateY(${12 * side}deg)`,
        offset: 0.7,
      },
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
  // Fade the faces, not the board: opacity below 1 flattens a preserve-3d board, and its front then shows mirrored.
  if (single) {
    for (const face of [front, inside]) {
      animations.push(face.animate([{ opacity: 1 }, { opacity: 0 }], opts(360, OPEN_AT + 440, smooth)));
    }
  }
  leaves.forEach((leaf, i) => {
    const z = `translateZ(${-(LEAVES - i)}px)`;
    const land = single ? -118 : -178 + (i + 1) * 0.6;
    animations.push(
      leaf.animate(
        [{ transform: `${z} rotateY(0deg)` }, { transform: `translateZ(${i + 1}px) rotateY(${land}deg)` }],
        opts(560, OPEN_AT + 220 + i * 70, inOut),
      ),
    );
    if (single)
      animations.push(leaf.animate([{ opacity: 1 }, { opacity: 0 }], opts(260, OPEN_AT + 520 + i * 70, smooth)));
  });

  // The route changes once the ground is opaque, so the swap is never seen.
  let navigated = false;
  const startedAt = performance.now();
  const navTimer = window.setTimeout(() => {
    navigated = true;
    go();
    leaveShelf(location.pathname);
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
    await settled(animations);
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
    await settled([layer.animate([{ opacity: 1 }, { opacity: 0 }], opts(380, target ? 220 : 0, smooth))]);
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
  void settled(animations).then(() => {
    if (readyAt > startedAt) void land();
  });
  return true;
}

/** A page of the spread on show, as the reader's page store holds it (an upside-down bitmap: see page-store.ts). */
export type ClosingPage = CanvasImageSource & { width: number; height: number };

export interface ClosingBook {
  slug: string;
  title: string;
  hue: number;
  coverUrl: string | null;
  /** The pages on show: the left page (none on one page or the opening spread) and the right one. */
  left?: ClosingPage | undefined;
  right?: ClosingPage | undefined;
  /** The colours the reader shows the pages in, when they are not the book's own, and the pictures they leave alone. */
  ink?: { colors: PaperColors; left: PictureBox[]; right: PictureBox[] } | undefined;
}

/** A canvas showing `page` the right way up (the store keeps it flipped for the GPU), or plain paper. */
function paper(page: ClosingPage | undefined, colors?: PaperColors, pictures: PictureBox[] = []): HTMLCanvasElement | null {
  if (!page || !page.width || !page.height) return null;
  const c = document.createElement('canvas');
  c.className = 'lib-flight__page';
  // Re-inking runs pixel by pixel, and the page is in the air for less than a second.
  const scale = colors ? Math.min(1, 1000 / page.width) : 1;
  c.width = Math.round(page.width * scale);
  c.height = Math.round(page.height * scale);
  const g = c.getContext('2d');
  if (!g) return null;
  g.translate(0, c.height);
  g.scale(1, -1);
  g.drawImage(page, 0, 0, c.width, c.height);
  if (colors) {
    const pixels = g.getImageData(0, 0, c.width, c.height);
    inkPixels(pixels, colors, pictures);
    g.putImageData(pixels, 0, 0);
  }
  return c;
}

/**
 * THE BOOK CLOSING (owner, 2026-12-14: "ensure we have a book closing animation"): the flight in reverse. The spread
 * you were reading becomes the book in your hands: the reader's chrome goes dark around it, the leaves riffle back
 * over, the front board swings shut on the spine, the closed volume turns back to its three-quarter pose and, once the
 * library has drawn under the opaque ground, flies down onto the very slot it came from (the history entry it was
 * opened from, so the shelf's scroll comes back with it) and the ground clears. A book opened from a link that did not
 * come from the shelf lands on its slot if the library shows it, or sinks into the middle of the page if not.
 *
 * Returns false, having done nothing, under Still or without the reader's spread; the caller then leaves as before.
 */
export function flyBookClose(book: ClosingBook, go: () => unknown): boolean {
  if (typeof document === 'undefined' || motionStill() || typeof Element.prototype.animate !== 'function') {
    return false;
  }
  const spread = readerBookRect();
  if (!spread) return false;
  if (document.querySelector('.lib-flight--closing')) return true;
  document.querySelector('.lib-flight')?.remove();

  const vh = window.innerHeight;
  const single = spread.single;
  // The closed book's box: the right-hand page (or the one page).
  const w = single ? spread.width : spread.width / 2;
  const h = spread.height;
  const left = single ? spread.left : spread.left + w;
  const top = spread.top;

  const layer = document.createElement('div');
  layer.className = 'lib-flight lib-flight--closing';
  layer.setAttribute('aria-hidden', 'true');
  layer.style.setProperty('--book-hue', String(book.hue));
  // The leaves are the colour of the pages just read: white ones would flash at someone reading in the dark.
  if (book.ink) layer.style.setProperty('--book-paper', book.ink.colors.page);
  // The shelf board's fore-edge corner (bound-books.css: 3px on a volume about 150px wide), grown to the page.
  layer.style.setProperty('--book-r', `${(SHELF_BOOK_R * w) / SHELF_BOOK_W}px`);
  // A right-to-left shelf turns its books the other way (bound-books.css `--side`), so the book lands in that pose.
  const side = document.documentElement.dir === 'rtl' ? -1 : 1;

  const scrim = document.createElement('div');
  scrim.className = 'lib-flight__scrim';
  const rig = document.createElement('div');
  rig.className = 'lib-flight__rig';
  const stage = document.createElement('div');
  stage.className = 'lib-flight__stage';
  Object.assign(stage.style, { left: `${left}px`, top: `${top}px`, width: `${w}px`, height: `${h}px` });
  const shell = document.createElement('div');
  shell.className = 'lib-flight__book';
  const block = document.createElement('div');
  block.className = 'lib-flight__block';
  const rightPage = paper(book.right, book.ink?.colors, book.ink?.right);
  if (rightPage) block.append(rightPage);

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
  // The cover as the shelf draws it (bound-books.css styles `.lib-flight__cover`), at the board's own size.
  const cover = document.createElement('div');
  cover.className = `lib-book__cover lib-flight__cover${book.coverUrl ? ' has-cover' : ''}`;
  Object.assign(cover.style, { width: '100%', height: '100%', transform: 'none' });
  const edge = document.createElement('span');
  edge.className = 'lib-book__edge';
  cover.append(edge);
  if (book.coverUrl) {
    const holder = document.createElement('span');
    holder.className = 'contents';
    const frame = document.createElement('span');
    frame.className = 'lib-flight__cover-art';
    const img = document.createElement('img');
    img.src = book.coverUrl;
    img.alt = '';
    img.decoding = 'async';
    frame.append(img);
    holder.append(frame);
    cover.append(holder);
  } else {
    const title = document.createElement('span');
    title.className = 'lib-book__title';
    title.textContent = book.title;
    cover.append(title);
  }
  front.append(cover);
  const inside = document.createElement('div');
  inside.className = 'lib-flight__inside';
  const leftPage = paper(book.left, book.ink?.colors, book.ink?.left);
  if (leftPage) inside.append(leftPage);
  board.append(front, inside);

  shell.append(block, ...leaves, board);
  stage.append(shell);
  rig.append(stage);
  layer.append(scrim, rig);
  document.body.append(layer);

  const smooth = ease('--ease-smooth');
  const inOut = ease('--ease-in-out', 'ease-in-out');
  const orbit = ease('--ease-orbit');

  // 1. The reader goes dark round the spread, and the book closes.
  const open = single ? -118 : -178;
  const animations: Animation[] = [
    scrim.animate([{ opacity: 0 }, { opacity: 1 }], timing(260, 0, smooth)),
    board.animate(
      single
        ? [
            { transform: `rotateY(${open}deg)` },
            { transform: `rotateY(${open * 0.7}deg)`, offset: 0.3 },
            { transform: 'rotateY(6deg)', offset: 0.82 },
            { transform: 'rotateY(0deg)' },
          ]
        : [
            { transform: `rotateY(${open}deg)` },
            { transform: 'rotateY(6deg)', offset: 0.84 },
            { transform: 'rotateY(0deg)' },
          ],
      timing(720, 160, inOut),
    ),
  ];
  // On one page the board fades in as it comes over. The faces fade, not the board: opacity below 1 flattens the
  // preserve-3d board, and its front would then show mirrored.
  if (single) {
    for (const face of [front, inside]) {
      animations.push(
        face.animate([{ opacity: 0 }, { opacity: 1, offset: 0.3 }, { opacity: 1 }], timing(720, 160, inOut)),
      );
    }
  }
  // The leaves riffle back over, the last-turned first, ahead of the board. On a first page nothing has been turned:
  // the leaves already lie under the page (the block sits at -8px), and only the board comes over.
  const unturned = single || !book.left;
  leaves.forEach((leaf, i) => {
    if (unturned) {
      leaf.style.transform = `translateZ(${-9 - i}px)`;
      return;
    }
    const from = open + (i + 1) * 0.6;
    animations.push(
      leaf.animate(
        [
          { transform: `translateZ(${i + 1}px) rotateY(${from}deg)`, opacity: 1 },
          { transform: `translateZ(${-(LEAVES - i)}px) rotateY(0deg)`, opacity: 1 },
        ],
        timing(480, 40 + (LEAVES - 1 - i) * 55, inOut),
      ),
    );
  });
  // On a spread the closed book slides back to the middle of where the spread was.
  if (!single) {
    animations.push(
      stage.animate([{ transform: 'none' }, { transform: `translateX(${-w / 2}px)` }], timing(520, 520, inOut)),
    );
  }
  // The closed volume lifts and turns to the shelf's three-quarter pose, ready to go home.
  animations.push(
    shell.animate(
      [{ transform: 'none' }, { transform: `translate3d(0, -2%, 60px) rotateX(8deg) rotateY(${-26 * side}deg)` }],
      timing(380, 760, inOut),
    ),
  );

  let gone = false;
  const remove = () => {
    if (gone) return;
    gone = true;
    layer.remove();
  };

  // 2. Home: the route changes under the opaque ground, then the book lands on its slot.
  void (async () => {
    await new Promise((r) => window.setTimeout(r, 820));
    go();
    const slot = await findOnShelf(`a.lib-book[href="/library/${book.slug}"] .lib-book__cover`);
    await settled(animations);
    if (gone) return;
    const book3d = `translate3d(0, -2%, 60px) rotateX(8deg) rotateY(${-26 * side}deg)`;
    const r = slot?.getBoundingClientRect();
    // The closed book's centre: the page's own on one page; on a spread, where the spine was.
    const cx = single ? left + w / 2 : left;
    const cy = top + h / 2;
    let move: Animation;
    if (r && r.width > 4 && r.bottom > 0 && r.top < vh) {
      const k = r.width / w;
      const dx = r.left + r.width / 2 - cx;
      const dy = r.top + r.height / 2 - cy;
      rig.style.transformOrigin = `${cx}px ${cy}px`;
      move = rig.animate(
        [
          { transform: 'none' },
          { transform: `translate3d(${dx * 0.55}px, ${dy * 0.4 - 40}px, 0) scale(${0.5 + k * 0.5})`, offset: 0.55 },
          { transform: `translate(${dx}px, ${dy}px) scale(${k})` },
        ],
        timing(640, 0, inOut),
      );
      shell.animate(
        [{ transform: book3d }, { transform: `rotateX(4deg) rotateY(${-16 * side}deg)` }],
        timing(640, 0, inOut),
      );
    } else {
      rig.style.transformOrigin = `${cx}px ${cy}px`;
      move = rig.animate(
        [
          { transform: 'none', opacity: 1 },
          { transform: 'scale(0.2)', opacity: 0 },
        ],
        timing(520, 0, inOut),
      );
    }
    await settled([move, scrim.animate([{ opacity: 1 }, { opacity: 0 }], timing(420, 180, smooth))]);
    await settled([layer.animate([{ opacity: 1 }, { opacity: 0 }], timing(140, 0, smooth))]);
    remove();
  })();
  // Whatever happens, the layer never outlives the trip.
  window.setTimeout(remove, 4_000);
  return true;
}
