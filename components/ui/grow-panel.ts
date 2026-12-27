import { motionStill } from '@/lib/appearance/prefs';
import { tempoScale } from '@/lib/tempo';

/**
 * A ROUND TRIGGER THAT GROWS INTO ITS PANEL, as one shape (owner, 2026-12-27: "i want it to be one contiguous shape, like
 * it's animated growing out of the profile circle smoothly"). The panel stands over the trigger, corner on corner
 * (`AnchoredMenu over`). Its `[data-grow='shape']` is the surface, with the border and the shadow: it starts as the
 * trigger's own circle and its far edges run out to the panel's, the width a little ahead of the height, so it swells
 * sideways and then pours down. `[data-grow='body']` is the content, cut to the same outline in the same frames. Each
 * `[data-grow='row']` fades in as the edge reaches it, and where its text begins at the edge that moves it travels with
 * that edge, so no word is ever seen cut in half. The close is the same motion back into the circle, from wherever
 * the shape is.
 *
 * COST: while it plays (about half a second) one absolutely placed box and one clip are redrawn a frame, on nothing but
 * this small panel. Nothing runs once it has settled. Under Still the panel is simply there.
 */

const OPEN_MS = 800;
const CLOSE_MS = 560;
const STEPS = 40;

/** How long the close takes on screen, ms: what `AnchoredMenu`'s `closeMs` holds the panel for. */
export const growCloseMs = (): number => CLOSE_MS * tempoScale();

/** A critically damped spring from 0 to 1: it starts from rest, gets away fast and lands without a bounce. */
export function settle(t: number, stiffness: number): number {
  const at = (x: number) => 1 - (1 + stiffness * x) * Math.exp(-stiffness * x);
  return at(Math.min(1, Math.max(0, t))) / at(1);
}

/** How far the shape has grown, 0 (the circle) to 1 (the panel), each way. */
export interface Grown {
  w: number;
  h: number;
}

/** Where the shape is, `t` (0 to 1) of the way from one size to another. */
export function grownAt(from: Grown, to: Grown, t: number): Grown {
  const w = settle(t, 10);
  const h = settle(t, 7.5);
  return { w: from.w + (to.w - from.w) * w, h: from.h + (to.h - from.h) * h };
}

/** How far a row whose text begins at the moving edge is from its place, px. */
export const carried = (w: number, d: number, width: number): number => (1 - w) * (width - d);

/** The outline at a size: what is still missing from the panel's far edges, and the corner, fuller while it moves. */
export function outline({ w, h }: Grown, d: number, radius: number, corner: 'left' | 'right') {
  const missing = (grown: number) => `calc(${((1 - grown) * 100).toFixed(3)}% - ${((1 - grown) * d).toFixed(3)}px)`;
  const far = missing(w);
  const inset = corner === 'right' ? `0 0 ${missing(h)} ${far}` : `0 ${far} ${missing(h)} 0`;
  const round = d / 2 + (radius - d / 2) * h + 8 * Math.sin(Math.PI * Math.min(1, Math.max(0, h)));
  return { inset, round: `${round.toFixed(2)}px` };
}

export interface GrowOptions {
  /** The trigger's diameter, px. */
  d: number;
  /** The panel's own corner, px. */
  radius: number;
  /** The panel's top corner that the trigger stands in. */
  corner: 'left' | 'right';
}

/** Takes hold of a panel that has just been mounted. `open` and `close` play from wherever the shape is. */
export function growPanel(panel: HTMLElement, { d, radius, corner }: GrowOptions) {
  const part = (name: string) => Array.from(panel.querySelectorAll<HTMLElement>(`[data-grow='${name}']`));
  const [shape] = part('shape');
  const [body] = part('body');
  const rows = part('row');
  let from: Grown = { w: 0, h: 0 };
  let to: Grown = from;
  let playing: Animation[] = [];

  const now = (): Grown => {
    const [move] = playing;
    const ms = Number(move?.effect?.getTiming().duration ?? 0);
    return move && ms > 0 ? grownAt(from, to, Number(move.currentTime ?? ms) / ms) : to;
  };

  const play = (target: Grown, ms: number, opening: boolean) => {
    if (!shape || !body || motionStill()) return;
    from = now();
    to = target;
    const seen = rows.map((row) => (playing.length ? Number(getComputedStyle(row).opacity) : 0));
    for (const move of playing) move.cancel();
    const sizes = Array.from({ length: STEPS + 1 }, (_, i) => grownAt(from, to, i / STEPS));
    const outlines = sizes.map((size) => outline(size, d, radius, corner));
    const startsAt = getComputedStyle(panel).direction === 'rtl' ? 'right' : 'left';
    const carry = sizes.map(({ w }) => ({
      transform:
        startsAt === corner
          ? 'none'
          : `translateX(${(corner === 'right' ? 1 : -1) * carried(w, d, panel.offsetWidth)}px)`,
    }));
    const duration = ms * tempoScale();
    const timing: KeyframeAnimationOptions = { duration, fill: 'both' };
    const flat = 'var(--site-bg)';
    const sheet = 'var(--lq-sheet)';
    playing = [
      shape.animate(
        outlines.map(({ inset, round }) => ({ inset, borderRadius: round })),
        timing,
      ),
      body.animate(
        outlines.map(({ inset, round }) => ({ clipPath: `inset(${inset} round ${round})` })),
        timing,
      ),
      // The circle is drawn on the page's own ground and the panel is a raised sheet: one becomes the other on the way.
      shape.animate(
        [
          {
            backgroundColor: opening ? flat : sheet,
            boxShadow: opening ? '0 0 0 transparent' : 'var(--site-depth-lift)',
          },
          {
            backgroundColor: opening ? sheet : flat,
            boxShadow: opening ? 'var(--site-depth-lift)' : '0 0 0 transparent',
          },
        ],
        { ...timing, easing: 'ease-out' },
      ),
      ...rows.map((row) => row.animate(carry, timing)),
      ...rows.map((row, i) =>
        row.animate(
          opening ? [{ opacity: seen[i] }, { opacity: 1 }] : [{ opacity: seen[i] }, { opacity: 0 }],
          opening
            ? {
                duration: 340 * tempoScale(),
                delay: (130 + i * 45) * tempoScale(),
                easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
                fill: 'both',
              }
            : { duration: 200 * tempoScale(), easing: 'ease', fill: 'both' },
        ),
      ),
    ];
  };

  return {
    open: () => play({ w: 1, h: 1 }, OPEN_MS, true),
    close: () => play({ w: 0, h: 0 }, CLOSE_MS, false),
    /** Lets go of the panel, which is then simply as the stylesheet has it. */
    stop: () => {
      for (const move of playing) move.cancel();
    },
  };
}
