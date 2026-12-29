import { isAppThemeRoute } from '@/lib/prepaint/theme-routes';
import { NATIVE_MATERIAL_BASES } from '@/lib/native-material-routes';
import { styleTierFor } from '@/lib/style-tier';
import { stripUrlLocale } from '@/lib/i18n/url-locale';

/**
 * The site and each game or app are worlds of their own: their own ground, stylesheets and frame. A move from one into
 * another is a page load, not a client navigation (owner, 2026-12-29: "remove all FOUCs especially on page navigations
 * between different 'main' stylesheets").
 *
 * On a client navigation the next world's ground went on the document while the last page was still in it: `/news` to
 * Hearthworks showed the news on black, then nothing, then a spinner. A browser keeps the old page on screen until the
 * new document's first styled paint, so a page load shows neither, and measured faster too: Services to RMH Fashion was
 * complete at 516 ms instead of 757 (80 ms round trips, 8 Mbit/s; `testing/e2e/fouc-moves.mjs`).
 *
 * A call lives in the document, so while one is on (`data-on-call`, `data-on-group-call`) moves stay in it.
 */

interface WorldRouter {
  navigate: (options: never) => Promise<void>;
  buildLocation: (options: never) => { pathname: string };
  getMatchedRoutes: (pathname: string) => readonly [ReadonlyArray<{ id: string }>, ...unknown[]];
  state: { location: { pathname: string } };
}

type Move = { to?: unknown; href?: string; reloadDocument?: boolean };

/** Fired as a move into another world starts; the progress bar shows on it. */
export const LEAVE_EVENT = 'rmh:leave';

/** `site`, or the first part of a game's or app's address. The Steam pages are one world. */
export function worldOf(pathname: string, routeIds: readonly string[]): string {
  const first = `/${pathname.split('/')[1]}`;
  const own = isAppThemeRoute(pathname) || styleTierFor(routeIds, false) === 'app';
  if (!own) return 'site';
  return first === '/arcade' ? NATIVE_MATERIAL_BASES[1] : first;
}

function staysInDocument(): boolean {
  return window.parent !== window || document.documentElement.matches('[data-on-call], [data-on-group-call]');
}

/** Wraps `router.navigate`, which every link, redirect and `useNavigate` goes through. Browser only. */
export function installWorlds(router: WorldRouter): void {
  const navigate = router.navigate;
  const world = (pathname: string) =>
    worldOf(
      pathname,
      router.getMatchedRoutes(pathname)[0].map((route) => route.id),
    );
  router.navigate = ((options: Move & never) => {
    const { to, href, reloadDocument } = options as Move;
    // An address with a scheme is the router's to open.
    if (reloadDocument !== undefined || (href && !href.startsWith('/')) || staysInDocument()) return navigate(options);
    const next =
      href && to === undefined ? stripUrlLocale(href.split(/[?#]/)[0]) : router.buildLocation(options).pathname;
    if (world(router.state.location.pathname) === world(next)) return navigate(options);
    window.dispatchEvent(new Event(LEAVE_EVENT));
    return navigate({ ...(options as Move), reloadDocument: true } as never);
  }) as WorldRouter['navigate'];
}
