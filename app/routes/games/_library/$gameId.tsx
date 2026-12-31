import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { games, apps } from '@/lib/catalog';
import { getCuratedBuild, hueFromString } from '@/lib/builds/curated';
import { SYSTEM_NAMES } from '@/lib/games/downloads';
import { getLibraryExtras } from '@/lib/games/detail.server';
import { getAlsoPlayed } from '@/lib/games/store.server';
import type { AlsoPlayed } from '@/lib/games/store-types';
import type { LibraryExtras } from '@/lib/games/detail-types';
import { GamePage } from '@/components/steam/GamePage';
import { buildMeta, buildCanonical, ogCardPath } from '@/lib/seo';
import { jsonLdScript, videoGameSchema, breadcrumbSchema } from '@/lib/schema';
import { GAMES_INDEX_PATH, appHubHead } from '@/lib/seo-catalog';
import { aiAvailable } from '@/lib/developer/ai.server';
import { listReviews, getRatingAgg, listGuides } from '@/lib/games/meta.server';
import type { ReviewView, RatingAgg, GuideSummary } from '@/lib/games/reviews';
import { getFollowState, latestPatchNotes, updatesGame } from '@/lib/arcade/updates.server';
import type { PatchNoteItem } from '@/lib/arcade/updates';
import type { FollowState } from '@/lib/arcade/updates.contract';
import { getTrickOfTheWeek } from '@/lib/trick-week/trick-week.server';
import type { TrickView } from '@/lib/trick-week/trick-week';
import { boardForGame } from '@/lib/replays.server';
import type { BoardReplay } from '@/lib/game/replay-library';
import { orFallback } from '@/lib/errors/settle';
import { listPersonalBests } from '@/lib/game/personal-bests.server';
import { getGameScoreRules, scoredGameIds } from '@/lib/game/registry';
import type { PersonalBestsData } from '@/components/steam/GamePage';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

export interface HubPayload {
  gameId: string;
  /** Apps share the namespace (`/games/$gameId`) but have no reviews or guides. */
  kind: 'game' | 'app';
  title: string;
  description: string;
  tags: string[];
  playHref: string;
  image: string | null;
  bannerUrl: string | null;
  /** The title as a wordmark image, or null (the hero then shows the title as text). */
  logoUrl: string | null;
  hue: number;
  agg: RatingAgg;
  reviews: ReviewView[];
  guides: GuideSummary[];
  signedIn: boolean;
  /** I1: show the AI "How do I play?" panel. */
  aiEnabled: boolean;
  /** R21: last week's winning Nightrail trick (Nightrail hub only). */
  trickOfTheWeek: TrickView | null;
  /** The viewer's activity, the title's achievements, friends and community. */
  extras: LibraryExtras;
  /** Titles people who play this also play (public players, totals only). */
  alsoPlayed: AlsoPlayed[];
  /** The latest three patch notes and the viewer's follow state; null for an app or an off-site title. */
  updates: { notes: PatchNoteItem[]; follow: FollowState } | null;
  /** The game's top public replays; null when the title records no replays (no Replays section). */
  replays: BoardReplay[] | null;
  /**
   * The signed-in player's record history in a scored game, so "Your bests" is decided on the server (drawn with its
   * rows, or not at all) instead of a client skeleton that then vanished for a player with no records. Null when it
   * does not apply or the read failed; the card then asks for itself.
   */
  personalBests: PersonalBestsData | null;
}

const NO_RATINGS: RatingAgg = { average: 0, count: 0 };

const fetchHub = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: gameId }): Promise<HubPayload> => {
    // Games first (an unlisted one is still reachable by direct link), then
    // apps; a hidden app is not a page.
    const game = games.find((g) => g.id === gameId);
    const app = game ? undefined : apps.find((a) => a.id === gameId && !a.hidden);
    const entry = game ?? app;
    if (!entry) throw notFound();
    const kind = game ? 'game' : 'app';
    const session = await getRequestSession();
    const viewerId = session?.user.id ?? null;
    const hasUpdates = kind === 'game' && !!updatesGame(gameId);
    const scoreRules =
      viewerId && kind === 'game' && scoredGameIds().includes(gameId) ? getGameScoreRules(gameId) : undefined;
    const [reviews, agg, guides, trickOfTheWeek, extras, alsoPlayed, updates, replays, personalBests] = await Promise.all([
      kind === 'game' ? listReviews(gameId, viewerId) : [],
      kind === 'game' ? getRatingAgg(gameId) : NO_RATINGS,
      kind === 'game' ? listGuides(gameId, viewerId) : [],
      gameId === 'nightrail' ? orFallback(getTrickOfTheWeek(), null, { source: 'route:game-trick' }) : null,
      getLibraryExtras(viewerId, gameId),
      getAlsoPlayed(gameId),
      hasUpdates
        ? Promise.all([latestPatchNotes(gameId, 3), getFollowState(viewerId, gameId)]).then(([notes, follow]) => ({
            notes,
            follow,
          }))
        : null,
      kind === 'game' ? boardForGame(gameId, viewerId) : null,
      viewerId && scoreRules
        ? orFallback(
            listPersonalBests(viewerId, scoreRules.id).then((rows) => ({
              lowerIsBetter: scoreRules.direction === 'lower-is-better',
              rows,
            })),
            null,
            { source: 'route:game-personal-bests' },
          )
        : null,
    ]);
    return {
      gameId,
      kind,
      title: entry.title,
      description: entry.description,
      tags: entry.tags,
      playHref: entry.href,
      image: entry.imagePath ?? null,
      bannerUrl: entry.bannerPath ?? null,
      logoUrl: entry.logoPath ?? null,
      hue: hueFromString(entry.id),
      agg,
      reviews,
      guides,
      signedIn: !!viewerId,
      aiEnabled: !!viewerId && aiAvailable(),
      trickOfTheWeek,
      extras,
      alsoPlayed,
      updates,
      replays,
      personalBests,
    };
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
