import { useState } from 'react';
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Plus, TrendingUp } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Tabs } from '@/components/ui/tabs';
import { Skeleton } from '@/components/ui/skeleton';
import { PredictionCard } from './PredictionCard';
import { useSignInPrompt } from '@/hooks/useSignInPrompt';
import { CreatePredictionModal } from './CreatePredictionModal';
import type { Market } from './types';
import { api } from '@/lib/contract/client';
import { listPredictionsApi } from '@/lib/predictions/predictions.contract';
import { EmptyState } from '@/components/ui/empty-state';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

interface Props {
  coins: number;
  setCoins: (coins: number) => void;
  /** Signed-out visitors read the markets; trading and creating ask first. */
  signedIn: boolean;
}

type Filter = 'open' | 'resolved' | 'mine';

/**
 * One filter's markets. Shared by the list (which reads it) and the Predictions page and the filter strip (which warm
 * it, so a switch finds the cards already there). A failed read is an empty list, as it always was.
 */
export const marketsQuery = (filter: Filter) =>
  queryOptions({
    queryKey: ['predictions', 'markets', filter] as const,
    queryFn: () =>
      api(listPredictionsApi, { query: { filter } })
        .then((data) => data.markets as Market[])
        .catch(() => [] as Market[]),
    staleTime: 30_000,
  });

export function PredictionsMarketTab({ coins, setCoins, signedIn }: Props) {
  const { t } = useTranslation('c-predictions');
  const promptSignIn = useSignInPrompt();
  const [filter, setFilter] = useState<Filter>('open');
  const [createOpen, setCreateOpen] = useState(false);
  const qc = useQueryClient();
  const { data: markets = [], isPending: loading } = useQuery(marketsQuery(filter));
  const arrival = useArrival(!loading);

  const handleUpdated = (m: Market) => {
    qc.setQueryData(marketsQuery(filter).queryKey, (prev) => prev?.map((x) => (x.id === m.id ? m : x)));
  };

  const handleCreated = (m: Market) => {
    // New submissions are PENDING; they belong under the "mine" filter.
    qc.setQueryData(marketsQuery('mine').queryKey, (prev) => (prev ? [m, ...prev] : prev));
  };

  const filters: {
    id: Filter;
    label: string;
  }[] = [
    {
      id: 'open',
      label: t('filter-open', {
        defaultValue: 'Open',
      }),
    },
    {
      id: 'resolved',
      label: t('filter-resolved', {
        defaultValue: 'Resolved',
      }),
    },
    {
      id: 'mine',
      label: t('filter-mine', {
        defaultValue: 'Mine',
      }),
    },
  ];

  return (
    <div className="flex flex-col gap-4 pb-12">
      {/* Filter row + create. The filters were a hand-rolled row of tinted
          buttons with no tab semantics and their own active style — a third
          switcher look on the same page as the Markets/Games strip above it.
          They are the shared strip now, small, at the width three short labels
          need. */}
      <div className="flex items-center gap-2">
        <Tabs
          size="sm"
          className="w-auto min-w-0 max-w-xs flex-1"
          tabs={filters}
          value={filter}
          onChange={(id) => setFilter(id as Filter)}
          prefetch={(id) => {
            if (id !== 'mine' || signedIn) void qc.prefetchQuery(marketsQuery(id as Filter));
          }}
          aria-label={t('filter-aria-label', {
            defaultValue: 'Filter markets',
          })}
        />
        <Button
          variant="default"
          size="sm"
          className="ml-auto"
          onClick={() =>
            signedIn
              ? setCreateOpen(true)
              : promptSignIn(
                  t('create-sign-in', {
                    defaultValue: 'Sign in to open a market.',
                  }),
                )
          }
        >
          <Plus className="size-4" aria-hidden />
          {t('create', {
            defaultValue: 'Create',
          })}
        </Button>
      </div>

      {/* List */}
      {loading ? (
        // The cards' own shape while they load, so the list does not jump when they land.
        <div className="grid gap-3 sm:grid-cols-2" aria-hidden>
          {Array.from({ length: 4 }, (_, i) => (
            <Skeleton key={i} className="h-44 rounded-site" />
          ))}
        </div>
      ) : markets.length === 0 ? (
        <div className={arrival}>
          <EmptyState
            icon={TrendingUp}
            title={
              filter === 'mine'
                ? t('empty-mine', {
                    defaultValue: "You haven't created or traded any predictions yet.",
                  })
                : filter === 'resolved'
                  ? t('empty-resolved', {
                      defaultValue: 'No resolved markets yet.',
                    })
                  : t('empty-open', {
                      defaultValue: 'No open markets right now. Create the first one!',
                    })
            }
          />
        </div>
      ) : (
        <div className={cn('grid gap-3 sm:grid-cols-2', arrival)}>
          {markets.map((m) => (
            <PredictionCard
              key={m.id}
              market={m}
              coins={coins}
              setCoins={setCoins}
              onUpdated={handleUpdated}
              signedIn={signedIn}
            />
          ))}
        </div>
      )}

      <CreatePredictionModal open={createOpen} onClose={() => setCreateOpen(false)} onCreated={handleCreated} />
    </div>
  );
}
