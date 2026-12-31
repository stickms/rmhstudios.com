import { createFileRoute, lazyRouteComponent, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { objectInput, ServerFnInputError, stringParam } from '@/lib/route/server-fn-input';
import { getRequestSession } from '@/lib/auth-session.server';
import { getCardMarket } from '@/lib/listings/card.server';
import { CardMarketPage } from '@/components/steam/CardMarketPage';
import { cardName } from '@/lib/cards/cards';
import { noindexHead } from '@/lib/seo';

const fetchCard = createServerFn({ method: 'GET' })
  .validator((i: { gameId: string; cardIndex: number; foil: boolean }) => {
    const fields = objectInput(i);
    if (typeof fields.cardIndex !== 'number') throw new ServerFnInputError();
    return { gameId: stringParam(fields.gameId as string), cardIndex: fields.cardIndex, foil: fields.foil === true };
  })
  .handler(async ({ data }) => {
    const session = await getRequestSession();
    const page = await getCardMarket(session?.user.id ?? null, data);
    if (!page) throw notFound();
    return page;
  });

export const Route = createFileRoute('/games/market/$gameId/$cardIndex')({
  validateSearch: (s: Record<string, unknown>): { foil?: boolean } =>
    s.foil === true || s.foil === 'true' || s.foil === '1' ? { foil: true } : {},
  loaderDeps: ({ search }) => ({ foil: !!search.foil }),
  head: ({ loaderData }: { loaderData?: { gameId: string; cardIndex: number; title: string } }) => {
    const name = loaderData ? `${cardName(loaderData.gameId, loaderData.cardIndex)} · ${loaderData.title}` : 'Card';
    return noindexHead(name, `The Community Market for ${name}: price history, listings and buy orders.`);
  },
  loader: ({ params, deps }) =>
    fetchCard({ data: { gameId: params.gameId, cardIndex: Number(params.cardIndex), foil: deps.foil } }),
  component: CardRoute,
  pendingComponent: lazyRouteComponent(() => import('@/components/steam/CardMarketPage'), 'CardMarketPending'),
});

function CardRoute() {
  return <CardMarketPage data={Route.useLoaderData()} />;
}
