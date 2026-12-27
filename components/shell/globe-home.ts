import { motionStill } from '@/lib/appearance/prefs';
import { tempoScale } from '@/lib/tempo';

/**
 * WHERE THE DOCKED GLOBE LIVES ON DESKTOP (owner, 2026-12-27: "a smooth animation moving the liquid globe to the right
 * sidebar if the left gets too long (replacing the 'geometric shapes')"). Its home is the bulb at the stem's foot. When
 * the places and the open page's index are taller than the room above the bulb (use-stem-fit.ts), it moves to the
 * margin, into the specimen's box, and the stem runs its places to its foot. It comes home when the list is short again.
 *
 * STATE is `data-globe="margin"` on the shell's frame; site-shell.css, specimen.css and globe-nav.css read it. There the
 * globe's box is laid over the margin's as it otherwise is over the stem's: the same track, the same sticky offset
 * (`--margin-stick`) and the same height (`--home-h`), so the two scroll and rubber-band as one.
 *
 * COST: a move is one compositor transform on the dock for 700ms (24 keyframes worked out once), plus the renderer's
 * frames for the same time. At rest nothing runs.
 */
export type GlobeHome = 'stem' | 'margin';

/** How long the globe takes to cross, ms, before the site's tempo. */
const CROSS_MS = 700;
const STEPS = 24;

/** The margin's box for the globe, or null where the margin is not displayed (under 1280px, or a page without one). */
export function marginBox(frame: HTMLElement): HTMLElement | null {
  const box = frame.querySelector<HTMLElement>('.site-margin__specimen');
  return box && box.offsetHeight > 0 ? box : null;
}

/** Lays the globe's box over the margin's and puts the ball on the specimen's centre. */
function layOverMargin(frame: HTMLElement, nav: HTMLElement, dock: HTMLElement): void {
  const box = marginBox(frame);
  const margin = box?.closest<HTMLElement>('.site-margin');
  if (!box || !margin) return;
  nav.style.setProperty('--home-h', `${margin.offsetHeight}px`);
  const from = box.getBoundingClientRect().top - margin.getBoundingClientRect().top;
  nav.style.setProperty('--home-y', `${Math.round(from + (box.offsetHeight - dock.offsetHeight) / 2)}px`);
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
 * Safe to call on every fit: in the same home it only follows the margin's size.
 */
export function setGlobeHome(frame: HTMLElement, home: GlobeHome, live: boolean): void {
  const nav = frame.querySelector<HTMLElement>('.globe-nav');
  const dock = nav?.querySelector<HTMLElement>('.globe-nav__dock');
  if (!nav || !dock) return;
  const was: GlobeHome = frame.dataset.globe === 'margin' ? 'margin' : 'stem';
  // From where it is on screen, so a move that is turned round halfway starts there.
  const from = was === home ? null : dock.getBoundingClientRect();
  if (home === 'margin') {
    frame.dataset.globe = 'margin';
    layOverMargin(frame, nav, dock);
  } else {
    delete frame.dataset.globe;
  }
  if (!from) return;
  for (const move of dock.getAnimations()) move.cancel();
  if (motionStill() || nav.hasAttribute('data-open')) return;
  if (!live) {
    dock.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 240, easing: 'ease' });
    return;
  }
  const to = dock.getBoundingClientRect();
  if (from.width === 0 || to.width === 0) return;
  const ms = CROSS_MS * tempoScale();
  dock.animate(
    crossing(
      from.left + from.width / 2 - to.left - to.width / 2,
      from.top + from.height / 2 - to.top - to.height / 2,
      from.width / to.width,
    ),
    { duration: ms },
  );
  void import('@/lib/chrome').then((m) => m.animateChrome(ms));
}

/**
 * An open globe stands in the middle of the window. From the bulb that travel is a sum in globe-nav.css; from the margin
 * it depends on how far the page is scrolled, so it is read here, before the opening's first frame, and again if the page
 * scrolls under the open globe. Returns the cleanup, or undefined when the globe is at home.
 */
export function aimFromMargin(nav: HTMLElement): (() => void) | undefined {
  const dock = nav.querySelector<HTMLElement>('.globe-nav__dock');
  if (!dock || nav.parentElement?.dataset.globe !== 'margin') return undefined;
  for (const move of dock.getAnimations()) move.finish();
  const aim = () => {
    const at = dock.getBoundingClientRect();
    // The visible page's middle, which a classic scrollbar is not part of.
    const dx = document.documentElement.clientWidth / 2 - at.left - at.width / 2;
    const rtl = document.documentElement.dir === 'rtl';
    nav.style.setProperty('--globe-shift', `${Math.round(rtl ? -dx : dx)}px`);
    nav.style.setProperty('--globe-travel', `${Math.round(at.top + at.height / 2 - window.innerHeight / 2)}px`);
  };
  aim();
  window.addEventListener('scroll', aim, { passive: true });
  window.addEventListener('resize', aim, { passive: true });
  return () => {
    window.removeEventListener('scroll', aim);
    window.removeEventListener('resize', aim);
    // Closed, the globe has no travel; left here they would outrank the stylesheet's once it is back in the bulb.
    nav.style.removeProperty('--globe-shift');
    nav.style.removeProperty('--globe-travel');
  };
}
