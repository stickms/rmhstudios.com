import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { useArrival } from '@/components/ui/arrive';
import { toast } from '@/lib/toast';
import { api } from '@/lib/contract/client';
import { adminEmailCampaigns, adminEmailResume, type EmailCampaignRow } from '@/lib/admin/email.contract';
import { cn } from '@/lib/utils';
import { categoryName } from '@/components/admin/email/labels';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

function statusBadge(t: TFunction, status: EmailCampaignRow['status']) {
  switch (status) {
    case 'sending':
      return (
        <Badge variant="warning">
          {t('email-status-sending', {
            defaultValue: 'Sending',
          })}
        </Badge>
      );
    case 'sent':
      return (
        <Badge variant="success">
          {t('email-status-sent', {
            defaultValue: 'Sent',
          })}
        </Badge>
      );
    case 'failed':
      return (
        <Badge variant="danger">
          {t('email-status-failed', {
            defaultValue: 'Failed',
          })}
        </Badge>
      );
  }
}

/** Recent sends with their progress. Refreshes every few seconds while one is sending. */
export function CampaignHistory({ refreshKey }: { refreshKey: number }) {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const [rows, setRows] = useState<EmailCampaignRow[] | null>(null);
  const arrival = useArrival(rows !== null);

  const load = useCallback(() => {
    api(adminEmailCampaigns)
      .then((r) => setRows(r.campaigns))
      .catch(() => setRows((prev) => prev ?? []));
  }, []);

  useEffect(load, [load, refreshKey]);

  const sending = rows?.some((r) => r.status === 'sending') ?? false;
  useEffect(() => {
    if (!sending) return;
    const timer = setTimeout(load, 4000);
    return () => clearTimeout(timer);
  }, [sending, rows, load]);

  async function resume(row: EmailCampaignRow) {
    try {
      await api(adminEmailResume, {
        params: {
          id: row.id,
        },
      });
      toast.success(
        t('email-resumed', {
          defaultValue: 'Sending resumed',
        }),
      );
      load();
    } catch (e) {
      toast.error(
        refusalText.maybe(e) ||
          t('email-resume-failed', {
            defaultValue: 'Could not resume',
          }),
      );
    }
  }

  return (
    <section className="space-y-3">
      <h2 className="t-heading text-site-text">
        {t('email-history', {
          defaultValue: 'Sent emails',
        })}
      </h2>
      {rows === null ? (
        <AdminRowsSkeleton
          label={t('email-history-loading', { defaultValue: 'Loading sent emails' })}
          rows={3}
          lines={['t-label', 't-body', 't-meta', 't-meta']}
          widths={['8rem', '60%', '45%', '30%']}
          lineClassName="mt-1"
          rowClassName="py-3"
        />
      ) : rows.length === 0 ? (
        <EmptyState
          className={arrival}
          description={t('email-history-empty', {
            defaultValue: 'No emails sent yet.',
          })}
        />
      ) : (
        <ul className={cn('divide-y divide-site-border border-t border-site-border', arrival)}>
          {rows.map((r) => (
            <li key={r.id} className="flex flex-wrap items-start justify-between gap-3 py-3">
              <div className="min-w-0 flex-1 basis-64 space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  {statusBadge(t, r.status)}
                  <Badge>{categoryName(t, r.category)}</Badge>
                </div>
                <p className="t-body break-words text-site-text">{r.subject}</p>
                {r.ignoreFrequencyCap ? (
                  <p className="t-meta">
                    {t('email-history-override', {
                      defaultValue: 'Sent past the frequency cap',
                    })}
                  </p>
                ) : null}
                {r.duplicates > 0 || r.throttled > 0 ? (
                  <p className="t-meta">
                    {t('email-history-skips', {
                      duplicates: r.duplicates,
                      throttled: r.throttled,
                      defaultValue: 'Skipped: {{duplicates}} already had it · {{throttled}} emailed too recently',
                    })}
                  </p>
                ) : null}
                <p className="t-meta">
                  {t('email-history-counts', {
                    sent: r.sent,
                    total: r.total,
                    failed: r.failed,
                    skipped: r.skipped,
                    defaultValue: '{{sent}} of {{total}} sent · {{failed}} failed · {{skipped}} skipped',
                  })}
                </p>
                <p className="t-meta">
                  {fmt.dateTime(new Date(r.createdAt))}
                  {r.author ? ` · ${r.author}` : ''}
                </p>
              </div>
              {r.canResume ? (
                <Button size="sm" onClick={() => resume(r)}>
                  {t('email-resume', {
                    defaultValue: 'Resume',
                  })}
                </Button>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
