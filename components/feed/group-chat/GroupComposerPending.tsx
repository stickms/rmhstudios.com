import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';

/**
 * `GroupComposerBar` while its group loads: the same bar (`.conversation__composer`, one wrapping row of `h-9` tools,
 * the field and Send) holding its place at the bottom of the column, inert. The tools that need the group (attach,
 * emoji, checklist, send later) keep their slots; the field shows its placeholder and Send is disabled.
 */
export function GroupComposerPending() {
  const { t } = useTranslation('feed');
  return (
    <div className="conversation__composer" aria-hidden>
      <div className="flex flex-wrap items-end gap-2">
        <Skeleton className="size-9 rounded-full" />
        <div className="flex h-9 items-center">
          <Skeleton className="size-8 rounded-full" />
        </div>
        <Skeleton className="size-9 rounded-full" />
        <div className="order-first min-w-full flex-1 sm:order-none sm:min-w-0">
          <div className="w-full truncate rounded-site surface-field px-3 py-2 text-sm text-site-text-muted">
            {t('group-message-placeholder-pending', { defaultValue: 'Message…' })}
          </div>
        </div>
        <Button variant="primary" disabled tabIndex={-1} className="h-9">
          {t('conversation-send', { defaultValue: 'Send' })}
        </Button>
        <Skeleton className="size-9 rounded-site" />
      </div>
    </div>
  );
}
