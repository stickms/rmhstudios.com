import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequestSession } from '@/lib/auth-session.server';
import { getMarket } from '@/lib/listings/card.server';
import { MarketPage } from '@/components/steam/MarketPage';
import { noindexHead } from '@/lib/seo';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

const fetchMarket = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return getMarket(session?.user.id ?? null);
});

export const Route = createFileRoute('/games/market/')({
  head: () => noindexHead('Community Market', 'Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.'),
  loader: () => fetchMarket(),
  component: MarketRoute,
  pendingComponent: gamePagePending('MarketPending'),
});

function MarketRoute() {
  return <MarketPage data={Route.useLoaderData()} />;
}
