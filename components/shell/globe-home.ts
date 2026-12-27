import { motionStill } from '@/lib/appearance/prefs';
import { tempoScale } from '@/lib/tempo';
import { holdUntilCalm, whenCalm } from './calm';
import { slideFrom, slidOffset } from './slide';

/**
 * WHERE THE DOCKED GLOBE LIVES ON DESKTOP (owner, 2026-12-27: "a smooth animation moving the liquid globe to the right
 * sidebar if the left gets too long"; "when the left sidebar overflows, move the globe to the top of the right"). Its
 * home is the bulb at the stem's foot. When the places and the open page's index are taller than the room above the
 * bulb (use-stem-fit.ts), it moves to the margin's head, which is always in view, and the stem runs its places to its
 * foot. It comes home when the list is short again.
 *
 * STATE is `data-globe="margin"` on the shell's frame; site-shell.css and globe-nav.css read it and place everything, so
 * nothing here is measured but the two ends of the move: the globe crosses the page, and the margin's sections slide
 * down out of its way, or back up behind it (./slide.ts), with the ground they pass under. All of it stands at its first
 * frame until the page that brought it on has settled (./calm.ts).
 *
 * COST: transforms on the dock, the margin's notes, its foot and the head's ground for about half a second, plus the
 * renderer's frames for the same time. At rest nothing runs.
 */
export type GlobeHome = 'stem' | 'margin';

/** How long the globe takes to cross, ms, before the site's tempo: a little longer than the rows, so it lands last. */
const CROSS_MS = 900;
/** How long the margin's sections wait before they follow a globe that leaves, ms: until it is clear of them. */
const CLEAR_MS = 220;
const STEPS = 32;
/** What fades or reshapes by a CSS transition when `data-globe` changes. */
const FADES = '.site-sidebar__globe-space, .site-sidebar__surface, .site-margin__pin';

/** Whether the margin is displayed (from 1280px, and not on a page without one), so the globe can go there. */
export function hasMargin(frame: HTMLElement): boolean {
  return (frame.querySelector<HTMLElement>('.site-margin__pin')?.offsetHeight ?? 0) > 0;
}

/** The path across: an ease in and out, lifted a little in the middle, the ball drawn long by its speed. */
export function crossing(dx: number, dy: number, scale: number): Keyframe[] {
  const lift = Math.min(96, Math.abs(dx) * 0.08);
  return Array.from({ length: STEPS + 1 }, (_, i) => {
    const t = i / STEPS;
    const e = t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2;
    const arc = Math.sin(Math.PI * e);
    const size = scale + (1 - scale) * e;
    const x = dx * (1 - e);
    const y = dy * (1 - e) - lift * arc;
    return {
      transform: `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px) scale(${(size * (1 + 0.14 * arc)).toFixed(3)}, ${(size * (1 - 0.09 * arc)).toFixed(3)})`,
    };
  });
}

/**
 * Puts the globe in `home`. `live` moves it there; otherwise (the page's first fit, or under Still) it is simply there.
 * Safe to call on every fit: in the same home it does nothing.
 */
export function setGlobeHome(frame: HTMLElement, home: GlobeHome, live: boolean): void {
  const nav = frame.querySelector<HTMLElement>('.globe-nav');
  const dock = nav?.querySelector<HTMLElement>('.globe-nav__dock');
  if (!nav || !dock || (frame.dataset.globe === 'margin' ? 'margin' : 'stem') === home) return;
  const pin = frame.querySelector<HTMLElement>('.site-margin__pin');
  const riders = Array.from(frame.querySelectorAll<HTMLElement>('.site-margin__notes, .site-margin__dock'));
  // From where each is on screen, so a move that is turned round halfway starts there.
  const from = dock.getBoundingClientRect();
  const were = riders.map((el) => el.getBoundingClientRect().top);
  const edge = pin ? pin.offsetHeight + slidOffset(pin, '::before') : 0;

  if (home === 'margin') frame.dataset.globe = 'margin';
  else delete frame.dataset.globe;

  for (const move of dock.getAnimations()) move.cancel();
  if (motionStill() || nav.hasAttribute('data-open')) return;
  if (!live) {
    dock.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, easing: 'ease' });
    return;
  }
  const to = dock.getBoundingClientRect();
  if (from.width === 0 || to.width === 0) return;
  const ms = CROSS_MS * tempoScale();
  const move = dock.animate(
    crossing(
      from.left + from.width / 2 - to.left - to.width / 2,
      from.top + from.height / 2 - to.top - to.height / 2,
      from.width / to.width,
    ),
    { duration: ms },
  );
  holdUntilCalm(move);
  frame.dataset.globeMoves = '';
  const landed = () => {
    if (!dock.getAnimations().length) delete frame.dataset.globeMoves;
  };
  move.finished.then(landed, landed);
  // The bulb and the margin's pool fade as the globe goes and comes (site-shell.css), so they wait with it.
  for (const place of [frame.querySelector('.site-sidebar__inner'), pin]) {
    for (const fade of place?.getAnimations({ subtree: true }) ?? []) {
      if (fade instanceof CSSTransition && (fade.effect as KeyframeEffect).target?.matches(FADES)) holdUntilCalm(fade);
    }
  }
  const chrome = import('@/lib/chrome');
  whenCalm(() => void chrome.then((m) => m.animateChrome(ms)));
  if (!pin?.offsetHeight) return;
  const wait = home === 'stem' ? CLEAR_MS : 0;
  slideFrom(pin, edge - pin.offsetHeight, { pseudo: '::before', wait });
  riders.forEach((el, i) => {
    const dy = were[i]! - (el.getBoundingClientRect().top - slidOffset(el));
    if (Math.abs(dy) > 0.5) slideFrom(el, dy, { wait });
  });
}

/** Lands a globe that is still crossing, so it opens from its place (GlobeNav.tsx). */
export function landGlobe(nav: HTMLElement): void {
  for (const move of nav.querySelector('.globe-nav__dock')?.getAnimations() ?? []) move.finish();
}
