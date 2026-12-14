/**
 * /store — the combined Store.
 *
 * Merges what used to be three separate destinations — Membership (/pricing),
 * the cosmetics Shop (/shop), and the player-to-player Marketplace (/market) —
 * into a single tabbed page. One destination per tab: "Membership" is the
 * reusable `MembershipPanel`, "Shop" is the coin-purchasable cosmetics catalog,
 * "Market" is the player marketplace. (Membership and the coin shop used to
 * share the "Shop" tab stacked vertically, which buried the catalog under a
 * full pinned hero and four pricing cards — the coin shop is its own tab now.)
 * The active tab is mirrored into the `?tab=` search param so deep links
 * (e.g. /store?tab=market) and back-navigation land on the right surface.
 *
 * Anatomy (the same on every tab): the page title with the viewer's coin
 * balance beside it as a quiet fact and a link to the wallet, the four sections
 * as `PageTabs`, then the section. It sits in the shell's one reading column with
 * the margin beside it, like the feed (owner, 2026-12-08: no catalogue page "wider
 * than normal"); the product grid auto-fills, so it re-flows to the column.
 * The balance is the loader's: every purchase invalidates the route, so the
 * header, the grid and the dialogs read one number.
 *
 * "Cards" and "Products" are the other two player markets, read through the one
 * Listing model (`lib/listings/`): the cheapest offer per trading card, and the
 * newest storefront products, as rows that open the thing's own page (the card's
 * market page, the creator's storefront), where it is bought. They load only
 * when their tab is open.
 *
 * (`/store/$userid` is a separate per-creator storefront route.)
 */
import type { ShopItemKind } from '@/lib/shop/kinds';
import { useCallback } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Link, createFileRoute, useNavigate } from '@tanstack/react-router';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { createServerFn } from '@tanstack/react-start';
import { Wallet } from 'lucide-react';
import { getRequestSession } from '@/lib/auth-session.server';
import { getUserTier, type Tier } from '@/lib/entitlements';
import { PageLayout } from '@/components/feed/PageLayout';
import { MembershipPanel } from '@/components/membership/MembershipPanel';
import { MEMBER_FEATURES, type MemberFeature } from '@/lib/entitlements/features';
import { ShopPanel } from '@/components/shop/ShopPanel';
import { CoinAmount } from '@/components/shop/CoinAmount';
import { Button } from '@/components/ui/button';
import { MarketColumn } from '@/components/market/MarketColumn';
import { DailyTab } from '@/components/wallet/DailyTab';
import type { TabItem } from '@/components/ui/tabs';
import { PageTabs } from '@/components/feed/PageTabs';
import { getShopData } from '@/lib/shop/list.server';
import { browse } from '@/lib/listings/cosmetic.server';
import { storeCardGroups } from '@/lib/listings/card.server';
import { latestProducts } from '@/lib/listings/product.server';
import type { MarketListingView } from '@/lib/market/market.contract';
import type { MarketGroup } from '@/lib/cards/market-types';
import {
  cardGroupToListingView,
  productToListingView,
  type LatestProduct,
} from '@/lib/listings/views';
import { ListingRows, ListingRowsPending } from '@/components/market/ListingRows';
import { useArrival } from '@/components/ui/arrive';
import { warmDailyTab } from '@/components/wallet/daily-shop-query';

const STORE_TABS = ['membership', 'shop', 'daily', 'market', 'cards', 'products'] as const;
type StoreTab = (typeof STORE_TABS)[number];

// Membership tier + shop catalog + active marketplace, all server-side so every
// tab is present at first paint / prefetched on intent instead of fetching on
// mount.
// The Cards and Products tabs are read with the page only when it opens on them (`tab`); otherwise their queries load
// them, warmed by the tab strip before they are picked (`storeCardsQuery`, `storeProductsQuery`).
type StoreCards = (MarketGroup & { cardTitle: string })[];
const fetchStore = createServerFn({ method: 'GET' })
  .validator((tab: StoreTab | null) => (STORE_TABS.includes(tab as StoreTab) ? tab : null))
  .handler(async ({ data: tab }) => {
    const session = await getRequestSession();
    const userId = session?.user?.id ?? null;
    const [tier, shop, listings, cards, products] = await Promise.all([
      userId ? getUserTier(userId) : Promise.resolve('free' as Tier),
      getShopData(userId),
      browse({ sort: 'recent', viewerId: userId }),
      tab === 'cards' ? storeCardGroups(userId) : Promise.resolve(null as StoreCards | null),
      tab === 'products' ? latestProducts() : Promise.resolve(null as LatestProduct[] | null),
    ]);
    return {
      tier,
      shop,
      listings: listings as unknown as MarketListingView[],
      cards,
      products,
      viewerId: userId,
    };
  });

const fetchStoreCards = createServerFn({ method: 'GET' }).handler(async () => {
  const session = await getRequestSession();
  return storeCardGroups(session?.user?.id ?? null);
});
const fetchStoreProducts = createServerFn({ method: 'GET' }).handler(() => latestProducts());
const storeCardsQuery = () => ({
  queryKey: ['store', 'cards'] as const,
  queryFn: () => fetchStoreCards(),
  staleTime: 60_000,
});
const storeProductsQuery = () => ({
  queryKey: ['store', 'products'] as const,
  queryFn: () => fetchStoreProducts(),
  staleTime: 60_000,
});

export const Route = createFileRoute('/_site/store/')({
  // `?tab=` is read from the location, not through `loaderDeps` (as on /compete): a dep made every tab click a new match,
  // which re-read the whole store (tier, catalog, market) and showed the pending page over the strip being used. The
  // match now stays: a tab click keeps the page, and the tabs that load on their own (Cards, Products, Daily) are warmed
  // by the strip before they are picked. A purchase still invalidates the route, so the balance stays one number.
  staleTime: 60_000,
  loader: ({ location }) => {
    const requested = (location.search as { tab?: unknown }).tab;
    return fetchStore({ data: STORE_TABS.includes(requested as StoreTab) ? (requested as StoreTab) : null });
  },
  head: () => ({
    meta: buildMeta({
      title: 'Store',
      description:
        'Membership tiers, the cosmetics shop, and the player marketplace — all in one place.',
      path: '/store',
    }),
    links: [buildCanonical('/store')],
  }),
  validateSearch: (
    search: Record<string, unknown>,
  ): { tab?: StoreTab; feature?: MemberFeature; kind?: ShopItemKind } => {
    const tab = search.tab;
    // `?kind=` opens the shop on one category (Settings links to the site themes). Only its shape is checked here
    // (a route module is on every page's critical path, so it does not import the category list); ShopPanel, which
    // loads with the store, keeps it only if it names a real category.
    const kind =
      typeof search.kind === 'string' && /^[A-Z_]{3,20}$/.test(search.kind)
        ? (search.kind as ShopItemKind)
        : undefined;
    // `?feature=` is set by `upgradeHref` when a gated action refuses, so the
    // membership tab can highlight what the viewer actually came for. Validated
    // against the registry rather than passed through — it reaches the DOM.
    const feature = MEMBER_FEATURES.find((f) => f.id === search.feature)?.id;
    return {
      ...(STORE_TABS.includes(tab as StoreTab) ? { tab: tab as StoreTab } : {}),
      ...(feature ? { feature } : {}),
      ...(kind ? { kind } : {}),
    };
  },
  component: Store,
});

function Store() {
  const { t } = useTranslation('site');
  const { t: te } = useTranslation('f-economy-plus');
  const { tier: currentTier, shop, listings, cards, products, viewerId } = Route.useLoaderData();
  const { tab: requestedTab, feature, kind } = Route.useSearch();
  const tab = requestedTab ?? (feature ? 'membership' : 'shop');
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  // Cards and Products: the loader's rows when the page opened on that tab, else their own query (warmed by the strip).
  const cardsQuery = useQuery({
    ...storeCardsQuery(),
    enabled: tab === 'cards',
    ...(cards ? { initialData: cards } : {}),
  });
  const productsQuery = useQuery({
    ...storeProductsQuery(),
    enabled: tab === 'products',
    ...(products ? { initialData: products } : {}),
  });
  const cardsArrival = useArrival(cardsQuery.data !== undefined || cardsQuery.isError);
  const productsArrival = useArrival(productsQuery.data !== undefined || productsQuery.isError);
  const prefetchTab = useCallback(
    (next: string) => {
      if (next === 'cards') void queryClient.prefetchQuery(storeCardsQuery());
      else if (next === 'products') void queryClient.prefetchQuery(storeProductsQuery());
      else if (next === 'daily') warmDailyTab(queryClient);
    },
    [queryClient],
  );

  const setTab = useCallback(
    (next: string) => {
      void navigate({ to: '/store', search: { tab: next as StoreTab }, replace: true });
    },
    [navigate],
  );

  const tabs: TabItem[] = [
    { id: 'shop', label: t('store-tab-shop', { defaultValue: 'Shop' }) },
    { id: 'market', label: t('store-tab-market', { defaultValue: 'Market' }) },
    { id: 'cards', label: t('store-tab-cards', { defaultValue: 'Cards' }) },
    { id: 'products', label: t('store-tab-products', { defaultValue: 'Products' }) },
    { id: 'daily', label: te('store-tab-daily', { defaultValue: 'Daily' }) },
    { id: 'membership', label: t('store-tab-membership', { defaultValue: 'Membership' }) },
  ];

  return (
    <PageLayout
      title={t('store-title', { defaultValue: 'Store' })}
      description={t('store-description', {
        defaultValue: 'Cosmetics for coins, the player market, and membership.',
      })}
      headerRight={
        shop.signedIn ? (
          <div className="flex items-center gap-3">
            <p className="t-body flex items-center gap-2 text-site-text">
              <span className="sr-only">
                {t('store-balance-label', { defaultValue: 'Your balance' })}
              </span>
              <CoinAmount amount={shop.coins} />
            </p>
            <Button asChild variant="default">
              <Link to="/wallet">
                <Wallet aria-hidden />
                {t('store-wallet', { defaultValue: 'Wallet' })}
              </Link>
            </Button>
          </div>
        ) : undefined
      }
    >
      <PageTabs
        tabs={tabs}
        value={tab}
        onChange={setTab}
        prefetch={prefetchTab}
        idBase="store"
        aria-label={t('store-title', { defaultValue: 'Store' })}
      />

      {tab === 'membership' && (
        <div role="tabpanel" id="store-panel-membership" aria-labelledby="store-tab-membership">
          <MembershipPanel
            currentTier={viewerId ? currentTier : null}
            returnPath="/store"
            highlightFeature={feature ?? null}
          />
        </div>
      )}
      {tab === 'shop' && (
        <div role="tabpanel" id="store-panel-shop" aria-labelledby="store-tab-shop">
          <ShopPanel data={shop} {...(kind ? { initialKind: kind } : {})} />
        </div>
      )}
      {tab === 'daily' && (
        <div role="tabpanel" id="store-panel-daily" aria-labelledby="store-tab-daily">
          <DailyTab signedIn={!!viewerId} />
        </div>
      )}
      {tab === 'market' && (
        <div role="tabpanel" id="store-panel-market" aria-labelledby="store-tab-market">
          <MarketColumn
            initialListings={listings}
            viewerId={viewerId}
            coins={shop.signedIn ? shop.coins : null}
          />
        </div>
      )}
      {tab === 'cards' && (
        <div role="tabpanel" id="store-panel-cards" aria-labelledby="store-tab-cards">
          {cardsQuery.data === undefined && !cardsQuery.isError ? (
            <ListingRowsPending />
          ) : (
            <div className={cardsArrival}>
              <ListingRows
                rows={(cardsQuery.data ?? []).map((g) =>
                  cardGroupToListingView(g, (game) =>
                    t('store-cards-foil', { defaultValue: '{{game}} · Foil', game }),
                  ),
                )}
                empty={t('store-cards-empty', { defaultValue: 'No trading cards are for sale right now.' })}
              />
            </div>
          )}
        </div>
      )}
      {tab === 'products' && (
        <div role="tabpanel" id="store-panel-products" aria-labelledby="store-tab-products">
          {productsQuery.data === undefined && !productsQuery.isError ? (
            <ListingRowsPending />
          ) : (
            <div className={productsArrival}>
              <ListingRows
                rows={(productsQuery.data ?? []).map(productToListingView)}
                empty={t('store-products-empty', { defaultValue: 'No creator products are on sale right now.' })}
              />
            </div>
          )}
        </div>
      )}
    </PageLayout>
  );
}
