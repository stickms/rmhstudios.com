import { createFileRoute, notFound } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { createServerFn } from '@tanstack/react-start';
import { stringParams } from '@/lib/route/server-fn-input';
import { SteamPane } from '@/components/steam/SteamPane';
import { GuideView, type GuideData } from '@/components/games/GuideView';
import { getRequestSession } from '@/lib/auth-session.server';
import { games } from '@/lib/catalog';
import { getGuide } from '@/lib/games/meta.server';
import { guidePageHead } from '@/lib/games/guide-head';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

export interface GuidePayload {
  gameId: string;
  guide: GuideData | null; // null = "new" draft editor
}

const fetchGuide = createServerFn({ method: 'GET' })
  .validator(stringParams('gameId', 'guideId'))
  .handler(async ({ data }): Promise<GuidePayload> => {
    const game = games.find((g) => g.id === data.gameId);
    if (!game) throw notFound();
    const session = await getRequestSession();
    if (data.guideId === 'new') {
      if (!session) throw notFound();
      return { gameId: data.gameId, guide: null };
    }
    const guide = await getGuide(data.guideId, session?.user.id ?? null);
    if (!guide || guide.gameId !== data.gameId) throw notFound();
    return { gameId: data.gameId, guide };
  });

export const Route = createFileRoute('/games/_library/$gameId_/guides/$guideId')({
  /**
   * Player guides are the highest-intent pages on the site — someone searching
   * "how do I beat X" is looking for exactly this — and every one of them was
   * titled "Guide | RMH Studios" with no description. The guide's own title,
   * the game it belongs to, and an opening excerpt make it findable.
   *
   * Unpublished drafts and the `new` editor are `noindex`: they're reachable
   * only by their author, and the sitemap lists published guides only.
   */
  // Annotated for the inference quirk documented on `/games/$gameId`.
  head: ({
    loaderData,
    params,
  }: {
    loaderData?: GuidePayload;
    params: { gameId: string; guideId: string };
  }) => guidePageHead(params.gameId, params.guideId, loaderData?.guide),
  loader: ({ params }) => fetchGuide({ data: { gameId: params.gameId, guideId: params.guideId } }),
  component: GuidePage,
  pendingComponent: gamePagePending('GuidePending'),
});

function GuidePage() {
  const { t } = useTranslation('games-hub');
  const { gameId, guide } = Route.useLoaderData();
  return (
    <SteamPane
      title={guide?.title ?? t('guide-new-title', { defaultValue: 'New guide' })}
      backTo={`/games/${gameId}`}
    >
      <GuideView gameId={gameId} guide={guide} />
    </SteamPane>
  );
}
