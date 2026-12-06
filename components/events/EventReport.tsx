// Report an event or one of its updates, and the host's "Removed by a moderator" line (s17-16). Its own file so
// `pnpm i18n:extract` files the strings under `event-reports`, and so the report dialog (it carries zod) loads only when
// a member opens it, not with the event list.
import { lazy, Suspense, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Flag } from 'lucide-react';
import { Button } from '@/components/ui/button';

const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

/** "Report" for an event or one update on it. Rendered only for a signed-in member who is not its author. */
export function ReportEventButton({
  entityType,
  entityId,
}: {
  entityType: 'event' | 'event-update';
  entityId: string;
}) {
  const { t } = useTranslation('event-reports');
  const [open, setOpen] = useState(false);
  const label =
    entityType === 'event'
      ? t('report-event', { defaultValue: 'Report this event' })
      : t('report-update', { defaultValue: 'Report this update' });
  return (
    <>
      <Button size="sm" variant="ghost" aria-label={label} title={label} onClick={() => setOpen(true)}>
        <Flag aria-hidden />
        {t('report', { defaultValue: 'Report' })}
      </Button>
      {open && (
        <Suspense fallback={null}>
          <ReportDialog open onOpenChange={setOpen} entityType={entityType} entityId={entityId} />
        </Suspense>
      )}
    </>
  );
}

/** The line the host reads on their own event after a moderator took it down. Text on a rule, never a tinted box. */
export function RemovedByModerator({ className }: { className?: string | undefined }) {
  const { t } = useTranslation('event-reports');
  return (
    <p role="status" className={className ?? 't-meta border-b border-site-border pb-2'}>
      {t('removed', { defaultValue: 'Removed by a moderator' })}
      {' · '}
      {t('removed-hint', { defaultValue: 'Only you can see this event. Its guests keep their answers.' })}
    </p>
  );
}
