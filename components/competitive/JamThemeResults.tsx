import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { jamThemeVoteQuery } from '@/lib/competitive/jam-themes.queries';
import { cn } from '@/lib/utils';

/** After the start: the shortlist with each candidate's vote count, the winner marked in words ("Chosen"). */
export function JamThemeResults({ slug }: { slug: string }) {
  const { t } = useTranslation('jam-themes');
  const { data, isError } = useQuery(jamThemeVoteQuery(slug));
  const view = data?.view;
  const arrival = useArrival(view !== undefined);

  if (isError) return null;
  if (!view) return <JamSectionPending title={t('results-title', { defaultValue: 'The theme vote' })} rows={3} />;
  if (!view.enabled || view.phase !== 'closed' || view.candidates.length === 0) return null;

  return (
    <section className={cn('space-y-2', arrival)} aria-labelledby="jam-theme-results-title">
      <h2 id="jam-theme-results-title" className="t-heading">
        {t('results-title', {
          defaultValue: 'The theme vote',
        })}
      </h2>
      <ul>
        {view.candidates.map((c) => (
          <li key={c.id} className="flex items-baseline gap-3 border-b border-site-border py-2">
            <span className={cn('t-body min-w-0 flex-1', c.id === view.winnerId && 'font-semibold')}>{c.text}</span>
            {c.id === view.winnerId && (
              <span className="t-label">
                {t('results-chosen', {
                  defaultValue: 'Chosen',
                })}
              </span>
            )}
            <span className="t-meta">
              {t('results-votes', {
                defaultValue: 'Votes: {{n}}',
                n: c.votes ?? 0,
              })}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

/**
 * A jam theme section while its view loads: the section's real heading, a meta line, then rows on rules (`py-2`) the
 * height of the shortlist's rows. The filled rounded block that stood here was neither the height nor the shape.
 */
export function JamSectionPending({ title, rows, meta = true }: { title: string; rows: number; meta?: boolean }) {
  const { t } = useTranslation('c-ui');
  return (
    <section className="space-y-2" aria-busy="true" aria-label={title}>
      <h2 className="t-heading">{title}</h2>
      {meta ? <SkeletonText variant="t-meta" widths={['48%']} /> : null}
      <ul aria-hidden>
        {Array.from({ length: rows }, (_, i) => (
          <li key={i} className="flex min-h-9 items-center border-b border-site-border py-2 pointer-coarse:min-h-11">
            <SkeletonText variant="t-body" widths={[i % 2 ? '34%' : '46%']} className="flex-1" />
          </li>
        ))}
      </ul>
      <span role="status" className="sr-only">
        {t('loading', { defaultValue: 'Loading…' })}
      </span>
    </section>
  );
}
