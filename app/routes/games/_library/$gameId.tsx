import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { getCuratedBuild } from '@/lib/builds/curated';
import { SYSTEM_NAMES } from '@/lib/games/downloads';
import { GamePage } from '@/components/steam/GamePage';
import { buildMeta, buildCanonical, ogCardPath } from '@/lib/seo';
import { jsonLdScript, videoGameSchema, breadcrumbSchema } from '@/lib/schema';
import { GAMES_INDEX_PATH, appHubHead } from '@/lib/seo-catalog';
import { gamePagePending } from '@/components/steam/game-page-pending-route';
import { getGamePage } from '@/lib/games/game-page.server';
import type { HubPayload } from '@/lib/games/game-page.contract';

export type { HubPayload };

const fetchHub = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: gameId }): Promise<HubPayload> => {
    const session = await getRequestSession();
    const page = await getGamePage(gameId, session?.user.id ?? null);
    if (!page) throw notFound();
    return page;
  });

export const Route = createFileRoute('/games/_library/$gameId')({
  // Every hub used to emit the same static title with no description, canonical
  // or structured data, so eighteen distinct games were indistinguishable to a
  // crawler — and to anyone sharing a link. Meta is built per game from the
  // catalog, and VideoGame + BreadcrumbList JSON-LD makes the page eligible for
  // rich results (including the star rating, when the game has one).
  // `loaderData` is annotated explicitly: the head option is evaluated while the
  // route's own type is still being inferred, so without this it resolves to
  // `never` and every field access errors.
  head: ({ loaderData, params }: { loaderData?: HubPayload; params: { gameId: string } }) =>
    // An app's page is not indexed, but it is the public page a link to the app resolves to for a
    // bot (the app's own route is behind the sign-in gate), so it carries the app's embed.
    loaderData?.kind === 'app'
      ? appHubHead(params.gameId)
      : {
          meta: buildMeta({
            title: loaderData
              ? `${loaderData.title}: reviews, guides & leaderboard | RMH Studios`
              : 'Game hub | RMH Studios',
            description: loaderData?.description ?? 'Player reviews, guides and records for a game on RMH Studios.',
            path: `/games/${params.gameId}`,
            // The hub's own card — title, tagline, rating, review and guide counts —
            // rather than the game's key art, which told a recipient nothing about
            // the page they were being sent to. The art is still what the JSON-LD
            // below advertises, because that IS a picture of the game.
            image: ogCardPath('game', params.gameId),
            imageAlt: loaderData
              ? `${loaderData.title} on RMH Studios — rating, reviews and guides.`
              : undefined,
            type: 'article',
          }),
          links: [buildCanonical(`/games/${params.gameId}`)],
          scripts: loaderData
            ? [
                jsonLdScript([
                  videoGameSchema({
                    name: loaderData.title,
                    description: loaderData.description,
                    path: `/games/${params.gameId}`,
                    image: loaderData.image ?? undefined,
                    genres: loaderData.tags,
                    systems: getCuratedBuild(params.gameId)?.downloads?.map((system) => SYSTEM_NAMES[system]),
                    // Omitted below the threshold: a zero-count aggregateRating is
                    // invalid structured data and invalidates the whole block.
                    rating:
                      loaderData.agg.count > 0
                        ? { value: loaderData.agg.average, count: loaderData.agg.count }
                        : undefined,
                  }),
                  breadcrumbSchema([
                    // The library index. A breadcrumb that points at a URL that does
                    // not resolve is dropped from the rich result along with
                    // everything after it.
                    { name: 'Games', path: GAMES_INDEX_PATH },
                    { name: loaderData.title, path: `/games/${params.gameId}` },
                  ]),
                ]),
              ]
            : [],
        },
  loader: ({ params }) => fetchHub({ data: params.gameId }),
  component: GameHubPage,
  // The hero, Play button, hub links and About card are catalog data: they draw while the hub's data loads.
  pendingComponent: gamePagePending('GamePagePending'),
});

function GameHubPage() {
  const data = Route.useLoaderData();
  return (
    <GamePage data={data} />
  );
}
