import { useRefusalText } from '@/components/errors/useRefusalText';
import { createFileRoute } from '@tanstack/react-router';
import { AdminBody } from '@/components/admin/AdminBody';
import { PageLayout } from '@/components/feed/PageLayout';
import { useEffect, useState, useCallback } from 'react';
import { Coins, Store } from 'lucide-react';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { formatRelativeTime } from '@/lib/i18n/relative-time';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { listAdminHeldListingsApi, resolveAdminHeldListingApi } from '@/lib/admin/admin-ops.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

import { Handle } from '@/components/ui/handle';
export const Route = createFileRoute('/_site/admin/market')({
  head: () => ({ meta: [{ title: 'Marketplace Review | RMH Studios' }] }),
  component: AdminMarketPage,
});

/** Mirrors `HeldListing` in lib/listings/cosmetic.server.ts (server-only module). */
interface HeldListingRow {
  id: string;
  itemId: string;
  priceCoins: number;
  createdAt: string;
  item: { id: string; name: string; kind: string; rarity: string } | null;
  seller: { id: string; name: string | null; handle: string | null };
  medianCoins: number | null;
  recentSales: number;
}

type Action = 'release' | 'cancel';

/**
 * Marketplace listings frozen as HELD: a buy at ≥10× the item's 30-day median
 * stopped before any coins moved. Release puts the listing back on sale at the
 * reviewed price (the frozen buy is not replayed); cancel closes it and returns
 * the item to the seller.
 */
function AdminMarketPage() { const fmt = useLocaleFormat(); 
  const { t, i18n } = useTranslation('admin');
  const refusalText = useRefusalText();
  const [rows, setRows] = useState<HeldListingRow[]>([]);
  const [loading, setLoading] = useState(true);
  const arrival = useArrival(!loading);
  // One request at a time across the whole queue: every action button is
  // disabled while any is in flight.
  const [busy, setBusy] = useState<{ id: string; action: Action } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api(listAdminHeldListingsApi, { retries: 0 });
      setRows(data.listings ?? []);
    } catch (e) {
      toast.error(
        refusalText.maybe(e) ??
          t('market-review-load-failed', { defaultValue: "Couldn't load held listings" }),
      );
      // An HTTP refusal empties the list; a network failure leaves it as it was.
      if (e instanceof HttpError) setRows([]);
    } finally {
      setLoading(false);
    }
  }, [t, refusalText]);

  useEffect(() => {
    void load();
  }, [load]);

  const act = async (id: string, action: Action) => {
    if (busy) return;
    setBusy({ id, action });
    try {
      try {
        await api(resolveAdminHeldListingApi, { params: { id }, body: { action } });
      } catch (e) {
        toast.error(refusalText.maybe(e) ?? t('action-failed-appeals', { defaultValue: 'Action failed' }));
        // 409: someone else resolved it (or the seller cancelled) — drop it.
        if (e instanceof HttpError && e.status === 409) {
          setRows((prev) => prev.filter((r) => r.id !== id));
        }
        return;
      }
      toast.success(
        action === 'release'
          ? t('market-review-released', { defaultValue: 'Listing is back on sale' })
          : t('market-review-canceled', { defaultValue: 'Listing canceled, item returned' }),
      );
      setRows((prev) => prev.filter((r) => r.id !== id));
    } catch {
      toast.error(t('action-failed-appeals', { defaultValue: 'Action failed' }));
    } finally {
      setBusy(null);
    }
  };

  return (
    <PageLayout
      title={t('market-review-title', { defaultValue: 'Marketplace Review' })}
      description={t('market-review-description', {
        defaultValue:
          'Listings held after a buy at 10× or more of the 30-day median price. No coins moved.',
      })}
      backTo="/admin"
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
      wide
    >
      <AdminBody width="narrow">
        {loading ? (
          <AdminRowsSkeleton
            label={t('market-loading', { defaultValue: 'Loading listings' })}
            rows={4}
            lines={['t-heading', 't-body', 't-body']}
            widths={['40%', '55%', '70%']}
            actions={1}
            listClassName="divide-y divide-site-border"
            rowClassName="space-y-3 py-4 first:pt-0 last:pb-0"
          />
        ) : rows.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Store}
            title={t('market-review-empty', { defaultValue: 'No listings are held for review.' })}
          />
        ) : (
          <div className={cn('divide-y divide-site-border', arrival)}>
            {rows.map((r) => {
              const name = r.item?.name ?? r.itemId;
              return (
                <div key={r.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="t-heading break-words text-site-text">{name}</div>
                      <div className="t-body text-site-text-muted">
                        <Handle handle={r.seller.handle ?? r.seller.name ?? r.seller.id.slice(0, 6)} />
                        {' · '}
                        {t('market-review-listed', {
                          defaultValue: 'listed {{when}}',
                          when: formatRelativeTime(r.createdAt, i18n.language),
                        })}
                      </div>
                    </div>
                    <Badge
                      variant="default"
                      icon={<Coins className="text-site-warning" aria-hidden />}
                    >
                      {fmt.number(r.priceCoins)}
                    </Badge>
                  </div>
                  <p className="t-body text-site-text-muted break-words">
                    {r.medianCoins == null
                      ? t('market-review-no-median', {
                          defaultValue: 'No sales of this item in the last 30 days',
                        })
                      : t('market-review-median', {
                          defaultValue: '30-day median {{median}} coins over {{sales}} sales',
                          median: fmt.number(Math.round(r.medianCoins)),
                          sales: r.recentSales,
                        })}
                  </p>
                  <div className="flex flex-wrap gap-2">
                    <Button
                      size="sm"
                      onClick={() => act(r.id, 'release')}
                      disabled={busy !== null}
                      loading={busy?.id === r.id && busy.action === 'release'}
                    >
                      {t('market-review-release', { defaultValue: 'Release to sale' })}
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      onClick={() => act(r.id, 'cancel')}
                      disabled={busy !== null}
                      loading={busy?.id === r.id && busy.action === 'cancel'}
                    >
                      {t('market-review-cancel', { defaultValue: 'Cancel listing' })}
                    </Button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </AdminBody>
    </PageLayout>
  );
}
