import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParams } from '@/lib/route/server-fn-input';
import { useTranslation } from 'react-i18next';
import { SteamPane } from '@/components/steam/SteamPane';
import { GuideHistory } from '@/components/games/GuideHistory';
import { requireSessionServerFn } from '@/lib/auth/server-fn-guards.server';
import { getGuideHistoryPage } from '@/lib/games/guide-history.server';
import { gamePagePending } from '@/components/steam/game-page-pending-route';
import type { GuideHistoryPayload } from '@/lib/games/game-page.contract';

export type { GuideHistoryPayload };

// The `_` after `$guideId` keeps this page out from under the guide route, whose loader is the public reader's.
// A guide's earlier text is for its author (and admins): everyone else, signed out included, gets the 404 a missing
// guide gets. The guard is inside the handler because a server function is its own HTTP endpoint.
const fetchGuideHistory = createServerFn({ method: 'GET' })
  .validator(stringParams('gameId', 'guideId'))
  .handler(async ({ data }): Promise<GuideHistoryPayload> => {
    const session = await requireSessionServerFn();
    const isAdmin = Boolean((session.user as { isAdmin?: boolean }).isAdmin);
    const page = await getGuideHistoryPage({ userId: session.user.id, isAdmin }, data.gameId, data.guideId);
    if (!page) throw notFound();
    return page;
  });

export const Route = createFileRoute('/games/_library/$gameId_/guides/$guideId_/history')({
  // A private page: never indexed, and no text from the guide in the head.
  head: () => ({
    meta: [{ title: 'Guide history | RMH Studios' }, { name: 'robots', content: 'noindex, nofollow' }],
  }),
  loader: ({ params }) => fetchGuideHistory({ data: { gameId: params.gameId, guideId: params.guideId } }),
  component: GuideHistoryPage,
  pendingComponent: gamePagePending('GuideHistoryPending'),
});

function GuideHistoryPage() {
  const { t } = useTranslation('guide-history');
  const { gameId, guide } = Route.useLoaderData();
  return (
    <SteamPane
      title={t('page-title', {
        defaultValue: 'History of {{title}}',
        title: guide.title,
      })}
      backTo={`/games/${gameId}/guides/${guide.id}`}
    >
      <div className="px-4 pb-12">
        <GuideHistory guideId={guide.id} currentBody={guide.body} canRestore={guide.canRestore} />
      </div>
    </SteamPane>
  );
}
