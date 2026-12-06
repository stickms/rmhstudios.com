/**
 * RMH Ladder — Insights (sprint 03, feature 18).
 *
 * The member's search as numbers: funnel, response times, weekly activity,
 * breakdowns and quiet applications. Quiet applications are acted on through the
 * same application update the pipeline uses; there is no new write path.
 */
import { useState } from 'react';
import { createFileRoute, redirect } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { ChartColumn } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { InsightsView, type QuietPatch } from '@/components/rmhladder/InsightsView';
import { Button } from '@/components/rmhladder/ui/button';
import { EmptyState } from '@/components/rmhladder/ui/empty-state';
import { useArrival } from '@/components/rmhladder/ui/arrive';
import { Skeleton, SkeletonText } from '@/components/rmhladder/ui/skeleton';
import { Tabs } from '@/components/rmhladder/ui/tabs';
import { Select } from '@/components/rmhladder/ui/select';
import { cn } from '@/lib/utils';
import { getRequestSession } from '@/lib/auth-session.server';
import { api } from '@/lib/contract/client';
import { prisma } from '@/lib/prisma.server';
import { getInsightsApi } from '@/lib/rmhladder/insights.contract';
import type { InsightRange } from '@/lib/rmhladder/insights';
import { doUpdateApplicationSchema } from '@/lib/rmhladder/server-fn-schemas.server';
import { updateApplication, type ActionsPrisma, type ApplicationPatch } from '@/lib/rmhladder/server/actions';
import { noindexHead } from '@/lib/seo';

const actionsPrisma = prisma as unknown as ActionsPrisma;

const requireSignIn = createServerFn({
  method: 'GET',
}).handler(async () => {
  const session = await getRequestSession();
  if (!session?.user)
    throw redirect({
      to: '/login',
      search: {
        callbackURL: '/rmhladder/insights',
      },
    });
  return {
    ok: true as const,
  };
});

/** The pipeline's own application update (`updateApplication`), reached from the quiet list. */
const updateQuietApplication = createServerFn({
  method: 'POST',
})
  .validator((input: unknown) => doUpdateApplicationSchema.parse(input))
  .handler(async ({ data }) => {
    const session = await getRequestSession();
    if (!session?.user)
      throw redirect({
        to: '/login',
        search: {
          callbackURL: '/rmhladder/insights',
        },
      });
    try {
      await updateApplication(actionsPrisma, session.user.id, data.jobId, data.patch as ApplicationPatch);
      return {
        ok: true as const,
      };
    } catch {
      return {
        ok: false as const,
      };
    }
  });

export const Route = createFileRoute('/rmhladder/insights')({
  head: () => noindexHead('Insights | RMH Ladder'),
  loader: () => requireSignIn(),
  component: InsightsPage,
});

function InsightsPage() {
  const { t } = useTranslation('ladder-insights');
  const queryClient = useQueryClient();
  const [range, setRange] = useState<InsightRange>('90d');
  const [quietDays, setQuietDays] = useState<'14' | '21' | '30'>('21');
  const { data, isLoading, isError, isPlaceholderData, refetch } = useQuery({
    queryKey: ['ladder-insights', range, quietDays],
    queryFn: () =>
      api(getInsightsApi, {
        query: {
          range,
          quietDays,
        },
      }),
    // A range tab or the quiet-days Select changes the key. Keeping the last answer on screen (dimmed) keeps the
    // control you just used mounted and focused; dropping back to the first-load placeholder unmounted it.
    placeholderData: keepPreviousData,
  });

  const arrival = useArrival(Boolean(data));

  if (isLoading) {
    return (
      <InsightsPending range={range} quietDays={quietDays} onRangeChange={setRange} onQuietDaysChange={setQuietDays} />
    );
  }

  if (isError || !data) {
    return (
      <EmptyState
        icon={ChartColumn}
        title={t('page.error', {
          defaultValue: 'Insights did not load',
        })}
        description={t('page.errorHint', {
          defaultValue: 'Check your connection and try again.',
        })}
        action={
          <Button type="button" variant="default" onClick={() => void refetch()}>
            {t('page.retry', {
              defaultValue: 'Try again',
            })}
          </Button>
        }
      />
    );
  }

  return (
    <div className={cn(arrival, isPlaceholderData && 'opacity-60')} aria-busy={isPlaceholderData || undefined}>
      <InsightsView
        data={data}
        range={range}
        quietDays={quietDays}
        onRangeChange={setRange}
        onQuietDaysChange={setQuietDays}
        onPatch={async (jobId: string, patch: QuietPatch) => {
          const result = await updateQuietApplication({
            data: {
              jobId,
              patch,
            },
          });
          if (result.ok)
            await queryClient.invalidateQueries({
              queryKey: ['ladder-insights'],
            });
          return result.ok;
        }}
      />
    </div>
  );
}

const RANGES: InsightRange[] = ['90d', '1y', 'all'];
const QUIET_CHOICES = ['14', '21', '30'] as const;
const FUNNEL_STEPS = ['applied', 'responded', 'interviewing', 'final_round', 'offer'] as const;

/**
 * The first load: InsightsView's own page with only the numbers waiting. The intro, the range Tabs and the quiet-days
 * Select are live (they change the query this is waiting on), the six section headings and the funnel's step names are
 * real, and each number, chart and row is a block of its size. It used to be a 192px bar over a 256px box.
 */
function InsightsPending({
  range,
  quietDays,
  onRangeChange,
  onQuietDaysChange,
}: {
  range: InsightRange;
  quietDays: (typeof QUIET_CHOICES)[number];
  onRangeChange: (range: InsightRange) => void;
  onQuietDaysChange: (days: (typeof QUIET_CHOICES)[number]) => void;
}) {
  const { t } = useTranslation('ladder-insights');
  const stepName = (id: (typeof FUNNEL_STEPS)[number]) =>
    id === 'applied'
      ? t('funnel.applied', { defaultValue: 'Applied' })
      : id === 'responded'
        ? t('funnel.responded', { defaultValue: 'Responded' })
        : id === 'interviewing'
          ? t('funnel.interviewing', { defaultValue: 'Interviewing' })
          : id === 'final_round'
            ? t('funnel.finalRound', { defaultValue: 'Final round' })
            : t('funnel.offer', { defaultValue: 'Offer' });
  return (
    // The controls stay live inside, so the status is its own line rather than a live region around them.
    <div className="space-y-10">
      <p role="status" className="sr-only">
        {t('page.loading', {
          defaultValue: 'Loading insights',
        })}
      </p>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="t-body max-w-prose text-site-text-muted">
          {t('page.intro', {
            defaultValue: 'Your search as numbers, from the status changes you have recorded on the pipeline.',
          })}
        </p>
        <Tabs
          tabs={RANGES.map((id) => ({
            id,
            label:
              id === '90d'
                ? t('range.90d', {
                    defaultValue: '90 days',
                  })
                : id === '1y'
                  ? t('range.1y', {
                      defaultValue: '1 year',
                    })
                  : t('range.all', {
                      defaultValue: 'All time',
                    }),
          }))}
          value={range}
          onChange={(id) => onRangeChange(id as InsightRange)}
          aria-label={t('range.label', {
            defaultValue: 'Time range',
          })}
          sheet={false}
        />
      </div>

      <section className="space-y-2">
        <h2 className="t-heading">{t('funnel.title', { defaultValue: 'Funnel' })}</h2>
        <ol aria-hidden>
          {FUNNEL_STEPS.map((id) => (
            <li
              key={id}
              className="flex flex-wrap items-baseline justify-between gap-x-4 border-b border-site-border py-3"
            >
              <div className="t-body">
                {stepName(id)}
                <SkeletonText variant="t-meta" widths={['9rem']} />
              </div>
              <SkeletonText variant="t-heading" widths={['3ch']} />
            </li>
          ))}
        </ol>
      </section>

      <section className="space-y-3">
        <h2 className="t-heading">{t('response.title', { defaultValue: 'Time to first response' })}</h2>
        <dl aria-hidden className="grid grid-cols-2 gap-4 sm:max-w-md">
          <div>
            <dt className="t-label">{t('response.median', { defaultValue: 'Median' })}</dt>
            <dd className="m-0">
              <SkeletonText variant="t-title" widths={['6rem']} />
            </dd>
          </div>
          <div>
            <dt className="t-label">{t('response.p75', { defaultValue: '75th percentile' })}</dt>
            <dd className="m-0">
              <SkeletonText variant="t-title" widths={['6rem']} />
            </dd>
          </div>
        </dl>
        <Skeleton aria-hidden className="h-28 w-full" />
      </section>

      <section className="space-y-4">
        <h2 className="t-heading">{t('weeks.title', { defaultValue: 'Per week' })}</h2>
        <Skeleton aria-hidden className="h-28 w-full" />
        <Skeleton aria-hidden className="h-28 w-full" />
      </section>

      <section className="space-y-4">
        <h2 className="t-heading">{t('breakdown.title', { defaultValue: 'What works' })}</h2>
        <SkeletonText variant="t-body" lines={4} widths={['70%', '55%', '62%', '40%']} lineClassName="py-1" />
      </section>

      <section className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h2 className="t-heading">{t('quiet.title', { defaultValue: 'Quiet applications' })}</h2>
          <Select
            controlSize="sm"
            value={quietDays}
            aria-label={t('quiet.window', {
              defaultValue: 'Quiet after',
            })}
            onChange={(e) => onQuietDaysChange(e.target.value as (typeof QUIET_CHOICES)[number])}
          >
            {QUIET_CHOICES.map((choice) => (
              <option key={choice} value={choice}>
                {t('quiet.choice', {
                  n: Number(choice),
                  count: Number(Number(choice)),
                  defaultValue_one: '{{n}} day without news',
                  defaultValue: '{{n}} days without news',
                })}
              </option>
            ))}
          </Select>
        </div>
        <ul aria-hidden>
          {[0, 1].map((i) => (
            <li key={i} className="border-b border-site-border py-3">
              <SkeletonText variant="t-body" widths={['14rem']} />
              <SkeletonText variant="t-meta" widths={['9rem']} />
            </li>
          ))}
        </ul>
      </section>

      <section className="space-y-2">
        <h2 className="t-heading">{t('outcomes.title', { defaultValue: 'Outcomes' })}</h2>
        <SkeletonText variant="t-body" lines={2} widths={['50%', '35%']} lineClassName="py-1" />
      </section>
    </div>
  );
}
