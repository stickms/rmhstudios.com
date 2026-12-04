import { useTranslation } from 'react-i18next';
import { EmptyState } from '@/components/ui/empty-state';
import { SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { useInsight } from './api';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

interface RouteViews {
  trackingSince: string | null;
  routes: {
    route: string;
    views: number;
    known: boolean;
  }[];
}

const DEAD_AT = 5;

export function DeadRoutesTab() {
  const { t } = useTranslation('f-ops');
  const { data, loading, failed } = useInsight<RouteViews>('/api/admin/insights/routes');
  const arrival = useArrival(!loading);
  const intro = t('dead-intro', {
    defaultValue:
      'Hard page loads per top-level route over the last 90 days, from real-user monitoring. In-app navigations are not counted, so treat this as a floor.',
  });
  const rest = (
    <h2 className="t-heading text-site-text">
      {t('dead-rest', {
        defaultValue: 'Everything else',
      })}
    </h2>
  );

  // The intro and both headings are chrome: they draw from the first frame. Only the counts and rows wait.
  if (loading) {
    return (
      <section className="space-y-3">
        <p className="t-body text-site-text-muted">{intro}</p>
        <p role="status" className="sr-only">
          {t('dead-loading', { defaultValue: 'Loading route views' })}
        </p>
        <SkeletonText variant="t-heading" widths={['18rem']} />
        <RouteRowsSkeleton rows={4} />
        {rest}
        <RouteRowsSkeleton rows={8} />
      </section>
    );
  }
  if (failed || !data) {
    return (
      <section className="space-y-3">
        <p className="t-body text-site-text-muted">{intro}</p>
        <EmptyState
          className={arrival}
          title={t('dead-failed', {
            defaultValue: 'Could not load route views.',
          })}
        />
      </section>
    );
  }
  const dead = data.routes.filter((r) => r.known && r.views <= DEAD_AT);
  const live = data.routes.filter((r) => !dead.includes(r));
  return (
    <section className="space-y-3">
      <p className="t-body text-site-text-muted">
        {intro}{' '}
        <span className={arrival}>
          {data.trackingSince
            ? t('dead-since', {
                defaultValue: 'Counting since {{date}}.',
                date: data.trackingSince,
              })
            : t('dead-nodata', {
                defaultValue: 'No views recorded yet.',
              })}
        </span>
      </p>
      <h2 className="t-heading text-site-text">
        {t('dead-flagged', {
          defaultValue: 'Candidates for consolidation ({{count}})',
          count: dead.length,
        })}
      </h2>
      <div className={arrival}>
        <RouteTable rows={dead} />
      </div>
      {rest}
      <div className={arrival}>
        <RouteTable rows={[...live].reverse()} />
      </div>
    </section>
  );
}

/** `RouteTable`'s rows before they arrive: its rules, its `py-3` and a route beside a count. */
function RouteRowsSkeleton({ rows }: { rows: number }) {
  return (
    <ul aria-hidden className="divide-y divide-site-border">
      {Array.from({ length: rows }, (_, i) => (
        <li key={i} className="flex items-center justify-between gap-4 py-3">
          <SkeletonText variant="t-body" widths={[i % 2 ? '9rem' : '12rem']} />
          <SkeletonText variant="t-body" widths={['3ch']} />
        </li>
      ))}
    </ul>
  );
}

function RouteTable({
  rows,
}: {
  rows: {
    route: string;
    views: number;
  }[];
}) {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('f-ops');
  if (rows.length === 0)
    return (
      <p className="t-body text-site-text-muted">
        {t('dead-none', {
          defaultValue: 'Nothing here.',
        })}
      </p>
    );
  return (
    <ul className="divide-y divide-site-border rounded-site">
      {rows.map((r) => (
        <li key={r.route} className="flex items-center justify-between py-3 t-body">
          <span className="font-mono text-site-text">{r.route}</span>
          <span className="text-site-text-muted">{fmt.number(r.views)}</span>
        </li>
      ))}
    </ul>
  );
}
