import { createFileRoute, lazyRouteComponent, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { StoreTitlePage, type StoreTitleData } from '@/components/steam/StoreTitlePage';
import { getStoreTitle } from '@/lib/games/store.server';
import { getRatingAgg, listReviews } from '@/lib/games/meta.server';
import { getFollowState, latestPatchNotes, updatesGame } from '@/lib/arcade/updates.server';
import { buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';
import { breadcrumbSchema, jsonLdScript, videoGameSchema } from '@/lib/schema';

const fetchTitle = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }): Promise<StoreTitleData> => {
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
    return { ...title, signedIn: !!viewerId, reviews, agg, updates };
  });

/** One title's page in the Store: screenshots, what the developers say, features and reviews. */
export const Route = createFileRoute('/games/store_/$gameId')({
  // Annotated because the head option is read while the route's own type is still being inferred.
  head: ({ loaderData, params }: { loaderData?: StoreTitleData; params: { gameId: string } }) => {
    const path = `/games/store/${params.gameId}`;
    const card = loaderData?.card;
    const meta = buildMeta({
      title: card ? `${card.title}: screenshots, features and reviews | RMH Studios` : 'Store | RMH Studios',
      description: card?.description ?? '',
      path,
      image: card ? ogCardPath(card.kind, card.id) : undefined,
      imageAlt: card ? `${card.title} in the RMH Studios Store.` : undefined,
    });
    if (!loaderData || !card) return { meta, links: [buildCanonical(path)] };
    const trail = breadcrumbSchema([
      { name: 'Store', path: '/games/store' },
      { name: card.title, path },
    ]);
    return {
      meta,
      links: [buildCanonical(path)],
      scripts: [
        jsonLdScript(
          card.kind === 'game'
            ? [
                videoGameSchema({
                  name: card.title,
                  description: loaderData.longDescription,
                  path,
                  image: loaderData.shots[0]?.src ?? card.thumbnailUrl ?? undefined,
                  genres: card.tags,
                  // Left out with no reviews: a zero-count rating makes the whole block invalid.
                  rating: loaderData.agg.count > 0 ? { value: loaderData.agg.average, count: loaderData.agg.count } : undefined,
                }),
                trail,
              ]
            : trail,
        ),
      ],
    };
  },
  loader: ({ params }) => fetchTitle({ data: params.gameId }),
  component: StoreTitleRoute,
  pendingComponent: lazyRouteComponent(() => import('@/components/steam/StoreTitlePage'), 'StoreTitlePending'),
});

function StoreTitleRoute() {
  return <StoreTitlePage data={Route.useLoaderData()} />;
}
