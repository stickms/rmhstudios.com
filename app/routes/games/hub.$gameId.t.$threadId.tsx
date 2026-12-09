import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParams } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { getThreadPage } from '@/lib/games/hub.server';
import { ThreadPage } from '@/components/steam/ThreadPage';
import { noindexHead } from '@/lib/seo';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

const fetchThread = createServerFn({ method: 'GET' })
  .validator(stringParams('gameId', 'threadId'))
  .handler(async ({ data }) => {
    const session = await getRequestSession();
    const user = session?.user as { id: string; isAdmin?: boolean } | undefined;
    const page = await getThreadPage({ id: user?.id ?? null, isAdmin: !!user?.isAdmin }, data.gameId, data.threadId);
    if (!page) throw notFound();
    return page;
  });

export const Route = createFileRoute('/games/hub/$gameId/t/$threadId')({
  head: ({ loaderData }: { loaderData?: { thread: { title: string } } }) =>
    noindexHead(loaderData ? loaderData.thread.title : 'Discussion'),
  loader: ({ params }) => fetchThread({ data: params }),
  component: ThreadRoute,
  pendingComponent: gamePagePending('CommunityPending'),
});

function ThreadRoute() {
  return <ThreadPage data={Route.useLoaderData()} />;
}
