import { createFileRoute, notFound, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { tradeComposer } from '@/lib/cards/trade-composer.server';
import { TradeComposer } from '@/components/steam/TradeComposer';
import { noindexHead } from '@/lib/seo';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

const fetchComposer = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    const session = await getRequestSession();
    if (!session) return { signedOut: true as const };
    // Strangers (and yourself) have no composer; there is nothing to show.
    const composer = await tradeComposer(session.user.id, id);
    if (!composer) throw notFound();
    return { signedOut: false as const, ...composer };
  });

export const Route = createFileRoute('/games/trades/new/$id')({
  head: () => noindexHead('New trade offer', 'Choose cards to trade with another member.'),
  loader: async ({ params }) => {
    const data = await fetchComposer({ data: params.id });
    if (data.signedOut) {
      throw redirect({ href: `/login?callbackURL=${encodeURIComponent(`/games/trades/new/${params.id}`)}` });
    }
    return data;
  },
  component: ComposerRoute,
  pendingComponent: gamePagePending('CommunityPending'),
});

function ComposerRoute() {
  const { partner, inventories } = Route.useLoaderData();
  return <TradeComposer partner={partner} inventories={inventories} />;
}
