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
 * (under the stem, which stays), the router commits beneath it, and it lifts off the page that is there now. Whatever
 * the commit costs is spent under a colour that is not moving, and every change of colour is a fade.
 *
 *  - In: the layer is the opening's first colour, so when it lifts the gather is already playing in the same dusk.
 *  - Out: the stage raises it itself, in the black hole's colour, as the horizon floods the sky (nebula/host.ts), and it
 *    is still up when the router asks to commit.
 *
 * UNDER THE STEM. The stem's card is painted before the column, so it has to be raised over a layer that is over the
 * column. Only for the length of the navigation, and with a frame painted before the layer moves: raising it as the layer
 * went up had Firefox paint the stem again and the rise lose its first twenty frames, raising it for good had Firefox
 * redraw it with every frame of the margin's specimen on every page, and two boxes that met round the card had it redrawn
 * with every step of the fade (all recorded frame by frame, 2026-12-23).
 *
 * COST: one flat box with no image, for the length of one navigation, and one opacity animation on it at a time, on the
 * compositor. Absolute, never fixed, so Safari has no layer at a screen edge to tint its bars from.
 * Nothing is raised under Still (the callers check).
 */

/** The opening's dusk and the closing's horizon (tokens-themes.css; the engine draws the same two). */
const INK = { dusk: 'var(--nebula-deep-3)', hole: 'var(--nebula-hole)' } as const;
export type DuskInk = keyof typeof INK;

/** Milliseconds at tempo 1. The router commits from `SWAP_AT` of the way up: the next page is not painted for some frames
 *  yet, by when the layer is all but solid, and a page the same colour as the layer shows nothing through what is left. */
const RISE_MS = 460;
const SWAP_AT = 0.6;
const LIFT_MS = { dusk: 420, hole: 720 } as const;
/** A layer nothing has come to lift (a navigation that never committed) lifts by itself. */
const STRANDED_MS = 10_000;
/** The longest the lift waits for the new page to be shown. */
const PAINT_WAIT_MS = 600;

let up: { el: HTMLElement; ink: DuskInk; stranded: ReturnType<typeof setTimeout> } | null = null;

/** Is a layer standing over the page, waiting for the router's commit? */
export const duskIsUp = (): boolean => up !== null;

/**
 * Once what the page looks like now has been put on the screen, so what starts here is seen from its start. Three frames:
 * a browser that is behind holds a frame callback back until it has shown an earlier one, and Firefox runs two ahead of
 * the screen (it took a fifth of a second to show Explore's first frame). A hidden tab has no frames, and does not wait
 * for one.
 */
export const painted = (): Promise<void> =>
  new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
    setTimeout(resolve, PAINT_WAIT_MS);
  });

const stem = () => document.querySelector<HTMLElement>('.site-shell__frame .site-sidebar__inner');

/**
 * Raise the layer over the page, over `ms` after `delay` (already at the site's tempo). It sits in the shell, over the
 * column and the margin and under the stem, from the frame's top, below the phone's bar, which stays as it is. `whole`
 * puts it over the entire window instead, for a move to or from a full-screen app, where the stem comes or goes with the
 * page.
 */
export function raiseDusk(ink: DuskInk, ms: number, delay = 0, whole = false): void {
  if (up) return;
  const frame = whole ? null : document.querySelector<HTMLElement>('.site-shell__frame');
  const el = document.createElement('div');
  el.setAttribute('aria-hidden', 'true');
  el.dataset.orbitDusk = '';
  Object.assign(el.style, {
    position: 'absolute',
    insetInline: '0',
    // Measured from the shell, not put in the frame: the frame is positioned on Explore and nowhere else, so a layer in
    // it covered the phone's bar on one side of the commit and not on the other.
    insetBlockStart: `${frame?.offsetTop ?? 0}px`,
    // The whole frame, however far down the reader is and wherever the commit puts the scroll. On the body, whose height
    // is not the page's to ask for, down to the window's foot from where it is scrolled now.
    ...(frame ? { insetBlockEnd: '0' } : { blockSize: `calc(${Math.round(window.scrollY)}px + 100lvh)` }),
    zIndex: frame ? '3' : 'var(--z-dialog)',
    background: INK[ink],
    pointerEvents: 'none',
  });
  if (frame) stem()?.style.setProperty('z-index', '4');
  (frame?.parentElement ?? document.body).append(el);
  el.animate({ opacity: [0, 1] }, { duration: ms, delay, easing: 'cubic-bezier(0.4, 0, 0.4, 1)', fill: 'both' });
  up = { el, ink, stranded: setTimeout(liftDusk, STRANDED_MS) };
}

/** Lift the layer off the page beneath it, and take it away. Does nothing when none is up. */
export function liftDusk(): void {
  if (!up) return;
  const { el, ink, stranded } = up;
  up = null;
  clearTimeout(stranded);
  const lift = el.animate(
    { opacity: [1, 0] },
    { duration: LIFT_MS[ink] * tempoScale(), easing: 'cubic-bezier(0.4, 0, 0.5, 1)', fill: 'both' },
  );
  const done = () => {
    el.remove();
    if (!up) stem()?.style.removeProperty('z-index');
  };
  lift.finished.then(done, done);
}

/** Run `commit` (the router's own update) under the layer: raised first, unless the page that is leaving already did. */
export async function throughDusk(commit: () => Promise<void>): Promise<void> {
  if (!up) {
    if (document.hidden) return commit();
    const ms = RISE_MS * tempoScale();
    stem()?.style.setProperty('z-index', '4');
    await painted();
    raiseDusk('dusk', ms, 0, !document.querySelector('.site-shell__frame'));
    await new Promise((resolve) => setTimeout(resolve, ms * SWAP_AT));
  }
  try {
    await commit();
  } finally {
    void painted().then(liftDusk);
  }
}
