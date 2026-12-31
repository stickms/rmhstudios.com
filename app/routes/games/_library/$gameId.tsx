import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { titlePageHead } from '@/lib/games/title-head';
import { loadTitlePage, type HubPayload } from '@/lib/games/title-page.server';
import { GamePage } from '@/components/steam/GamePage';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

export type { HubPayload };

const fetchHub = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: gameId }): Promise<HubPayload> => {
    const session = await getRequestSession();
    return loadTitlePage(gameId, session?.user.id ?? null);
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
    titlePageHead(params.gameId, loaderData),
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
