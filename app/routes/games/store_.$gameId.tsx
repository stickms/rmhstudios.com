import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { gamePagePending } from '@/components/steam/game-page-pending-route';
import { StoreTitlePage } from '@/components/steam/StoreTitlePage';
import { getStoreTitlePage } from '@/lib/games/store-page.server';
import type { storeTitleHead } from '@/lib/games/store-title-head.server';

const fetchTitle = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    const session = await getRequestSession();
    const found = await getStoreTitlePage(id, session?.user.id ?? null);
    if (!found) throw notFound();
    return found;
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
