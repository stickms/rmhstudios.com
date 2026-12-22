import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { gamePagePending } from '@/components/steam/game-page-pending-route';
import { StoreTitlePage } from '@/components/steam/StoreTitlePage';
import { getStoreTitle } from '@/lib/games/store.server';
import { storeTitleHead } from '@/lib/games/store-title-head.server';
import { getRatingAgg, listReviews } from '@/lib/games/meta.server';
import { getFollowState, latestPatchNotes, updatesGame } from '@/lib/arcade/updates.server';

const fetchTitle = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    const [title, session] = await Promise.all([getStoreTitle(id), getRequestSession()]);
    if (!title) throw notFound();
    const viewerId = session?.user.id ?? null;
    const isGame = title.card.kind === 'game';
    const [reviews, agg, updates] = await Promise.all([
      isGame ? listReviews(id, viewerId) : [],
      isGame ? getRatingAgg(id) : { average: 0, count: 0 },
      isGame && updatesGame(id)
        ? Promise.all([latestPatchNotes(id, 2), getFollowState(viewerId, id)]).then(([notes, follow]) => ({
            notes,
            follow,
          }))
        : null,
    ]);
    return { page: { ...title, signedIn: !!viewerId, reviews, agg, updates }, head: storeTitleHead(title, agg) };
  });

/** One title's page in the Store: screenshots, what the developers say, features and reviews. */
export const Route = createFileRoute('/games/store_/$gameId')({
  // Built on the server (`storeTitleHead`), so its text stays out of the client entry. An unknown title has none.
  head: ({ loaderData }: { loaderData?: { head: ReturnType<typeof storeTitleHead> } }) => loaderData?.head ?? {},
  loader: ({ params }) => fetchTitle({ data: params.gameId }),
  component: StoreTitleRoute,
  pendingComponent: gamePagePending('StoreTitlePending'),
});

function StoreTitleRoute() {
  return <StoreTitlePage data={Route.useLoaderData().page} />;
}
