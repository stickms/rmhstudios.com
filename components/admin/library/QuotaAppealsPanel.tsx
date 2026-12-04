/**
 * The upload-appeal queue, formerly the whole of `/admin/library-quota`.
 *
 * It is a panel rather than a page because "library admin" is one job with two
 * questions — is anyone waiting on me, and is the storage behind them healthy —
 * and answering the first one used to mean leaving the page that answers the
 * second. See `app/routes/_site/admin/library.tsx`.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useState } from 'react';
import { Check, Inbox, X } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { usePrompt } from '@/components/ui/prompt-dialog';
import { api } from '@/lib/contract/client';
import {
  adminQuotaDecideApi,
  adminQuotaRequestsApi,
} from '@/lib/library/admin-library.contract';
import { Button } from '@/components/ui/button';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

type QuotaRequest = {
  id: string;
  requestedTotal: number;
  reason: string;
  createdAt: string;
  user: {
    id: string;
    handle: string | null;
    name: string | null;
    used: number;
    currentQuota: number;
  };
};

export function QuotaAppealsPanel() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const prompt = usePrompt();
  const [requests, setRequests] = useState<QuotaRequest[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const arrival = useArrival(!loading);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const data = await api(adminQuotaRequestsApi);
      if (data.requests) setRequests(data.requests);
    } catch {
      // keep the previous queue
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const decide = useCallback(
    async (req: QuotaRequest, approve: boolean) => {
      let grantedTotal = req.requestedTotal;
      if (approve) {
        const input = await prompt({
          title: t('quota-grant-prompt', { defaultValue: 'New total upload cap to grant:' }),
          initialValue: String(req.requestedTotal),
        });
        if (input === null) return;
        const n = Number(input);
        if (!Number.isFinite(n) || n < 1) {
          toast.error(t('quota-grant-invalid', { defaultValue: 'Enter a valid number.' }));
          return;
        }
        grantedTotal = Math.floor(n);
      }
      setBusy(req.id);
      let failure: unknown = null;
      try {
        await api(adminQuotaDecideApi, { body: { id: req.id, approve, grantedTotal } });
      } catch (e) {
        failure = e ?? new Error('failed');
      }
      setBusy(null);
      if (!failure) {
        toast.success(
          approve
            ? t('quota-approved', {
                total: grantedTotal,
                defaultValue: 'Approved — cap set to {{total}}.',
              })
            : t('quota-denied', { defaultValue: 'Request denied.' }),
        );
        setRequests((prev) => prev.filter((r) => r.id !== req.id));
      } else {
        toast.error(
          refusalText.maybe(failure) ?? t('quota-decide-failed', { defaultValue: 'Could not update the request.' }),
        );
      }
    },
    [prompt, t, refusalText],
  );

  if (loading) {
    return (
      <AdminRowsSkeleton
        label={t('quota-loading', { defaultValue: 'Loading upload appeals' })}
        rows={3}
        lines={['t-heading', 't-body', 't-body']}
        widths={['8rem', '18rem', '6rem']}
        lineClassName="mt-1"
        trailing
        listClassName="divide-y divide-site-border"
        rowClassName="py-4 first:pt-0 last:pb-0"
      />
    );
  }

  if (requests.length === 0) {
    return (
      <EmptyState
        className={arrival}
        icon={Inbox}
        title={t('quota-none', { defaultValue: 'No pending upload appeals.' })}
      />
    );
  }

  return (
    <ul className={cn('divide-y divide-site-border', arrival)}>
      {requests.map((req) => {
        const who = req.user.handle ? `@${req.user.handle}` : (req.user.name ?? req.user.id);
        return (
          <li key={req.id} className="py-4 first:pt-0 last:pb-0">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <p className="t-heading text-site-text">{who}</p>
                <p className="mt-1 t-body text-site-text-muted">
                  {t('quota-summary', {
                    used: req.user.used,
                    current: req.user.currentQuota,
                    requested: req.requestedTotal,
                    defaultValue:
                      'Using {{used}} of {{current}} — requesting a cap of {{requested}}',
                  })}
                </p>
                {req.reason && (
                  <p className="t-body mt-2 whitespace-pre-wrap text-site-text">{req.reason}</p>
                )}
                <p className="mt-2 t-body text-site-text-muted">
                  {fmt.relative(new Date(req.createdAt))}
                </p>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                <Button
                  size="sm"
                  variant="default"
                  disabled={busy === req.id}
                  onClick={() => decide(req, false)}
                >
                  <X aria-hidden /> {t('deny', { defaultValue: 'Deny' })}
                </Button>
                <Button size="sm" loading={busy === req.id} onClick={() => decide(req, true)}>
                  <Check aria-hidden /> {t('approve', { defaultValue: 'Approve' })}
                </Button>
              </div>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
