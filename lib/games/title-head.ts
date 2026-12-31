import { getCuratedBuild } from '@/lib/builds/curated';
import type { HubPayload } from '@/lib/games/title-page.server';
import { SYSTEM_NAMES } from '@/lib/games/downloads';
import { buildMeta, buildCanonical, ogCardPath } from '@/lib/seo';
import { jsonLdScript, videoGameSchema, breadcrumbSchema } from '@/lib/schema';
import { GAMES_INDEX_PATH, appHubHead } from '@/lib/seo-catalog';

export function titlePageHead(gameId: string, loaderData: HubPayload | undefined) {
  const params = { gameId };
  // An app's page is not indexed, but it is the public page a link to the app resolves to for a bot (the app's own
  // route is behind the sign-in gate), so it carries the app's embed.
  return loaderData?.kind === 'app'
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
          imageAlt: loaderData ? `${loaderData.title} on RMH Studios — rating, reviews and guides.` : undefined,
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
                      ? {
                          value: loaderData.agg.average,
                          count: loaderData.agg.count,
                        }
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
      };
}
