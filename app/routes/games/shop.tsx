import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { getRequestSession } from '@/lib/auth-session.server';
import { getShopData } from '@/lib/shop/list.server';
import { ShopPage } from '@/components/steam/ShopPage';
import { noindexHead } from '@/lib/seo';
import { gamePagePending } from '@/components/steam/game-page-pending-route';

const fetchShop = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return getShopData(session?.user.id ?? null);
});

export const Route = createFileRoute('/games/shop')({
  // /store?tab=shop is the indexed page for the same catalog.
  head: () => noindexHead('Points shop', 'Spend points on cosmetics for your profile and games, then choose which to wear.'),
  loader: () => fetchShop(),
  component: ShopRoute,
  pendingComponent: gamePagePending('ShopPending'),
});

function ShopRoute() {
  return <ShopPage data={Route.useLoaderData()} />;
}
