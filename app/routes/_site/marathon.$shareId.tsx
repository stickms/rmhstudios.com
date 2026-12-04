import { useEffect, useState } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { EmptyState } from '@/components/ui/empty-state';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { CalendarX } from 'lucide-react';
import { MarathonSchedule } from '@/components/marathon/MarathonSchedule';
import { toolsApi } from '@/lib/tools/client';
import { noindexHead } from '@/lib/seo';
import { cn } from '@/lib/utils';
import type { MarathonItem } from '@/lib/dunesday/marathon';

export const Route = createFileRoute('/_site/marathon/$shareId')({
  head: () => noindexHead('Shared marathon'),
  component: SharedMarathon,
});

type Shared = { title: string; deadline: string; items: MarathonItem[] };

function SharedMarathon() {
  const { t } = useTranslation('f-tools');
  const { shareId } = Route.useParams();
  const [list, setList] = useState<Shared | null | undefined>(undefined);
  useEffect(() => {
    toolsApi<{ list: Shared }>('GET', `/api/marathon-lists/shared/${encodeURIComponent(shareId)}`)
      .then((d) => setList(d.list))
      .catch(() => setList(null));
  }, [shareId]);
  const arrival = useArrival(list !== undefined);
  return (
    <PageLayout
      title={list?.title ?? t('marathon-heading', { defaultValue: 'Marathon planner' })}
      backTo="/marathon"
      backLabel={t('marathon-back', { defaultValue: 'My lists' })}
    >
      {list === undefined ? (
        // The loaded page's paddings: the intro line, the schedule's summary, then day rows (date heading, two entries).
        <div
          className="space-y-3 px-4 pt-4 pb-12"
          role="status"
          aria-label={t('marathon-loading', { defaultValue: 'Loading the marathon…' })}
        >
          <SkeletonText variant="t-body" widths={['70%']} lineClassName="text-sm" />
          <SkeletonText variant="t-body" widths={['55%']} className="py-3" lineClassName="text-sm" />
          <ol aria-hidden>
            {[0, 1, 2].map((i) => (
              <li key={i} className="rule-row py-3">
                <SkeletonText variant="t-body" widths={['30%']} className="mb-2" lineClassName="text-sm" />
                <div className="space-y-2">
                  <SkeletonText variant="t-body" widths={['60%']} lineClassName="text-sm" />
                  <SkeletonText variant="t-body" widths={['45%']} lineClassName="text-sm" />
                </div>
              </li>
            ))}
          </ol>
        </div>
      ) : list === null ? (
        <EmptyState
          className={arrival}
          icon={CalendarX}
          title={t('marathon-missing', { defaultValue: 'This marathon link is not valid.' })}
        />
      ) : (
        <div className={cn('space-y-3 px-4 pt-4 pb-12', arrival)}>
          <p className="text-sm text-site-text-muted">
            {t('marathon-shared-intro', {
              defaultValue_one: '{{count}} title, to finish by {{date}}. Planned from today.', defaultValue: '{{count}} titles, to finish by {{date}}. Planned from today.',
              count: list.items.length,
              date: list.deadline,
            })}
          </p>
          <MarathonSchedule items={list.items} deadline={list.deadline} />
        </div>
      )}
    </PageLayout>
  );
}
