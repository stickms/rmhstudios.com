/**
 * The space behind a page and the way from one page to the next (docs/design/epoch.md). The page as the server sent it has
 * its view of the space as a drawing (`.set-ground`, web-rs/crates/ui/src/ground.rs). This puts a canvas in that drawing's
 * place which a worker of its own draws (./worker.ts), and that stays while pages change: a press starts the space
 * turning, the next page's colour opens as a drop where the hand was, and the page itself swings in on the globe's arm.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { VIEW } from './fibres';
import { canDraw, inksOf, listen, tell } from './engine';
import { setOf, viewOf } from './sets';
import type { Inks, Size } from './worker';

const root = document.documentElement;
/**
 * Out, and in. A page starts to go at the press: that is the answer, and the browser has made it a layer of its own by the
 * time the next one is here. It waits at `DIM` for a page that is slow to come. The next page takes its place once this one
 * is nearly gone (`GONE`), because that holds up everything but the compositor: a browser that shows nothing meanwhile
 * (Firefox, on a slow machine) would cut from one page to the other.
 */
const OUT = 110;
const DIM = 0.3;
const GONE = 80;
const IN = 520;
/** A spring that comes to rest without going past, as an easing. */
const REST =
  'linear(0, 0.034 2.6%, 0.127 5.6%, 0.401 13.3%, 0.565 18.9%, 0.697 24.7%, 0.794 30.4%, 0.868 36.6%, 0.919 43.2%, 0.956 51%, 0.981 61%, 0.995 75%, 1)';

type Hand = { x: number; y: number; at: number };

export function startSpace(): void {
  const drawn = () => document.querySelector<SVGSVGElement>('.set-ground');
  if (!canDraw() || !drawn()) return;

  const canvas = document.createElement('canvas');
  canvas.className = 'space';
  canvas.setAttribute('aria-hidden', 'true');
  // The router leaves it where it is (web-rs/crates/client/pages.js).
  canvas.dataset.rmhStays = '';
  document.body.append(canvas);

  const wide = matchMedia('(min-width: 1024px)');

  const view = (): number[] | null => {
    const numbers = drawn()?.dataset.view?.split(' ').map(Number);
    return numbers?.length === VIEW.length ? numbers : null;
  };
  const inks = () => inksOf();
  const size = (): Size => ({
    width: canvas.clientWidth,
    height: canvas.clientHeight,
    dpr: devicePixelRatio,
    flip: root.dir === 'rtl',
    foot: wide.matches ? 0 : 256,
  });

  const seen = view();
  if (!seen) return canvas.remove();
  let known = seen.join();
  let told = '';
  /** The space is already the next page's. */
  let ahead = false;
  const off = canvas.transferControlToOffscreen();
  tell({ to: 'start', canvas: off, size: size(), view: seen, inks: inks() }, [off]);
  // Where a visit begins on Home the drawing is on its way out of the title (ground.css): the canvas takes over when it is
  // there, or when the reader goes on.
  let here = false;
  const show = () => here && root.toggleAttribute('data-space', true);
  const born = Promise.allSettled((drawn()?.getAnimations() ?? []).map((a) => a.finished));
  document.addEventListener('rmh:go', show);
  listen(
    (said) => {
      if (said !== 'ready') return;
      here = true;
      void born.then(show);
    },
    () => {
      root.removeAttribute('data-space');
      canvas.remove();
    },
  );

  // ── What the space hears ────────────────────────────────────────────────────────────────────────────────────

  new ResizeObserver(() => canvas.clientWidth && tell({ to: 'size', size: size() })).observe(canvas);
  let looks = 0;
  new MutationObserver(() => {
    // Once a frame, when the styles are worked out in any case.
    looks ||= requestAnimationFrame(() => {
      looks = 0;
      const now = inks();
      // A page that has just come told them itself, and one that is on its way has the space already.
      if (ahead || view()?.join() !== known || told === JSON.stringify(now)) return;
      told = JSON.stringify(now);
      tell({ to: 'inks', inks: now });
    });
  }).observe(root, { attributes: true, attributeFilter: ['class', 'data-user-theme', 'style'] });
  addEventListener('scroll', () => motionStill() || tell({ to: 'scroll', top: scrollY, space: wide.matches }), {
    passive: true,
  });

  let hand: Hand | null = null;
  document.addEventListener(
    'pointerdown',
    ({ clientX, clientY, timeStamp }) => {
      hand = { x: clientX, y: clientY, at: timeStamp };
    },
    { capture: true, passive: true },
  );

  // ── From page to page ───────────────────────────────────────────────────────────────────────────────────────

  const places = () => [
    ...document.querySelectorAll<HTMLAnchorElement>('.site-sidebar a[href], .globe-nav__pin[href]'),
  ];
  const place = (path: string) => {
    const all = places().map((a) => new URL(a.href).pathname);
    return all.findLastIndex((p) => p === path || (p.length > 1 && path.startsWith(`${p}/`)));
  };
  let way = 1;
  let leaving: Animation[] = [];
  let giveUp: ReturnType<typeof setTimeout> | undefined;

  /** The globe's arm: the page is held at its far end, and swings round the globe with it. */
  const arm = (el: HTMLElement) => {
    const [middle, side] = [innerHeight / 2 + scrollY - el.offsetTop, root.dir === 'rtl'];
    el.style.transformOrigin = wide.matches
      ? `${side ? 'calc(100% + 720px)' : '-720px'} ${middle}px`
      : `50% ${middle + innerHeight * 0.75}px`;
    return wide.matches ? (side ? -1 : 1) * 5 : -9;
  };
  const main = () => document.querySelector<HTMLElement>('main');
  /** What stands beside the page and goes with it, in its own place. */
  const beside = () => [...document.querySelectorAll<HTMLElement>('.site-margin, .altimeter')];

  /** The space turns to another page's view, and its colour opens as a drop where the hand was. */
  function turn(next: number[], now: Inks): void {
    const say = JSON.stringify(now);
    if (known === next.join() && told === say) return;
    [known, told] = [next.join(), say];
    const box = canvas.getBoundingClientRect();
    const recent = hand && performance.now() - hand.at < 1500 ? hand : null;
    const from: [number, number] = recent
      ? [recent.x - box.left, recent.y - box.top]
      : [way > 0 ? box.width : 0, box.height / 2];
    tell({ to: 'turn', view: next, inks: now, from, way });
  }

  document.addEventListener('rmh:go', (event) => {
    const { url, back } = (event as CustomEvent<{ url: string; back: boolean }>).detail;
    const [from, to] = [place(location.pathname), place(new URL(url).pathname)];
    way = back || (to >= 0 && to < from) ? -1 : 1;
    if (motionStill()) return;
    // A place whose colour is known opens at once, under the hand: the page that leaves goes away over it.
    const set = setOf(new URL(url).pathname);
    ahead = set !== undefined;
    if (set) turn(viewOf(set), inksOf(set));
    else tell({ to: 'leave', way });
    for (const past of leaving) past.cancel();
    leaving = goes(1, DIM);
    // Should no page come, this one is still here. (The timer would hold on to a page that has left.)
    clearTimeout(giveUp);
    giveUp = setTimeout(() => leaving.forEach((past) => past.cancel()), 9000);
  });

  /** The page swings away from the window as far as it fades, and what stands beside it fades with it. */
  const goes = (from: number, to: number): Animation[] => {
    const el = main();
    if (!el || document.hidden) return [];
    const deg = arm(el) * way * -0.7;
    const how = { duration: OUT, easing: to ? 'ease-out' : 'linear', fill: 'both' } as const;
    const seen = (opacity: number) => ({ transform: `rotate(${deg * (1 - opacity)}deg)`, opacity });
    return [
      el.animate([seen(from), seen(to)], how),
      ...beside().map((side) => side.animate([{ opacity: from }, { opacity: to }], how)),
    ];
  };

  document.addEventListener('rmh:out', (event) => {
    const el = main();
    if (!el || motionStill() || document.hidden) return;
    const { wait } = (event as CustomEvent<{ wait: Promise<unknown>[] }>).detail;
    const late = performance.now() + 400;
    // The rest of the way, from where it is.
    const past = leaving;
    leaving = goes(Number(getComputedStyle(el).opacity), 0);
    for (const way of past) way.cancel();
    wait.push(
      new Promise<void>((done) => {
        const look = () =>
          Number(leaving[0]?.currentTime ?? OUT) >= GONE || performance.now() > late
            ? done()
            : requestAnimationFrame(look);
        look();
      }),
    );
  });

  document.addEventListener('rmh:page', (event) => {
    if ((event as CustomEvent<{ filled?: boolean } | null>).detail?.filled) return;
    clearTimeout(giveUp);
    for (const way of leaving) way.cancel();
    leaving = [];
    ahead = false;
    const next = view();
    if (!next) return root.removeAttribute('data-space');
    root.toggleAttribute('data-space', true);
    const still = motionStill();
    if (still) {
      const now = inks();
      [known, told] = [next.join(), JSON.stringify(now)];
      tell({ to: 'start', size: size(), view: next, inks: now });
    } else turn(next, inks());
    hand = null;
    const el = main();
    if (!el || still) return;
    const deg = arm(el) * way;
    const coming = [
      el.animate(
        [{ transform: `rotate(${deg}deg)`, opacity: 0 }, { opacity: 1, offset: 0.45 }, { transform: 'none' }],
        { duration: IN, easing: REST, fill: 'backwards' },
      ),
    ];
    coming[0]!.onfinish = () => el.style.removeProperty('transform-origin');
    for (const side of beside())
      coming.push(side.animate([{ opacity: 0 }, { opacity: 1 }], { duration: IN / 2, delay: 90, fill: 'backwards' }));
    // Its first picture is the dear one. The swing starts from it, not under it.
    for (const way of coming) way.pause();
    requestAnimationFrame(() => requestAnimationFrame(() => coming.forEach((way) => way.play())));
  });
}
