import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Coins, Users, Sparkles } from 'lucide-react';
import { studioOverviewQuery } from '@/lib/creator/earnings.queries';
import { Cells, Section } from '@/components/ui/rules';
import { Spinner } from '@/components/ui/spinner';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useSession } from '@/components/Providers';
import { useArrival } from '@/components/ui/arrive';
import { cn, relativeTimeShort } from '@/lib/utils';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { TierEditor } from '@/components/creator/TierEditor';
import type { StudioOverview } from '@/lib/creator/studio.server';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

import { Handle } from '@/components/ui/handle';
/**
 * StudioDashboard — the monetization dashboard that used to live at the
 * standalone `/creator-studio` ("Studio") route, now merged into the `/create`
 * Earnings tab. Fetches the caller's overview client-side, then
 * renders the headline stats, earnings-by-source breakdown, recent tips, and
 * (below) the membership tier editor.
 */
export function StudioDashboard() {
  const { data, isPending: loading } = useQuery(studioOverviewQuery());
  const { data: session, isPending: sessionPending } = useSession();
  const overview = data?.overview ?? null;
  const arrival = useArrival(!loading);

  // A signed-out visitor never gets a dashboard, so nothing is held for them; a member sees the dashboard's own shape
  // (it used to be a ~100px spinner, then a page several times taller).
  if (!sessionPending && !session) return null;
  if (loading) return <StudioDashboardSkeleton />;

  // Signed-out / unavailable: hide the dashboard rather than spin forever. The
  // redemption form (EarningsTab) rendered below still shows its own state, and
  // the /create route (unlike the old /creator-studio page) isn't auth-gated.
  if (!overview) return null;

  return (
    <div className={cn('space-y-[var(--site-section-gap)]', arrival)}>
      <OverviewSection overview={overview} />
      <div className="max-w-2xl">
        <TierEditor initialTiers={overview?.tiers ?? []} />
      </div>
    </div>
  );
}

/** The dashboard before the overview lands: every label and heading real, the figures and month bars as placeholders. */
function StudioDashboardSkeleton() {
  const { t } = useTranslation('site');
  const tile = (label: string) => (
    <li>
      <div className="text-xs font-medium text-site-text-muted">{label}</div>
      <div className="flex h-8 items-center">
        <Skeleton className="h-6 w-16" />
      </div>
    </li>
  );
  return (
    <div className="space-y-[var(--site-section-gap)]" aria-busy="true">
      <p role="status" className="sr-only">
        {t('studio-loading', { defaultValue: 'Loading your earnings…' })}
      </p>
      <Cells columns={4} className="mt-4">
        {tile(t('supporters', { defaultValue: 'Supporters' }))}
        {tile(t('redeemable', { defaultValue: 'Redeemable' }))}
        {tile(t('lifetime-earned', { defaultValue: 'Lifetime earned' }))}
        {tile(t('coin-balance', { defaultValue: 'Coin balance' }))}
      </Cells>
      <Section className="space-y-4">
        <div className="flex items-baseline justify-between gap-2">
          <h2 className="site-section-label">{t('earnings-by-source', { defaultValue: 'Earnings by source' })}</h2>
          <span className="text-xs font-medium text-site-text-muted">
            {t('last-6-months', { defaultValue: 'Last 6 months' })}
          </span>
        </div>
        <Cells columns={3}>
          {[t('tips', { defaultValue: 'Tips' }), t('memberships', { defaultValue: 'Memberships' }), t('sales', { defaultValue: 'Sales' })].map(
            (label) => (
              <li key={label}>
                <div className="text-xs text-site-text-muted">{label}</div>
                <div className="mt-1 flex h-7 items-center">
                  <Skeleton className="h-5 w-14" />
                </div>
              </li>
            ),
          )}
        </Cells>
        <div aria-hidden className="space-y-2 pt-1">
          {[0, 1, 2, 3, 4, 5].map((i) => (
            <div key={i} className="flex h-4 items-center gap-3">
              <Skeleton className="h-3 w-9 shrink-0" />
              <Skeleton className="h-3 flex-1 rounded-full" />
              <Skeleton className="h-3 w-14 shrink-0" />
            </div>
          ))}
        </div>
      </Section>
      <div className="space-y-3">
        <h2 className="site-section-label">{t('recent-tips', { defaultValue: 'Recent tips' })}</h2>
        <SkeletonText variant="t-body" widths={['16rem']} />
      </div>
    </div>
  );
}

function StatTile({
  label,
  value,
  icon: Icon,
  'data-last-row': dataLastRow,
}: {
  label: string;
  value: number;
  icon?: typeof Coins;
  /** Set by `Cells` on the last row of a grid. */
  'data-last-row'?: string;
}) { const fmt = useLocaleFormat(); 
  return (
    <li data-last-row={dataLastRow}>
      <div className="text-xs font-medium text-site-text-muted">{label}</div>
      <div className="flex items-center gap-2 text-2xl font-semibold tabular-nums">
        {Icon ? <Icon className="size-5 text-site-warning" aria-hidden /> : null}
        {fmt.number(value)}
      </div>
    </li>
  );
}

function OverviewSection({ overview }: { overview: StudioOverview | null }) { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('site');

  if (!overview) {
    return (
      <div className="flex justify-center py-20">
        <Spinner />
      </div>
    );
  }

  const { earnings, bySource, monthly, supporterCount, recentTips } = overview;
  const windowTotal = bySource.tips + bySource.memberships + bySource.sales;
  const maxMonth = Math.max(1, ...monthly.map((m) => m.total));

  const sources: { key: keyof typeof bySource; label: string; bar: string }[] = [
    { key: 'tips', label: t('tips', { defaultValue: 'Tips' }), bar: 'bg-site-accent' },
    {
      key: 'memberships',
      label: t('memberships', { defaultValue: 'Memberships' }),
      bar: 'bg-site-success',
    },
    { key: 'sales', label: t('sales', { defaultValue: 'Sales' }), bar: 'bg-site-warning' },
  ];

  return (
    <div className="space-y-[var(--site-section-gap)]">
      {/* Headline stats */}
      <Cells columns={4} className="mt-4">
        <StatTile
          label={t('supporters', { defaultValue: 'Supporters' })}
          value={supporterCount}
          icon={Users}
        />
        <StatTile
          label={t('redeemable', { defaultValue: 'Redeemable' })}
          value={earnings.redeemable}
          icon={Coins}
        />
        <StatTile
          label={t('lifetime-earned', { defaultValue: 'Lifetime earned' })}
          value={earnings.lifetimeEarned}
          icon={Sparkles}
        />
        <StatTile
          label={t('coin-balance', { defaultValue: 'Coin balance' })}
          value={earnings.spendable}
          icon={Coins}
        />
      </Cells>

      {/* Per-source split (window) */}
      <Section className="space-y-4">
        <div className="flex items-baseline justify-between gap-2">
          <h2 className="site-section-label">
            {t('earnings-by-source', { defaultValue: 'Earnings by source' })}
          </h2>
          <span className="text-xs font-medium text-site-text-muted">
            {t('last-6-months', { defaultValue: 'Last 6 months' })}
          </span>
        </div>

        <Cells columns={3}>
          {sources.map(({ key, label, bar }) => (
            <li key={key}>
              <div className="flex items-center gap-1.5 text-xs text-site-text-muted">
                <span className={`inline-block size-2.5 rounded-full ${bar}`} aria-hidden />
                {label}
              </div>
              <div className="mt-1 text-xl font-semibold tabular-nums text-site-text">
                {fmt.number(bySource[key])}
              </div>
            </li>
          ))}
        </Cells>

        {/* Monthly breakdown as segmented bars */}
        {windowTotal > 0 ? (
          <div className="space-y-2 pt-1">
            {monthly.map((m) => {
              const [y, mo] = m.month.split('-');
              const monthLabel = fmt.dateTime(new Date(Date.UTC(Number(y), Number(mo) - 1, 1)), {
                  month: 'short',
                });
              return (
                <div key={m.month} className="flex items-center gap-3">
                  <span className="w-9 shrink-0 text-xs text-site-text-muted tabular-nums">
                    {monthLabel}
                  </span>
                  <div className="flex h-3 flex-1 overflow-hidden rounded-full bg-site-surface">
                    <div
                      className="flex h-full"
                      style={{ width: `${(m.total / maxMonth) * 100}%` }}
                    >
                      {sources.map(({ key, bar }) =>
                        m[key] > 0 ? (
                          <div
                            key={key}
                            className={bar}
                            style={{ width: `${m.total > 0 ? (m[key] / m.total) * 100 : 0}%` }}
                          />
                        ) : null,
                      )}
                    </div>
                  </div>
                  <span className="w-14 shrink-0 text-end text-xs tabular-nums text-site-text-muted">
                    {fmt.number(m.total)}
                  </span>
                </div>
              );
            })}
          </div>
        ) : (
          <p className="text-sm text-site-text-muted">
            {t('no-earnings-window', { defaultValue: 'No earnings in this window yet.' })}
          </p>
        )}
      </Section>

      {/* Recent tips */}
      <div className="space-y-3">
        <h2 className="site-section-label">{t('recent-tips', { defaultValue: 'Recent tips' })}</h2>
        {recentTips.length === 0 ? (
          <p className="text-sm text-site-text-muted">
            {t('no-tips-yet', {
              defaultValue: 'No tips yet — supporters who tip will show up here.',
            })}
          </p>
        ) : (
          <div>
            {recentTips.map((tip) => (
              <div
                key={tip.id}
                className="rule-row flex items-center justify-between gap-3 py-3"
              >
                <div className="min-w-0">
                  <span className="text-sm font-medium text-site-text">
                    {tip.sender?.name ?? t('someone', { defaultValue: 'Someone' })}
                  </span>
                  {tip.sender?.handle ? (
                    <span className="text-xs font-medium text-site-text-muted"> <Handle handle={tip.sender.handle} /></span>
                  ) : null}
                  {tip.note ? (
                    <p className="truncate text-xs text-site-text-muted">{tip.note}</p>
                  ) : null}
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <span className="flex items-center gap-1 text-sm font-semibold tabular-nums text-site-text">
                    <Coins className="size-4 text-site-warning" aria-hidden />
                    {fmt.number(tip.amount)}
                  </span>
                  <span className="text-xs font-medium text-site-text-muted"><RelativeTime date={tip.createdAt} format={relativeTimeShort} /></span>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
