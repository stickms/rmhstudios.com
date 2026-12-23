import { tempoScale } from '@/lib/tempo';
import {
  orbitTransitionsSupported,
  orbitTypeNow,
  setOrbitTurn,
  type MoveInfo,
  type OrbitType,
} from '@/lib/orbit-transition';
import { duskIsUp, throughDusk } from '@/lib/orbit-dusk';

/**
 * THE TURN, AROUND THE COMMIT, NOT INSIDE IT (owner, 2026-12-15: "a lot of the navigation animations are choppy or need
 * to 'load' first ... remove this choppiness completely, not just masking it").
 *
 * The router used to render the next page inside the view transition's update callback. While that callback runs the
 * browser holds the screen, compositor animations included, so every turn began with a freeze as long as the next
 * page's render, style and layout: 250 to 850ms on a mid-range phone (measured on a production build at 4x CPU). This
 * module takes the turn from the router (lib/orbit-transition.ts hands it over, `setOrbitTurn`) and splits it in two:
 *
 *  1. The transition starts with an update that changes nothing, so the screen is held only while the browser takes
 *     its two snapshots of the page as it is. The new page's snapshot is live, and hidden for now (`orbit-wait`,
 *     components/shell/orbit-signature.css, which also keeps the transition open).
 *  2. Once the turn's animations are on the compositor (each one's `ready`), the router commits: React renders the next
 *     page and the browser styles and lays it out on the main thread, under the snapshots, while the compositor keeps
 *     carrying the old page away. Then `orbit-wait` comes off and the new page swings in, live.
 *
 * Firefox takes the same turn, drawn in the window's own box (THE WINDOW, below).
 *
 * A page that is another colour (Explore's sky) is not turned to at all: it is swapped under a layer of that colour
 * (lib/orbit-dusk.ts).
 *
 * Where a browser cannot change a running transition's types, `take` answers false and the router runs its own
 * transition exactly as before. Loaded as its own chunk by app/router.tsx, so the entry every page loads carries only
 * the hand-off; a click before it lands turns the old way.
 *
 * Cost: nothing between navigations. Per turn, the two snapshots the router's transition took anyway, and the same
 * compositor animations.
 */

/**
 * Is this Gecko? Asked by engine because neither thing that follows from it can be asked by feature: which boxes its
 * compositor will turn (THE WINDOW, below), and that a type taken off a running transition does not restyle its
 * snapshots (Firefox 162): `orbit-wait` kept holding the new page hidden until something else happened to restyle them.
 */
const isGecko = () => CSS.supports('-moz-appearance', 'none');

/**
 * THE DEPARTURE (owner, 2026-12-14: "animations should play as the page loads; right now the page loads, then the
 * animation plays"). The router starts its view transition only once the next page's data and code are in, so the turn
 * used to begin after the wait. Now the turn begins at the click: the column starts swinging away (a slight turn about
 * its own centre, a few pixels of drift, part of its fade; it never leaves its track) while the next page loads, the
 * transition's snapshot of the old page is taken mid-swing, and the turn finishes from there. The swing comes off at
 * the commit (`onLoad`, after the snapshots, under them), so the new page is drawn unturned at once, never easing back;
 * `onResolved` clears it if the move was cancelled. It moves <main>'s children, not <main>: a
 * named element's own transform goes to the transition's group, which would swing it back.
 *
 * Web Animations on those few elements, not a mark on <html> that a stylesheet answers: an attribute on <html> with a
 * rule ending in `.site-main > *` made the browser restyle the WHOLE page at the click and again at the commit, the
 * second time inside the transition's update, where the screen is held (600 elements, about 35ms on a mid-range phone,
 * each time). An animation touches only the element it runs on.
 *
 * In Firefox the column only fades: it is taller than the window, and Gecko repaints a box that size on the main thread
 * for every frame of a transform (THE WINDOW, below), but not for an opacity.
 *
 * A page that goes under the dusk instead (`dusk`, lib/orbit-dusk.ts) stands still and is covered: fading the column too
 * is a second full-page fade under the first, and Firefox showed five frames of the dusk's rise where it now shows all.
 *
 * Cost: one 220ms transform and opacity animation per child of <main> (usually one), on the compositor.
 */
export function installOrbitDeparture(
  router: {
    subscribe: (event: 'onBeforeNavigate' | 'onLoad' | 'onResolved', fn: (info: MoveInfo) => void) => () => void;
  },
  dusk: (to: MoveInfo['toLocation']) => boolean = () => false,
): () => void {
  const html = document.documentElement;
  let leaving: Animation[] = [];
  const clear = () => {
    for (const a of leaving) a.cancel();
    leaving = [];
  };
  const depart = (type: OrbitType) => {
    const main = document.querySelector('.site-shell .site-main');
    if (!main || typeof Element.prototype.animate !== 'function') return;
    // Between places it turns a little toward where it is going (mirrored in Arabic); within one it sinks or rises.
    const d = (type === 'orbit-next') !== (html.getAttribute('dir') === 'rtl') ? 1 : -1;
    const transform =
      type === 'orbit-in'
        ? 'scale(1.006)'
        : type === 'orbit-out'
          ? 'scale(0.994)'
          : `perspective(2400px) translateX(${-10 * d}px) rotateY(${3 * d}deg) scale(0.99)`;
    const duration = 220 * tempoScale();
    const to: PropertyIndexedKeyframes = isGecko() ? { opacity: 0.7 } : { transform, opacity: 0.7 };
    for (const el of main.children) {
      leaving.push(el.animate(to, { duration, easing: 'cubic-bezier(0.4, 0, 1, 1)', fill: 'forwards' }));
    }
  };
  const offs = [
    router.subscribe('onBeforeNavigate', (info) => {
      clear();
      const type = orbitTransitionsSupported() && !duskIsUp() && !dusk(info.toLocation) ? orbitTypeNow(info) : false;
      if (type) depart(type);
    }),
    router.subscribe('onLoad', clear),
    router.subscribe('onResolved', clear),
  ];
  return () => {
    offs.forEach((off) => off());
    clear();
  };
}

type TurnRouter = Parameters<typeof installOrbitDeparture>[0] & {
  startViewTransition: (fn: () => Promise<void>) => Promise<void>;
};

/** The animations of the running transition's snapshots. */
const turnAnimations = () =>
  document
    .getAnimations()
    .filter((a) => (a.effect as KeyframeEffect | null)?.pseudoElement?.startsWith('::view-transition'));

/**
 * THE WINDOW (Firefox). Gecko hands a transform animation to its compositor only where the moving box is about the size
 * of the window. The column is as tall as its page, so the turn ran on the main thread and repainted the whole page for
 * each frame, and stood still for as long as the router's commit kept that thread busy. So in Firefox the snapshots turn in a
 * box the size of the window (`orbit-window`, orbit-signature.css), each showing the part of its page that is in view,
 * and the compositor carries them as it does everywhere else.
 *
 * This writes where each page sits in the window: the old one as it was left, the new one again whenever the scroll
 * moves (the router's own reset to the top included). The numbers go on `::view-transition`, never <html>, for the
 * reason `--orbit-dir` does. It holds the new page by pausing its animation at the hidden first frame, which also keeps
 * the transition open, and returns what lets it go.
 *
 * When the new page's height differs from the old one's, or it is still filling in, Gecko goes on drawing the live
 * snapshot stretched to the height it had until its box is laid out again (Firefox 162), so a resize of the column moves
 * the box's width by a tenth of a pixel (`--orbit-new-w`).
 *
 * Cost: one layout read at the start, one at the commit, and one per scroll event or resize of the column
 * while the turn runs.
 */
function holdInWindow(vt: ViewTransition): () => void {
  const incoming = turnAnimations().find(
    (a) => (a.effect as KeyframeEffect).pseudoElement === '::view-transition-new(orbit-page)',
  );
  incoming?.pause();
  const column = () => document.querySelector('.site-shell .site-main');
  const old = column()?.getBoundingClientRect();
  let nudged = false;
  const at = (now = column()?.getBoundingClientRect() ?? old): PropertyIndexedKeyframes => ({
    '--orbit-x': `${now?.left ?? 0}px`,
    '--orbit-old-y': `${old?.top ?? 0}px`,
    '--orbit-new-y': `${now?.top ?? 0}px`,
    '--orbit-new-w': nudged ? 'calc(100% + 0.1px)' : '100%',
  });
  const placed = document.documentElement.animate(at(old), {
    pseudoElement: '::view-transition',
    duration: 0,
    fill: 'forwards',
  });
  const place = () => (placed.effect as KeyframeEffect).setKeyframes(at());
  const resized = new ResizeObserver(() => {
    place();
    // The next frame, not this one: Gecko takes the snapshot's new height as it paints, after this frame's layout.
    requestAnimationFrame(() => {
      nudged = !nudged;
      place();
    });
  });
  const main = column();
  if (main) resized.observe(main);
  window.addEventListener('scroll', place, { passive: true });
  const done = () => {
    resized.disconnect();
    window.removeEventListener('scroll', place);
    placed.cancel();
  };
  vt.finished.then(done, done);
  return () => {
    place();
    // Idle when a later navigation has already taken the transition over: playing it then would run it on that one's.
    if (incoming?.playState === 'paused') incoming.play();
  };
}

/** Run `commit` (the router's own update) between the turn's snapshots and the new page's swing in. */
async function turn(types: string[], commit: () => Promise<void>): Promise<void> {
  let letIn: () => void;
  try {
    const gecko = isGecko();
    const vt = document.startViewTransition({
      update: () => {},
      types: [...types, gecko ? 'orbit-window' : 'orbit-wait'],
    });
    await vt.ready;
    letIn = gecko ? holdInWindow(vt) : () => void vt.types.delete('orbit-wait');
    // The animations are on the compositor only once each is ready: commit before that and the main thread holds
    // them back, and the old page stands still for the render after all.
    await Promise.all(turnAnimations().map((a) => a.ready));
  } catch {
    // Skipped (the tab was hidden, another transition began): the page simply changes.
    return commit();
  }
  try {
    await commit();
  } finally {
    letIn();
  }
}

/**
 * Take the turn from the router (lib/orbit-transition.ts) and start the departure at each click. `ownEntrance`: is this
 * the address of a page that plays an entrance of its own (lib/route/arrival.ts)?
 */
export function installOrbitTurn(router: TurnRouter, ownEntrance?: (to: MoveInfo['toLocation']) => boolean): void {
  installOrbitDeparture(router, ownEntrance);
  if (typeof ViewTransitionTypeSet === 'undefined' || !('delete' in ViewTransitionTypeSet.prototype)) return;
  let taken: string[] | null = null;
  // The router asks its `types` callback, which calls `take`, then (told there is no transition) calls its update at
  // once, synchronously: the wrapper below receives that update with this navigation's types still in hand.
  setOrbitTurn((types) => {
    taken = types;
    return true;
  });
  const own = router.startViewTransition;
  router.startViewTransition = (fn) =>
    own(() => {
      const types = taken;
      taken = null;
      // Into Explore's sky, or out of it once its black hole has closed: a change of colour, not a turn.
      if (duskIsUp() || types?.includes('orbit-own')) return throughDusk(fn);
      return types ? turn(types, fn) : fn();
    });
}
