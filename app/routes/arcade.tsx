/**
 * /arcade — the Arcade tab of the Steam-style games pages: the Arcade Pass (three daily challenges and a streak), the
 * viewer's party and their ranked standings.
 *
 * It sits beside `/games` rather than under it, so it wraps itself in the same `SteamShell` and links the same
 * stylesheet. Until 2026-12-22 it was a page of the site shell, which made the shell's ARCADE tab the one tab that left
 * the library's frame. The standings in full (ladders, tournaments, speedruns, wagers and the player leaderboard) are
 * `/compete`; the leaderboard was once this page's second sub-tab, so an old `/arcade?sub=leaderboard` link goes there.
 */

import { createFileRoute, lazyRouteComponent, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
// Read by `validateSearch` (in every page's entry), so it comes from a module with no UI in it.
import { ARCADE_SUB_TABS, type ArcadeSubTab } from '@/components/arcade/arcade-tabs';
import { ArcadePage } from '@/components/steam/ArcadePage';
import { SteamShell } from '@/components/steam/SteamShell';
import steamCss from '@/components/steam/steam.css?url';
import { getArcadePage } from '@/lib/arcade/page.server';
import { getRequestSession } from '@/lib/auth-session.server';
import { definePage } from '@/lib/route/define-page';

const fetchArcade = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return getArcadePage(session?.user.id ?? null);
});

const pageHead = definePage({
  path: '/arcade',
  title: 'Arcade | RMH Studios',
  description: 'Daily challenges, your streak and the ranked summary across every RMH Studios game.',
});

export const Route = createFileRoute('/arcade')({
  // `?sub=` was the Arcade block's sub-tab. Old links still carry it: the
  // leaderboard one is sent to its new home, any other value is dropped.
  validateSearch: (search: Record<string, unknown>): { sub?: ArcadeSubTab } =>
    ARCADE_SUB_TABS.includes(search.sub as ArcadeSubTab) ? { sub: search.sub as ArcadeSubTab } : {},
  beforeLoad: ({ search }) => {
    if (search.sub === 'leaderboard') {
      throw redirect({ to: '/compete', search: { tab: 'leaderboard' }, replace: true });
    }
  },
  head: (ctx) => {
    const page = pageHead(ctx);
    return { ...page, links: [...page.links, { rel: 'stylesheet', href: steamCss }] };
  },
  loader: () => fetchArcade(),
  component: ArcadeRoute,
  // The day's challenges are known without the loader, so the page draws them while the member's own numbers load.
  pendingComponent: lazyRouteComponent(() => import('@/components/steam/ArcadePage'), 'ArcadePending'),
});

function ArcadeRoute() {
  const data = Route.useLoaderData();
  return (
    <SteamShell pendingTrades={data.pendingTrades}>
      <ArcadePage data={data} />
    </SteamShell>
  );
}
