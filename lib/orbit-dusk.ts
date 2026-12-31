import { tempoScale } from '@/lib/tempo';

/**
 * THE DUSK between Explore and every other page (owner, 2026-12-23: "the explore page animation is the last one to
 * stutter, maybe cause of all the color changes things seem to pop in too quickly, go frame by frame").
 *
 * Explore is a dark sky and the rest of the site is the theme's ground, so the orbit turn (lib/orbit-turn.ts), which
 * swaps one page for another of the same colour, had nothing to hide the change with. Recorded frame by frame, the whole
 * window went from pale to indigo between two frames in the middle of the turn, with the old page's half-faded snapshot
 * standing over the new one for as long as the router's commit held the main thread; and on the way out a black column
 * stood on an indigo window until the next page cut in.
 *
 * So the way in and out of Explore's stage does not turn. One flat layer of the sky's own colour rises over the page
 * (but for the sidebar, which stays), the router commits beneath it, and it lifts off the page that is there now. Whatever
 * the commit costs is spent under a colour that is not moving, and every change of colour is a fade.
 *
 *  - In: the layer is the opening's first colour, so when it lifts the gather is already playing in the same dusk.
 *  - Out: the stage raises it itself, in the black hole's colour, as the horizon floods the sky (nebula/host.ts), and it
 *    is still up when the router asks to commit.
 *
 * UNDER THE PLACES. The sidebar's words and the planet they stand on (components/shell/) stay in view, so the layer is two
 * boxes: one over the page past the sidebar, and one behind the sidebar. While it stands, the words take the ink that
 * reads on it (`data-dusk` on the shell, site-shell.css).
 *
 * COST: two flat boxes with no image, for the length of one navigation, one opacity animation on each at a time, on the
 * compositor, and one layout read. Absolute, never fixed, so Safari has no layer at a screen edge to tint its
 * bars from.
 * Nothing is raised under Still (the callers check).
 */

/** The opening's dusk and the closing's horizon (tokens-themes.css; the engine draws the same two). */
const INK = { dusk: 'var(--nebula-deep-3)', hole: 'var(--nebula-hole)' } as const;
export type DuskInk = keyof typeof INK;

/** Milliseconds at tempo 1. The router commits from `SWAP_AT` of the way up: the next page is not painted for some frames
 *  yet, by when the layer is all but solid, and a page the same colour as the layer shows nothing through what is left. */
const RISE_MS = 460;
export const SWAP_AT = 0.6;
const LIFT_MS = { dusk: 420, hole: 720 } as const;
/** A layer nothing has come to lift (a navigation that never committed) lifts by itself. */
const STRANDED_MS = 10_000;
/** The longest the lift waits for the new page to be shown. */
const PAINT_WAIT_MS = 600;

let up: {
  boxes: HTMLElement[];
  shell: HTMLElement | null;
  ink: DuskInk;
  stranded: ReturnType<typeof setTimeout>;
} | null = null;

/** Is a layer standing over the page, waiting for the router's commit? */
export const duskIsUp = (): boolean => up !== null;

/**
 * Once what the page looks like now has been painted, so what starts here is seen from its start. Two frames: a browser
 * that is behind holds the second back until it has dealt with the first. A hidden tab has no frames, and does not wait
 * for one.
 */
export const painted = (): Promise<void> =>
  new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
    setTimeout(resolve, PAINT_WAIT_MS);
  });

function box(ink: DuskInk, style: Partial<CSSStyleDeclaration>): HTMLElement {
  const el = document.createElement('div');
  el.setAttribute('aria-hidden', 'true');
  el.dataset.orbitDusk = '';
  Object.assign(el.style, { position: 'absolute', background: INK[ink], pointerEvents: 'none' }, style);
  return el;
}

/** The layer's boxes, in the page: one, or two where there is a sidebar. */
function lay(ink: DuskInk, whole: boolean): { boxes: HTMLElement[]; shell: HTMLElement | null } {
  const frame = whole ? null : document.querySelector<HTMLElement>('.site-shell__frame');
  if (!frame) {
    // On the body, whose height is not the page's to ask for: down to the window's foot from where it is scrolled now.
    const over = box(ink, {
      insetInline: '0',
      insetBlockStart: '0',
      blockSize: `calc(${Math.round(window.scrollY)}px + 100lvh)`,
      zIndex: 'var(--z-dialog)',
    });
    document.body.append(over);
    return { boxes: [over], shell: null };
  }
  const at = frame.querySelector<HTMLElement>('.site-sidebar')?.getBoundingClientRect();
  const rtl = document.documentElement.getAttribute('dir') === 'rtl';
  // Not the window's box: the room kept for a scrollbar is in that, and at the start in Arabic.
  const page = frame.getBoundingClientRect();
  // Where the boxes meet: a whole pixel, at the sidebar's end edge.
  const seam = at?.width ? Math.round(rtl ? page.right - at.left : at.right - page.left) : 0;
  // From the shell, not the frame: the frame is positioned on Explore and nowhere else, so a layer in it covered the
  // phone's bar on one side of the commit and not on the other. The whole frame, wherever the commit puts the scroll.
  const tall = { insetBlockStart: `${frame.offsetTop}px`, insetBlockEnd: '0' };
  const over = box(ink, { ...tall, insetInlineStart: `${seam}px`, insetInlineEnd: '0', zIndex: '3' });
  const shell = frame.parentElement ?? document.body;
  shell.append(over);
  if (!seam) return { boxes: [over], shell: null };
  // Level with the planet, or under it where it stands on Explore's sky, so everything of the sidebar is drawn over it.
  const under = box(ink, { ...tall, insetInlineStart: '0', inlineSize: `${seam}px`, zIndex: '0' });
  // Over that sky, which is in the frame: under it, this side darkened after the other, with an edge between them.
  if (frame.querySelector('.xn')) frame.after(under);
  else frame.before(under);
  return { boxes: [under, over], shell };
}

/**
 * Raise the layer over the page, over `ms` after `delay` (already at the site's tempo). It covers the shell but for the
 * sidebar and the phone's bar, which stay as they are. `whole` puts it over the entire window instead, for a move to
 * or from a full-screen app, where the sidebar comes or goes with the page.
 */
export function raiseDusk(ink: DuskInk, ms: number, delay = 0, whole = false): void {
  if (up) return;
  const { boxes, shell } = lay(ink, whole);
  shell?.setAttribute('data-dusk', ink);
  for (const el of boxes) {
    el.animate({ opacity: [0, 1] }, { duration: ms, delay, easing: 'cubic-bezier(0.4, 0, 0.4, 1)', fill: 'both' });
  }
  up = { boxes, shell, ink, stranded: setTimeout(liftDusk, STRANDED_MS) };
}

/** Lift the layer off the page beneath it, and take it away. Does nothing when none is up. */
export function liftDusk(): void {
  if (!up) return;
  const { boxes, shell, ink, stranded } = up;
  up = null;
  clearTimeout(stranded);
  shell?.removeAttribute('data-dusk');
  // The planet comes down to where it stands on every other page (globe-nav.css), and stays over it.
  if (shell) shell.querySelector('.site-shell__frame')?.before(boxes[0]!);
  for (const el of boxes) {
    const lift = el.animate(
      { opacity: [1, 0] },
      { duration: LIFT_MS[ink] * tempoScale(), easing: 'cubic-bezier(0.4, 0, 0.5, 1)', fill: 'both' },
    );
    const done = () => el.remove();
    lift.finished.then(done, done);
  }
}

/** Run `commit` (the router's own update) under the layer: raised first, unless the page that is leaving already did. */
export async function throughDusk(commit: () => Promise<void>): Promise<void> {
  if (!up) {
    if (document.hidden) return commit();
    const ms = RISE_MS * tempoScale();
    raiseDusk('dusk', ms, 0, !document.querySelector('.site-shell__frame'));
    await new Promise((resolve) => setTimeout(resolve, ms * SWAP_AT));
  }
  try {
    await commit();
  } finally {
    void painted().then(liftDusk);
  }
}
