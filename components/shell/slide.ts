import { tempoScale } from '@/lib/tempo';
import { holdUntilCalm } from './calm';

/**
 * ONE MOVE FOR THE SHELL. When the stem's list and the globe trade room, everything they push goes to its new place in
 * the same time on the same curve: the stem's rows (use-stem-fit.ts), the margin's sections and foot (globe-home.ts).
 * Layout changes at once; each element is then drawn from where it was and slid home, on `transform` and `opacity` only,
 * so nothing lays out on the way and an element that is turned round halfway starts from where it is on screen. The one
 * exception is the stem's own foot (`footFrom`). Every move waits at its first frame for the page to settle (./calm.ts).
 */

/** How long a move takes, ms, before the site's tempo. site-shell.css gives the bulb and the pool the same. */
export const MOVE_MS = 700;
/** `--ease-orbit` (app/globals/tokens-themes.css): fast away, a soft landing. */
export const MOVE_EASE = 'cubic-bezier(0.2, 0.8, 0.2, 1)';
/** Orbit's shortest step, ms, before the tempo: a row that gives way is gone before the next one crosses it. */
const LEAVE_MS = 240;

const moving = new WeakMap<Element, Animation>();

/** How far from its place an element is drawn right now, px down. */
export function slidOffset(el: Element, pseudo?: string): number {
  if (!pseudo && (moving.get(el)?.playState ?? 'finished') === 'finished') return 0;
  const { transform } = getComputedStyle(el, pseudo);
  return transform && transform !== 'none' ? new DOMMatrix(transform).m42 : 0;
}

/** Plays `frames` on an element in place of whatever move it was making. */
function play(el: Element, frames: Keyframe[], ms: number, pseudoElement?: string, wait = 0): void {
  if (!pseudoElement) moving.get(el)?.cancel();
  const move = el.animate(frames, {
    duration: ms * tempoScale(),
    delay: wait * tempoScale(),
    fill: 'backwards',
    easing: MOVE_EASE,
    pseudoElement,
  });
  holdUntilCalm(move);
  if (!pseudoElement) moving.set(el, move);
}

/** Slides an element home from `dy` px below its place, after `wait` ms there. */
export function slideFrom(el: Element, dy: number, { pseudo, wait }: { pseudo?: string; wait?: number } = {}): void {
  play(el, [{ transform: `translateY(${dy}px)` }, { transform: 'none' }], MOVE_MS, pseudo, wait);
}

/** A row that has just been given room: it comes up in its place. */
export function comeIn(el: Element): void {
  play(
    el,
    [
      { opacity: 0, transform: 'translateY(-6px)' },
      { opacity: 1, transform: 'none' },
    ],
    MOVE_MS,
  );
}

/** A row that has just given its room up (it is hidden, and takes none): it fades where it was. */
export function goOut(el: Element, dy: number): void {
  const at = `translateY(${dy}px)`;
  play(
    el,
    [
      { opacity: 1, visibility: 'visible', transform: at },
      { opacity: 0, visibility: 'visible', transform: at },
    ],
    LEAVE_MS,
  );
}

/** Uncovers an element from its top as what is under it moves down out of its way. */
export function unfold(el: Element, hidden: number): void {
  play(el, [{ clipPath: `inset(0 0 ${hidden}px 0)` }, { clipPath: 'inset(0)' }], MOVE_MS);
}

/**
 * Runs the foot of the stem's surface (absolutely placed, empty) from `from` px above the box's to `to`. An inset and not
 * a transform, which would squash its corners: one empty box is laid out and painted a frame, for the move alone.
 */
export function footFrom(el: Element, from: number, to: number): void {
  play(el, [{ insetBlockEnd: `${from}px` }, { insetBlockEnd: `${to}px` }], MOVE_MS);
}
