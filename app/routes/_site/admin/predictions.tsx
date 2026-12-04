/**
 * Admin — Prediction Markets moderation + resolution.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { AdminBody } from '@/components/admin/AdminBody';
import { useEffect, useState, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { createFileRoute } from '@tanstack/react-router';
import { Check, X, Sparkles } from 'lucide-react';
import { toast } from '@/lib/toast';
import { PageLayout } from '@/components/feed/PageLayout';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Button } from '@/components/ui/button';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { api } from '@/lib/contract/client';
import {
  adminModeratePredictionApi,
  adminPredictionQueueApi,
  adminResolvePredictionApi,
} from '@/lib/predictions/predictions.contract';
import type { SerializedMarket } from '@/lib/predictions/predictions.server';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Handle } from '@/components/ui/handle';

type AdminMarket = SerializedMarket;

export const Route = createFileRoute('/_site/admin/predictions')({
  head: () => ({ meta: [{ title: 'Prediction Markets | Admin' }] }),
  component: AdminPredictionsPage,
});

function AdminPredictionsPage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const confirm = useConfirm();
  const [pending, setPending] = useState<AdminMarket[]>([]);
  const [open, setOpen] = useState<AdminMarket[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const arrival = useArrival(!loading);

  const load = useCallback(() => {
    setLoading(true);
    api(adminPredictionQueueApi)
      .then((data) => {
        setPending(data.pending ?? []);
        setOpen(data.open ?? []);
      })
      .catch(() => toast.error(t('predictions-load-failed', { defaultValue: 'Failed to load predictions.' })))
      .finally(() => setLoading(false));
  }, [t]);

  useEffect(() => {
    load();
  }, [load]);

  async function moderate(id: string, action: 'approve' | 'deny') {
    setBusy(id);
    try {
      try {
        await api(adminModeratePredictionApi, { params: { id }, body: { action } });
      } catch (e) {
        toast.error(refusalText.maybe(e) || t('action-failed', { defaultValue: 'Action failed.' }));
        return;
      }
      toast.success(
        action === 'approve'
          ? t('approved', { defaultValue: 'Approved' })
          : t('denied', { defaultValue: 'Denied' }),
      );
      load();
    } finally {
      setBusy(null);
    }
  }

  async function resolve(id: string, outcome: 'YES' | 'NO') {
    if (!(await confirm({ title: t('resolve-confirm', { defaultValue: 'Resolve this market to {{outcome}}? This pays out winners and cannot be undone.', outcome }), danger: true }))) {
      return;
    }
    setBusy(id);
    try {
      let data;
      try {
        data = await api(adminResolvePredictionApi, { params: { id }, body: { outcome } });
      } catch (e) {
        toast.error(refusalText.maybe(e) || t('action-failed', { defaultValue: 'Action failed.' }));
        return;
      }
      toast.success(t('resolved-paid', { defaultValue: 'Resolved {{outcome}} — paid {{payouts}} coins', outcome, payouts: data.payouts }));
      load();
    } finally {
      setBusy(null);
    }
  }

  // A market row: title, a detail line, a meta line, and the two decision buttons.
  const marketRowsSkeleton = (
    <AdminRowsSkeleton
      label={t('predictions-loading', { defaultValue: 'Loading markets' })}
      rows={2}
      lines={['t-heading', 't-body', 't-body']}
      widths={['50%', '75%', '40%']}
      lineClassName="mt-1"
      actions={2}
      listClassName=""
      rowClassName="border-t border-site-border py-4"
    />
  );

  return (
    <PageLayout
      title={t('predictions-title', { defaultValue: 'Prediction Markets' })}
      wide
      backTo="/admin"
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
    >
      <AdminBody>
        {/* Both sections and their headings draw from the first frame; the counts and rows wait. */}
        <>
            {/* Pending approval */}
            <section>
              <h2 className="t-heading pb-3 text-site-text">
                {t('pending-approval', { defaultValue: 'Pending approval' })}
                {loading ? null : ` (${pending.length})`}
              </h2>
              {loading ? (
                marketRowsSkeleton
              ) : pending.length === 0 ? (
                <EmptyState className={arrival} title={t('none-pending', { defaultValue: 'Nothing waiting for review.' })} />
              ) : (
                <div className={arrival}>
                {pending.map((m) => (
                  <div key={m.id} className="flex flex-col gap-3 border-t border-site-border py-4 sm:flex-row sm:items-start sm:justify-between">
                    <div className="min-w-0">
                      <h3 className="t-heading text-site-text">{m.title}</h3>
                      {m.description && <p className="mt-1 t-body text-site-text-muted">{m.description}</p>}
                      <p className="mt-2 t-body text-site-text-muted">
                        {m.creator ? <Handle handle={m.creator.handle ?? m.creator.name ?? t('user-fallback', { defaultValue: 'user' })} /> : t('system', { defaultValue: 'system' })}
                        {m.closesAt ? ` · ${t('closes-at', { defaultValue: 'closes {{time}}', time: fmt.dateTime(new Date(m.closesAt)) })}` : ''}
                      </p>
                    </div>
                    <div className="flex flex-wrap gap-2 sm:shrink-0">
                      <Button size="sm" variant="default" loading={busy === m.id} onClick={() => moderate(m.id, 'approve')}>
                        <Check aria-hidden /> {t('approve', { defaultValue: 'Approve' })}
                      </Button>
                      <Button size="sm" variant="danger" loading={busy === m.id} onClick={() => moderate(m.id, 'deny')}>
                        <X aria-hidden /> {t('deny', { defaultValue: 'Deny' })}
                      </Button>
                    </div>
                  </div>
                ))}
                </div>
              )}
            </section>

            {/* Open markets — resolve */}
            <section>
              <h2 className="t-heading pb-3 text-site-text">
                {t('open-markets', { defaultValue: 'Open markets' })}
                {loading ? null : ` (${open.length})`}
              </h2>
              {loading ? (
                marketRowsSkeleton
              ) : open.length === 0 ? (
                <EmptyState className={arrival} title={t('none-open', { defaultValue: 'No open markets.' })} />
              ) : (
                <div className={arrival}>
                {open.map((m) => (
                  <div key={m.id} className="flex flex-col gap-3 border-t border-site-border py-4 sm:flex-row sm:items-start sm:justify-between">
                    <div className="min-w-0">
                      <h3 className="flex items-center gap-2 t-heading text-site-text">
                        {m.title}
                        {m.isAiGenerated && <Sparkles className="size-4 shrink-0 text-site-accent" aria-label={t('ai-generated', { defaultValue: 'AI generated' })} role="img" />}
                      </h3>
                      <p className="mt-1 t-body text-site-text-muted">
                        {t('market-stats', { defaultValue: '{{percent}}% YES · {{volume}} vol', percent: m.yesPercent, volume: m.volume })}
                        {m.closesAt ? ` · ${t('closes-at', { defaultValue: 'closes {{time}}', time: fmt.dateTime(new Date(m.closesAt)) })}` : ''}
                      </p>
                    </div>
                    <div className="flex flex-wrap gap-2 sm:shrink-0">
                      <Button size="sm" variant="default" loading={busy === m.id} onClick={() => resolve(m.id, 'YES')}>
                        {t('resolve-yes', { defaultValue: 'Resolve YES' })}
                      </Button>
                      <Button size="sm" variant="danger" loading={busy === m.id} onClick={() => resolve(m.id, 'NO')}>
                        {t('resolve-no', { defaultValue: 'Resolve NO' })}
                      </Button>
                    </div>
                  </div>
                ))}
                </div>
              )}
            </section>
        </>
      </AdminBody>
    </PageLayout>
  );
}
