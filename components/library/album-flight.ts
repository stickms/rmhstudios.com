/**
 * THE ALBUM FLIGHT: opening an album deals it out. The cover print lifts off the stack and flies up to the viewer's
 * stage, growing to fill it, while the prints under it are dealt one after another down into the viewer's filmstrip,
 * each turning over once on the way; the ground darkens to the viewer's black behind them. The route changes under
 * the opaque ground, and when the viewer's first photo has loaded (`signalAlbumReady`) the cover lands on it, the
 * prints on the strip's thumbnails, and the layer fades. Same machinery as the book flight (flight-kit.ts); the object
 * is in library/album-stack.css.
 *
 * Under the Globe motion setting Still `flyAlbumOpen` returns false and the album opens as before.
 * COST: up to seven images moved by transform and opacity for about a second plus the viewer's load; nothing at rest.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { ease, settled, timing } from './flight-kit';

const READY_EVENT = 'rmh:album-ready';
const READY_CAP_MS = 3_500;
/** Prints dealt into the strip (the strip's 64px thumbnails, 8px apart, inset 14px; album-viewer.css). */
const DEALT = 6;
const THUMB = 64;
const THUMB_GAP = 8;
const STRIP_INSET = 14;

let readyAt = 0;

/** The album viewer calls this once its first photo has loaded. */
export function signalAlbumReady(): void {
  readyAt = performance.now();
  window.dispatchEvent(new Event(READY_EVENT));
}

type Box = { left: number; top: number; width: number; height: number };

const boxOf = (r: DOMRect): Box => ({ left: r.left, top: r.top, width: r.width, height: r.height });

/** Where `a` must move and scale to cover `b`, as a transform about `a`'s centre. */
function toward(a: Box, b: Box, extra = ''): string {
  const dx = b.left + b.width / 2 - (a.left + a.width / 2);
  const dy = b.top + b.height / 2 - (a.top + a.height / 2);
  return `translate(${dx}px, ${dy}px) scale(${b.width / a.width}, ${b.height / a.height}) ${extra}`.trim();
}

function print(src: string, box: Box, className: string): HTMLDivElement {
  const el = document.createElement('div');
  el.className = className;
  Object.assign(el.style, {
    left: `${box.left}px`,
    top: `${box.top}px`,
    width: `${box.width}px`,
    height: `${box.height}px`,
  });
  const img = document.createElement('img');
  img.src = src;
  img.alt = '';
  img.decoding = 'async';
  el.append(img);
  return el;
}

/**
 * Deal the album open from `stack` (its `.lib-album__stack`), calling `go` to change the route under the opaque
 * ground. `thumbs` are the album's thumbnails in order; the cover is the first. Returns false, having done nothing,
 * when the flight does not run.
 */
export function flyAlbumOpen(stack: HTMLElement, cover: string, thumbs: readonly string[], go: () => unknown): boolean {
  if (typeof document === 'undefined' || motionStill() || typeof Element.prototype.animate !== 'function') {
    return false;
  }
  document.querySelector('.lib-flight')?.remove();

  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const coverEl = stack.querySelector<HTMLElement>('.lib-album__cover');
  if (!coverEl) return false;
  const from = boxOf(coverEl.getBoundingClientRect());
  const img = coverEl.querySelector('img');
  const aspect = img && img.naturalWidth > 0 ? img.naturalWidth / img.naturalHeight : 1;

  // The viewer's stage, roughly: under its bar, over its strip. The landing corrects to the real photo.
  const stageTop = 64;
  const stageBottom = vh - (THUMB + 40);
  const stageH = Math.max(120, stageBottom - stageTop);
  const h = Math.min(stageH * 0.94, (vw * 0.94) / aspect);
  const w = h * aspect;
  const target: Box = { left: (vw - w) / 2, top: stageTop + (stageH - h) / 2, width: w, height: h };

  const layer = document.createElement('div');
  layer.className = 'lib-flight lib-flight--album';
  layer.setAttribute('aria-hidden', 'true');
  const scrim = document.createElement('div');
  scrim.className = 'lib-flight__scrim';

  // The cover is laid out at its landing box and transformed back to the shelf, so it is drawn at full size.
  const hero = print(cover, target, 'lib-flight__print lib-flight__print--hero');
  const dealt = thumbs.slice(1, 1 + DEALT).map((src, i) => {
    const slot: Box = {
      // Slot 0 is the photo on the stage; the prints fill the strip after it.
      left: STRIP_INSET + (i + 1) * (THUMB + THUMB_GAP),
      top: vh - 10 - THUMB,
      width: THUMB,
      height: THUMB,
    };
    return { el: print(src, slot, 'lib-flight__print'), slot };
  });
  layer.append(scrim, ...dealt.map((d) => d.el), hero);
  document.body.append(layer);

  const inOut = ease('--ease-in-out', 'ease-in-out');
  const smooth = ease('--ease-smooth');
  const orbit = ease('--ease-orbit');

  const s0 = Math.max(from.width / w, from.height / h);
  const dx0 = from.left + from.width / 2 - (target.left + w / 2);
  const dy0 = from.top + from.height / 2 - (target.top + h / 2);
  const crop0 = `inset(${Math.max(0, (h - from.height / s0) / 2)}px ${Math.max(0, (w - from.width / s0) / 2)}px round ${8 / s0}px)`;

  const animations: Animation[] = [
    scrim.animate([{ opacity: 0 }, { opacity: 1 }], timing(520, 40, smooth)),
    // Scaled uniformly and clipped to the shelf's square crop, so the photo never squashes as it grows.
    hero.animate(
      [
        { transform: `translate(${dx0}px, ${dy0}px) scale(${s0}) rotate(-2deg)`, clipPath: crop0 },
        {
          transform: `translate(${dx0}px, ${dy0 - from.height * 0.1}px) scale(${s0 * 1.08}) rotate(-6deg)`,
          clipPath: crop0,
          offset: 0.18,
        },
        { transform: 'translateY(-1.5%) rotate(1.5deg) scale(1.015)', clipPath: 'inset(0px 0px round 4px)', offset: 0.78 },
        { transform: 'none', clipPath: 'inset(0px 0px round 4px)' },
      ],
      timing(820, 0, inOut),
    ),
  ];
  // Each print starts under the cover, as the stack did, and is dealt to its slot, turning over once on the way.
  const under: Box = {
    left: from.left + from.width * 0.12,
    top: from.top + from.height * 0.12,
    width: from.width * 0.76,
    height: from.height * 0.76,
  };
  dealt.forEach(({ el, slot }, i) => {
    const turn = i % 2 ? 1 : -1;
    animations.push(
      el.animate(
        [
          { transform: toward(slot, under, `rotate(${turn * 6}deg)`), opacity: 0 },
          { transform: toward(slot, under, `rotate(${turn * 10}deg)`), opacity: 1, offset: 0.12 },
          {
            transform: `translate(${(under.left - slot.left) * 0.4}px, ${(under.top - slot.top) * 0.5 - 60}px) rotate(${turn * 200}deg) scale(1.6)`,
            offset: 0.55,
          },
          { transform: `rotate(${turn * 360}deg)` },
        ],
        timing(760, 260 + i * 70, orbit),
      ),
    );
  });

  let navigated = false;
  const startedAt = performance.now();
  const navTimer = window.setTimeout(() => {
    navigated = true;
    go();
  }, 560);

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

  let landing = false;
  const land = async () => {
    if (landing || gone) return;
    landing = true;
    await settled(animations);
    if (gone) return;
    const photo = document.querySelector<HTMLElement>('.av__stage .av__img.is-active, .av__stage .av__img');
    const moves: Animation[] = [];
    if (photo) {
      const r = boxOf(photo.getBoundingClientRect());
      if (r.width > 10) moves.push(hero.animate([{ transform: 'none' }, { transform: toward(target, r) }], timing(360, 0, orbit)));
    }
    const strip = [...document.querySelectorAll<HTMLElement>('.av__strip .av__thumb')].slice(1, 1 + DEALT);
    dealt.forEach(({ el, slot }, i) => {
      const t = strip[i];
      if (!t) return;
      moves.push(
        el.animate([{ transform: 'none' }, { transform: toward(slot, boxOf(t.getBoundingClientRect())) }], timing(360, 0, orbit)),
      );
    });
    await settled([
      ...moves,
      layer.animate([{ opacity: 1 }, { opacity: 0 }], timing(320, moves.length ? 200 : 0, smooth)),
    ]);
    remove();
  };
  const onReady = () => {
    if (navigated) void land();
  };
  window.addEventListener(READY_EVENT, onReady);
  window.addEventListener('popstate', remove);
  const capTimer = window.setTimeout(() => void land(), READY_CAP_MS);
  void settled(animations).then(() => {
    if (readyAt > startedAt) void land();
  });
  return true;
}
