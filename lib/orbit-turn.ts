import { orbitTransitionsSupported, orbitTypeNow, setOrbitTurn, type MoveInfo, type OrbitType } from '@/lib/orbit-transition';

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
 * Where a browser cannot change a running transition's types, `take` answers false and the router runs its own
 * transition exactly as before. Loaded as its own chunk by app/router.tsx, so the entry every page loads carries only
 * the hand-off; a click before it lands turns the old way.
 *
 * Cost: nothing between navigations. Per turn, the two snapshots the router's transition took anyway, and the same
 * compositor animations.
 */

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
 * Cost: one 220ms transform and opacity animation per child of <main> (usually one), on the compositor.
 */
export function installOrbitDeparture(router: {
  subscribe: (event: 'onBeforeNavigate' | 'onLoad' | 'onResolved', fn: (info: MoveInfo) => void) => () => void;
}): () => void {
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
    // lib/tempo.ts writes `--tempo` on <html> while the reader hurries (absent when calm).
    const duration = 220 * (Number(html.style.getPropertyValue('--tempo')) || 1);
    for (const el of main.children) {
      leaving.push(el.animate({ transform, opacity: 0.7 }, { duration, easing: 'cubic-bezier(0.4, 0, 1, 1)', fill: 'forwards' }));
    }
  };
  const offs = [
    router.subscribe('onBeforeNavigate', (info) => {
      clear();
      const type = orbitTransitionsSupported() ? orbitTypeNow(info) : false;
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

/** Run `commit` (the router's own update) between the turn's snapshots and the new page's swing in. */
async function turn(types: string[], commit: () => Promise<void>): Promise<void> {
  let vt: ViewTransition;
  try {
    vt = document.startViewTransition({ update: () => {}, types: [...types, 'orbit-wait'] });
    await vt.ready;
    // The animations are on the compositor only once each is ready: commit before that and the main thread holds
    // them back, and the old page stands still for the render after all.
    await Promise.all(
      document
        .getAnimations()
        .filter((a) => (a.effect as KeyframeEffect | null)?.pseudoElement?.startsWith('::view-transition'))
        .map((a) => a.ready),
    );
  } catch {
    // Skipped (the tab was hidden, another transition began): the page simply changes.
    return commit();
  }
  try {
    await commit();
  } finally {
    vt.types.delete('orbit-wait');
  }
}

/** Take the turn from the router (lib/orbit-transition.ts) and start the departure at each click. */
export function installOrbitTurn(router: TurnRouter): void {
  installOrbitDeparture(router);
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
      return types ? turn(types, fn) : fn();
    });
}
