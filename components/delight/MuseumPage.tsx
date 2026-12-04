import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { Landmark } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { fetchJson } from '@/lib/http';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

interface Era {
  id: string;
  eraDate: string;
  title: string;
  body: string;
  imageUrl: string | null;
}

/** Z3 — /museum: the site's eras, newest first. */
export function MuseumPage() {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('f-delight');
  const q = useQuery({
    queryKey: ['delight', 'museum'],
    queryFn: () =>
      fetchJson<{
        eras: Era[];
      }>('/api/museum'),
    staleTime: 5 * 60_000,
  });
  const arrival = useArrival(!q.isPending);
  return (
    <PageLayout
      title={t('museum-title', {
        defaultValue: 'Site museum',
      })}
      description={t('museum-desc', {
        defaultValue: 'How the site has looked and grown, era by era.',
      })}
    >
      <div className="pt-4 pb-12">
        {q.isPending ? (
          // Three eras on the timeline's rail: date label, title, a screenshot's frame and the body's lines.
          <ol aria-hidden className="max-w-2xl border-s border-site-border ps-4">
            {[0, 1, 2].map((i) => (
              <li key={i} className="rule-row space-y-3 py-3">
                <Skeleton className="h-3 w-24" />
                <div className="flex h-7 items-center">
                  <Skeleton className={i % 2 ? 'h-4 w-40' : 'h-4 w-56'} />
                </div>
                <Skeleton className="aspect-video w-full rounded-site" />
                <SkeletonText variant="t-body" lines={2} widths={['100%', '70%']} />
              </li>
            ))}
          </ol>
        ) : !q.data?.eras.length ? (
          <EmptyState
            className={arrival}
            icon={Landmark}
            title={t('museum-empty', {
              defaultValue: 'The museum is still being curated',
            })}
          />
        ) : (
          <ol className={cn('max-w-2xl border-s border-site-border ps-4', arrival)}>
            {q.data.eras.map((e) => (
              <li key={e.id} className="rule-row space-y-3 py-3">
                <time className="site-section-label" dateTime={e.eraDate}>
                  {fmt.date(new Date(`${e.eraDate}T00:00:00Z`), {
                    year: 'numeric',
                    month: 'long',
                    timeZone: 'UTC',
                  })}
                </time>
                <h2 className="text-lg font-semibold text-site-text">{e.title}</h2>
                {e.imageUrl && (
                  <img
                    src={e.imageUrl}
                    alt={t('museum-shot', {
                      defaultValue: 'Screenshot: {{title}}',
                      title: e.title,
                    })}
                    loading="lazy"
                    className="w-full rounded-site"
                  />
                )}
                <p className="whitespace-pre-line text-sm leading-relaxed text-site-text-muted">{e.body}</p>
              </li>
            ))}
          </ol>
        )}
      </div>
    </PageLayout>
  );
}
