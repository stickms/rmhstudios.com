import { createFileRoute } from '@tanstack/react-router';
import { PageLayout } from '@/components/feed/PageLayout';
import { useQuery } from '@tanstack/react-query';
import { Users, FileText, Flag, Coins, BarChart3 } from 'lucide-react';
import { EmptyState } from '@/components/ui/empty-state';
import { AdminBody } from '@/components/admin/AdminBody';
import { StatGrid, StatTile } from '@/components/admin/StatTile';
import { AdminSection } from '@/components/admin/AdminRows';
import { useTranslation } from 'react-i18next';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { adminAnalyticsQuery } from '@/lib/admin/admin-ops.queries';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/_site/admin/analytics')({
  head: () => ({ meta: [{ title: 'Analytics | RMH Studios' }] }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, adminAnalyticsQuery()),
  component: AnalyticsPage,
});

function AnalyticsPage() {
  const { t } = useTranslation('admin');
  const { data = null, isPending: loading } = useQuery(adminAnalyticsQuery());
  const arrival = useArrival(!loading);

  const maxCount = data ? Math.max(1, ...data.postsPerDay.map((d) => d.count)) : 1;

  return (
    <PageLayout title={t('analytics', { defaultValue: 'Analytics' })} wide backTo="/admin">
      <AdminBody>
        {loading ? (
          <p role="status" className="sr-only">
            {t('analytics-loading', { defaultValue: 'Loading analytics' })}
          </p>
        ) : null}
        {!loading && !data ? (
          <EmptyState
            className={arrival}
            icon={BarChart3}
            title={t('analytics-load-error', { defaultValue: 'Could not load analytics.' })}
          />
        ) : (
          <>
            <StatGrid>
              <StatTile
                icon={Users}
                label={t('stat-users', { defaultValue: 'Users' })}
                loading={!data}
                value={data?.users.total}
                hintLoading
                hint={
                  data
                    ? t('stat-new-this-week', {
                        count: data.users.new7,
                        defaultValue: '+{{count}} this week',
                      })
                    : undefined
                }
              />
              <StatTile
                icon={Users}
                label={t('stat-active-7d', { defaultValue: 'Active (7d)' })}
                loading={!data}
                value={data?.users.active7}
                hint={t('stat-posted-recently', { defaultValue: 'posted recently' })}
              />
              <StatTile
                icon={FileText}
                label={t('stat-posts', { defaultValue: 'Posts' })}
                loading={!data}
                value={data?.content.posts}
                hintLoading
                hint={
                  data
                    ? t('stat-new-this-week', {
                        count: data.content.posts7,
                        defaultValue: '+{{count}} this week',
                      })
                    : undefined
                }
              />
              <StatTile
                icon={FileText}
                label={t('stat-comments', { defaultValue: 'Comments' })}
                loading={!data}
                value={data?.content.comments}
              />
              <StatTile
                icon={FileText}
                label={t('stat-builds', { defaultValue: 'Builds' })}
                loading={!data}
                value={data?.content.builds}
              />
              <StatTile
                icon={Users}
                label={t('stat-new-30d', { defaultValue: 'New (30d)' })}
                loading={!data}
                value={data?.users.new30}
              />
              <StatTile
                icon={Flag}
                label={t('stat-open-reports', { defaultValue: 'Open reports' })}
                loading={!data}
                value={data?.moderation.pendingReports}
              />
              <StatTile
                icon={Coins}
                label={t('stat-coins-in-circulation', { defaultValue: 'Coins in circulation' })}
                loading={!data}
                value={data?.economy.coinsInCirculation}
              />
            </StatGrid>

            <AdminSection
              title={t('posts-per-day-14d', { defaultValue: 'Posts per day (14 days)' })}
            >
              <div className={cn('flex h-40 items-end gap-1 border-b border-site-border', arrival)}>
                {(data?.postsPerDay ?? []).map((d) => (
                  <div
                    key={d.day}
                    className="flex h-full flex-1 flex-col justify-end"
                    title={`${d.day}: ${d.count}`}
                  >
                    <div
                      className="w-full bg-site-accent"
                      style={{
                        height: `${(d.count / maxCount) * 100}%`,
                        minHeight: d.count > 0 ? 2 : 0,
                      }}
                    />
                  </div>
                ))}
              </div>
              {data ? (
                <div className="t-meta flex justify-between">
                  <span>{data.postsPerDay[0]?.day.slice(5)}</span>
                  <span>{data.postsPerDay[data.postsPerDay.length - 1]?.day.slice(5)}</span>
                </div>
              ) : (
                <div aria-hidden className="flex justify-between">
                  <SkeletonText variant="t-meta" widths={['5ch']} />
                  <SkeletonText variant="t-meta" widths={['5ch']} />
                </div>
              )}
            </AdminSection>
          </>
        )}
      </AdminBody>
    </PageLayout>
  );
}
