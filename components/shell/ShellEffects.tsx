import { useLayoutEffect, useRef } from 'react';
import { TabBadge } from '@/components/site/TabBadge';
import { useSession } from '@/components/Providers';
import { markRouteArrival } from '@/components/ui/arrive';
import { motionStill } from '@/lib/appearance/prefs';
import { useInboxCount } from './use-inbox-count';
import { useRenderedPathname } from './shell-router-state';

/** The top-level place a path is in (`/explore/games` and `/explore` are one place, `/u/marta` another). */
export function placeOf(pathname: string): string {
  return pathname.split('/')[1] ?? '';
}

/**
 * What the shell does on every page that is not chrome. Renders nothing visible.
 *
 *  - The unread total is mirrored onto the tab title, the favicon and the installed-app badge (TabBadge).
 *  - Moving to another place fades the new page in (M5, the `arrive` fade on `#main-content`'s children,
 *    components-reveal.css) instead of cutting to it in one frame. Opacity only, on the compositor, from the commit that
 *    puts the page on screen (a layout effect, so the page never paints once at full strength first). Not on the first
 *    page, not within a place (a tab or a filter changing the path under one section keeps its own motion), and not
 *    under Still, where the new page is simply there.
 */
export function ShellEffects() {
  const { data: session } = useSession();
  const inbox = useInboxCount(Boolean(session));
  usePageArrival();

  return <TabBadge count={inbox} />;
}

function usePageArrival() {
  const place = placeOf(useRenderedPathname());
  const last = useRef(place);
  useLayoutEffect(() => {
    if (last.current === place) return;
    last.current = place;
    if (!motionStill()) markRouteArrival('site');
  }, [place]);
}
