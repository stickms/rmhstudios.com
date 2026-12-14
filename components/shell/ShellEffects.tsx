import { useLayoutEffect, useRef } from 'react';
import { TabBadge } from '@/components/site/TabBadge';
import { useSession } from '@/components/Providers';
import { markRouteArrival } from '@/components/ui/arrive';
import { motionStill } from '@/lib/appearance/prefs';
import { placeOf, placeShown } from '@/lib/route-arrival';
import { useInboxCount } from './use-inbox-count';
import { useRenderedPathname } from './shell-router-state';
import { useSiteSpotlight } from './use-site-spotlight';
import { rushing, useTempo } from './use-tempo';
import { orbitTransitionRecent } from '@/lib/orbit-transition';

/**
 * What the shell does on every page that is not chrome. Renders nothing visible.
 *
 *  - The unread total is mirrored onto the tab title, the favicon and the installed-app badge (TabBadge).
 *  - Moving to another place fades the new page in (M5, the `arrive` fade on `#main-content`'s children,
 *    components-reveal.css) instead of cutting to it in one frame. Opacity only, on the compositor, from the commit that
 *    puts the page on screen (a layout effect, so the page never paints once at full strength first). Not on the first
 *    page, not within a place (a tab or a filter changing the path under one section keeps its own motion), and not
 *    under Still, where the new page is simply there. A place whose held pending view was drawn first (the study
 *    section's) took this fade when that view appeared, and its page replaces the view as `'held'` (lib/route-arrival).
 *  - Posts, cards, list rows and store tiles take Orbit's pointer light (use-site-spotlight.ts).
 *  - TEMPO (lib/tempo.ts): the reader's pace sets `--tempo` and `data-tempo` on <html>, and the shell's motion keeps up.
 *    A page reached while rushing (a second navigation hard on the first) skips its arrival fade, as does one the orbit
 *    transition carried in (lib/orbit-transition.ts).
 */
export function ShellEffects() {
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  useTempo(useRenderedPathname());
  usePageArrival();
  useSiteSpotlight();

  return <TabBadge count={inbox} />;
}

function usePageArrival() {
  const place = placeOf(useRenderedPathname());
  const last = useRef(place);
  useLayoutEffect(() => {
    if (last.current === place) {
      placeShown(place);
      return;
    }
    last.current = place;
    if (placeShown(place)) return;
    // An orbit transition (lib/orbit-transition.ts) already carried the new page in.
    if (!motionStill() && !rushing() && !orbitTransitionRecent()) markRouteArrival('site');
  }, [place]);
}
