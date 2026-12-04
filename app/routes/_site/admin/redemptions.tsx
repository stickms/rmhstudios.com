import { useRefusalText } from '@/components/errors/useRefusalText';
import { createFileRoute } from '@tanstack/react-router';
import { AdminBody } from '@/components/admin/AdminBody';
import { PageLayout } from '@/components/feed/PageLayout';
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Coins, Gift, Package, Banknote } from 'lucide-react';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { adminRedemptionsQuery } from '@/lib/admin/admin-ops.queries';

import { reviewRedemptionApi } from '@/lib/admin/admin-tools.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Handle } from '@/components/ui/handle';
export const Route = createFileRoute('/_site/admin/redemptions')({
  head: () => ({ meta: [{ title: 'Redemption Queue | RMH Studios' }] }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, adminRedemptionsQuery()),
  component: AdminRedemptionsPage,
});

interface RedemptionRow {
  id: string;
  kind: 'SUB_CREDIT' | 'MERCH' | 'PAYOUT';
  amountCoins: number;
  tierGranted: string | null;
  monthsGranted: number | null;
  note: string | null;
  createdAt: string;
  user: { id: string; name: string | null; handle: string | null };
}

const KIND_ICON = { SUB_CREDIT: Gift, MERCH: Package, PAYOUT: Banknote } as const;

function AdminRedemptionsPage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const query = adminRedemptionsQuery();
  // A failed read shows an empty queue.
  const { data, isPending: loading } = useQuery(query);
  const rows: RedemptionRow[] = data?.requests ?? [];
  const arrival = useArrival(!loading);
  const [busyId, setBusyId] = useState<string | null>(null);

  const act = async (id: string, action: 'approve' | 'reject' | 'fulfill') => {
    setBusyId(id);
    try {
      try {
        await api(reviewRedemptionApi, { params: { id }, body: { action } });
      } catch (error) {
        toast.error(
          refusalText.maybe(error) ?? t('action-failed-appeals', { defaultValue: 'Action failed' }),
        );
        return;
      }
      toast.success(
        action === 'reject'
          ? t('rejected', { defaultValue: 'Declined and refunded' })
          : t('done', { defaultValue: 'Done' }),
      );
      queryClient.setQueryData(query.queryKey, (old) =>
        old ? { requests: old.requests.filter((r) => r.id !== id) } : old,
      );
    } finally {
      setBusyId(null);
    }
  };

  return (
    <PageLayout
      title={t('redemptions-title', { defaultValue: 'Redemption Queue' })}
      backTo="/admin"
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
      wide
    >
      <AdminBody width="narrow">
        {loading ? (
          <AdminRowsSkeleton
            label={t('redemptions-loading', { defaultValue: 'Loading redemptions' })}
            rows={4}
            lines={['t-heading', 't-body', 't-body']}
            widths={['40%', '30%', '70%']}
            avatar={40}
            actions={2}
            listClassName="divide-y divide-site-border"
            rowClassName="space-y-3 py-4 first:pt-0 last:pb-0"
          />
        ) : rows.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Coins}
            title={t('redemptions-empty', { defaultValue: 'No pending redemption requests.' })}
          />
        ) : (
          <div className={cn('divide-y divide-site-border', arrival)}>
            {rows.map((r) => {
              const Icon = KIND_ICON[r.kind];
              return (
                <div key={r.id} className="space-y-3 py-4 first:pt-0 last:pb-0">
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex min-w-0 items-center gap-3">
                      <Icon className="size-5 shrink-0 text-site-accent" aria-hidden />
                      <div className="min-w-0">
                        <div className="truncate t-heading text-site-text">
                          {r.kind === 'SUB_CREDIT'
                            ? t('sub-summary', {
                                count: Number(r.monthsGranted ?? 1), defaultValue_one: '{{months}} month of {{tier}}', defaultValue: '{{months}} months of {{tier}}',
                                months: r.monthsGranted ?? 1,
                                tier: r.tierGranted ?? '',
                              })
                            : r.kind === 'MERCH'
                              ? t('merch', { defaultValue: 'Merch redemption' })
                              : t('payout', { defaultValue: 'Cash payout' })}
                        </div>
                        <div className="t-body text-site-text-muted">
                          <Handle handle={r.user.handle ?? r.user.name ?? r.user.id.slice(0, 6)} />
                          {' · '}
                          {fmt.relative(new Date(r.createdAt))}
                        </div>
                      </div>
                    </div>
                    <Badge
                      variant="default"
                      icon={<Coins className="text-site-warning" aria-hidden />}
                    >
                      {r.amountCoins}
                    </Badge>
                  </div>
                  {r.note && (
                    <p className="border-l-2 border-site-border pl-3 t-body text-site-text-muted">
                      {r.note}
                    </p>
                  )}
                  <div className="flex flex-wrap gap-2">
                    <Button
                      size="sm"
                      onClick={() => act(r.id, r.kind === 'SUB_CREDIT' ? 'approve' : 'fulfill')}
                      loading={busyId === r.id}
                    >
                      {r.kind === 'SUB_CREDIT'
                        ? t('grant', { defaultValue: 'Grant credit' })
                        : t('fulfill', { defaultValue: 'Mark fulfilled' })}
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      onClick={() => act(r.id, 'reject')}
                      loading={busyId === r.id}
                    >
                      {t('decline', { defaultValue: 'Decline & refund' })}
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
