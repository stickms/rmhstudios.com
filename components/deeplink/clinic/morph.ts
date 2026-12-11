/**
 * The morph between the walk and its subpages. A room's words panel and the page's header block share
 * `view-transition-name`s (`styles/deeplink.css`, "the morph"), so the browser grows the panel into the header when a
 * room link is followed and shrinks it back on the way out. Only one element holds each name: on the walk it is the panel of
 * the room the camera is in (`html[data-dl-room]`, written by the walk as it moves and by the layout on a subpage), on a
 * subpage it is the page header.
 *
 * The router runs the transition (`defaultViewTransition`), so the browser's Back and Forward buttons morph too. Types
 * `dl-open` (into a subpage) and `dl-back` (onto the walk) pick the direction in CSS. Where the browser has no View
 * Transitions with types, under the Still motion setting, and between two subpages, a navigation is a plain cut.
 */
import { useEffect } from 'react';
import { useRouter } from '@tanstack/react-router';
import { motionStill } from '@/lib/appearance/prefs';
import { nativeViewTransitionsAllowed } from '@/lib/view-transition';

interface Change {
  fromLocation?: { pathname: string };
  toLocation: { pathname: string };
  pathChanged: boolean;
}

const norm = (p: string) => p.replace(/\/+$/, '') || '/';
const inDeeplink = (p: string) => p === '/deeplink' || p.startsWith('/deeplink/');

/** The transition types for a navigation, or false for a plain one. Read when the navigation starts. */
export function morphTypes({ fromLocation, toLocation, pathChanged }: Change): string[] | false {
  if (!pathChanged || !fromLocation || motionStill()) return false;
  if (!nativeViewTransitionsAllowed(navigator.userAgent)) return false;
  const from = norm(fromLocation.pathname);
  const to = norm(toLocation.pathname);
  if (!inDeeplink(from) || !inDeeplink(to)) return false;
  // Between two subpages there is nothing to grow from: a plain, quick transition.
  if (from !== '/deeplink' && to !== '/deeplink') return false;
  return [to === '/deeplink' ? 'dl-back' : 'dl-open'];
}

/** Whether the browser can run a transition with types (Chromium 125, Safari 18.2). */
export const supportsMorph = () =>
  typeof document !== 'undefined' &&
  typeof document.startViewTransition === 'function' &&
  typeof CSS !== 'undefined' &&
  CSS.supports('selector(:active-view-transition-type(a))');

/** While a Deeplink page is mounted, every navigation in and out of the microsite asks for the morph. */
export function useDeeplinkMorph() {
  const router = useRouter();
  useEffect(() => {
    if (!supportsMorph()) return;
    const before = router.options.defaultViewTransition;
    router.options.defaultViewTransition = { types: morphTypes };
    return () => {
      router.options.defaultViewTransition = before;
    };
  }, [router]);
}
