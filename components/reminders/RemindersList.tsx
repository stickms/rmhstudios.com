import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { AlarmClock, X } from 'lucide-react';
import { EmptyState } from '@/components/ui/empty-state';
import { IconButton } from '@/components/ui/icon-button';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { api } from '@/lib/contract/client';
import { cancelReminderApi, listRemindersApi } from '@/lib/reminders/reminders.contract';
import type { ReminderView } from '@/lib/reminders/shared';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

/**
 * Pending reminders, soonest first (plan U7). Rendered by the Saves hub.
 * The list is fetched after mount, so formatting times in the viewer's own
 * locale and zone cannot mismatch a server render.
 */
export function RemindersList() {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('c-saves');
  const [items, setItems] = useState<ReminderView[] | null>(null);
  const arrival = useArrival(items !== null);

  useEffect(() => {
    let cancelled = false;
    api(listRemindersApi)
      .then((d) => {
        if (!cancelled) setItems(d.reminders);
      })
      .catch(() => {
        if (!cancelled) setItems([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function cancel(id: string) {
    const prev = items;
    setItems((list) => list?.filter((r) => r.id !== id) ?? null);
    const ok = await api(cancelReminderApi, {
      params: {
        id,
      },
    }).then(
      () => true,
      () => false,
    );
    if (!ok) {
      setItems(prev);
      toast.error(
        t('remind-cancel-error', {
          defaultValue: "Couldn't cancel the reminder",
        }),
      );
    }
  }

  if (items === null) {
    return (
      <div role="status" aria-label={t('reminders-loading', { defaultValue: 'Loading reminders' })}>
        <ul aria-hidden className="space-y-2">
          {[0, 1, 2].map((i) => (
            <li key={i} className="flex items-center gap-3 border-b border-site-border py-3">
              <Skeleton className="size-5 shrink-0 rounded-full" />
              <div className="min-w-0 flex-1">
                <SkeletonText variant="t-body" widths={['60%']} />
                <SkeletonText variant="t-meta" widths={['6rem']} />
              </div>
            </li>
          ))}
        </ul>
      </div>
    );
  }
  if (items.length === 0) {
    return (
      <EmptyState
        icon={AlarmClock}
        className={arrival}
        title={t('reminders-empty-title', {
          defaultValue: 'No reminders',
        })}
        description={t('reminders-empty-desc', {
          defaultValue: 'Use "Remind me" on a post or notification to bring it back later.',
        })}
      />
    );
  }
  return (
    <ul className={cn('space-y-2', arrival)}>
      {items.map((r) => (
        <li key={r.id}>
          <div className="row-hover flex flex-row items-center gap-3 border-b border-site-border py-3">
            <a href={r.url} className="flex min-w-0 flex-1 items-center gap-3">
              <AlarmClock className="h-5 w-5 shrink-0 text-site-text-muted" aria-hidden />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-sm font-medium text-site-text">{r.label}</span>
                <span className="block truncate text-xs text-site-text-muted">
                  {fmt.dateTime(new Date(r.remindAt), {
                    weekday: 'short',
                    month: 'short',
                    day: 'numeric',
                    hour: 'numeric',
                    minute: '2-digit',
                  })}
                  {r.note ? ` · ${r.note}` : ''}
                </span>
              </span>
            </a>
            <IconButton
              icon={X}
              variant="ghost"
              size="icon-sm"
              onClick={() => void cancel(r.id)}
              label={t('remind-cancel', {
                defaultValue: 'Cancel reminder',
              })}
            />
          </div>
        </li>
      ))}
    </ul>
  );
}
