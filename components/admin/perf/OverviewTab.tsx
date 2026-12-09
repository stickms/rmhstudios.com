import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText, Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { deriveKpis } from '@/lib/perf/derive';
import type { PerfOverview } from '@/lib/perf/admin-types';
import { fmtBytes, fmtInt, fmtMs, fmtNum, fmtPct } from './format';
import { Kpi } from './Kpi';
import { Sparkline } from './Sparkline';

interface SparkCardProps {
  label: string;
  values: number[];
  format: (n: number) => string;
  inkClass: string;
  loading?: boolean;
}

function SparkCard({ label, values, format, inkClass, loading = false }: SparkCardProps) {
  const { t } = useTranslation('f-perf');
  const latest = values.length ? values[values.length - 1] : null;
  // The figure and the trend line replace placeholders the reader saw (M9); the label never moved.
  const arrival = useArrival(!loading);
  if (loading) {
    return (
      <div className="min-w-0 border-t border-site-border py-3">
        <div className="flex items-baseline justify-between gap-2">
          <p className="t-label">{label}</p>
          <SkeletonText variant="t-body" widths={['5ch']} lineClassName="justify-end" className="w-16" />
        </div>
        <Skeleton aria-hidden className="h-9 w-full" />
      </div>
    );
  }
  return (
    <div className="min-w-0 border-t border-site-border py-3">
      <div className="flex items-baseline justify-between gap-2">
        <p className="t-label">{label}</p>
        <p className={cn('t-body font-semibold tabular-nums text-site-text', arrival)}>
          {latest === null ? '—' : format(latest)}
        </p>
      </div>
      <Sparkline
        values={values}
        className={cn(inkClass, arrival)}
        label={t('spark-label', {
          defaultValue_one: '{{label}}, last {{count}} minute, latest {{latest}}',
          defaultValue: '{{label}}, last {{count}} minutes, latest {{latest}}',
          label,
          count: values.length,
          latest: latest === null ? '—' : format(latest),
        })}
      />
    </div>
  );
}

/**
 * `overview` is null while the first payload loads: the tab is still its real self (scope line aside, every section
 * heading and every KPI label draw), and only the numbers, data-derived hints and trend lines are placeholders.
 */
export function OverviewTab({ overview }: { overview: PerfOverview | null }) {
  const { t } = useTranslation('f-perf');
  const k = useMemo(() => (overview ? deriveKpis(overview) : null), [overview]);
  const series = overview?.cluster.timeseries ?? [];
  const recentNote = !k
    ? undefined
    : k.windowMinutes > 0
      ? t('window-recent', {
          defaultValue: 'last {{count}} min',
          count: k.windowMinutes,
        })
      : t('window-boot', {
          defaultValue: 'since boot',
        });

  return (
    <div className="space-y-6">
      {overview ? (
        <p className="t-body text-site-text-muted">
          {t('overview-scope', {
            defaultValue:
              'Web tier: {{count}} worker(s) merged. Percentiles are recomputed from merged histograms, not averaged.',
            count: overview.cluster.processes,
          })}
        </p>
      ) : (
        <SkeletonText variant="t-body" widths={['80%']} />
      )}

      <section className="space-y-3">
        <h2 className="t-heading text-site-text">
          {t('section-traffic', {
            defaultValue: 'Traffic',
          })}
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,9.5rem),1fr))] gap-x-4 sm:gap-x-6">
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-req-min', {
              defaultValue: 'Requests / min',
            })}
            value={fmtInt(k?.reqPerMin.value)}
            hint={t('kpi-req-min-hint', {
              defaultValue: 'last full minute',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-5xx', {
              defaultValue: '5xx rate',
            })}
            value={fmtPct(k?.error5xxPct.value, 2)}
            tone={k?.error5xxPct.tone}
            hint={recentNote}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-4xx', {
              defaultValue: '4xx rate',
            })}
            value={fmtPct(k?.error4xxPct.value, 2)}
            hint={recentNote}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-429', {
              defaultValue: 'Rate-limited (429)',
            })}
            value={fmtInt(k?.rate429.value)}
            hint={t('since-boot', {
              defaultValue: 'since boot',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-p50', {
              defaultValue: 'Latency p50',
            })}
            value={fmtMs(k?.p50.value)}
            hint={recentNote}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-p95', {
              defaultValue: 'Latency p95',
            })}
            value={fmtMs(k?.p95.value)}
            tone={k?.p95.tone}
            hint={recentNote}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-p99', {
              defaultValue: 'Latency p99',
            })}
            value={fmtMs(k?.p99.value)}
            hint={recentNote}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-cache', {
              defaultValue: 'Cache hit ratio',
            })}
            value={fmtPct(k?.cacheHitPct.value)}
            hint={t('kpi-cache-hint', {
              defaultValue: 'L1 + L2 + stale-served',
            })}
          />
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="t-heading text-site-text">
          {t('section-runtime', {
            defaultValue: 'Runtime',
          })}
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,9.5rem),1fr))] gap-x-4 sm:gap-x-6">
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-el-p99', {
              defaultValue: 'Event-loop delay p99',
            })}
            value={fmtMs(k?.eventLoopP99.value)}
            tone={k?.eventLoopP99.tone}
            hint={t('kpi-worst-process', {
              defaultValue: 'worst process',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-elu', {
              defaultValue: 'Event-loop utilization',
            })}
            value={fmtNum(k?.elu.value, 2)}
            tone={k?.elu.tone}
            hint={t('kpi-worst-process', {
              defaultValue: 'worst process',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-cpu', {
              defaultValue: 'CPU',
            })}
            value={fmtPct(k?.cpu.value, 0)}
            tone={k?.cpu.tone}
            hint={
              !k
                ? undefined
                : k.cpu.cores
                ? t('kpi-cpu-quota', {
                    defaultValue: 'of {{cores}} core quota',
                    cores: fmtNum(k.cpu.cores, 2),
                  })
                : t('kpi-cpu-sum', {
                    defaultValue: 'sum across workers',
                  })
            }
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-throttled', {
              defaultValue: 'CPU throttled',
            })}
            value={fmtPct(k?.throttled.value)}
            tone={k?.throttled.tone}
            hint={t('kpi-throttled-hint', {
              defaultValue: 'cgroup periods, last minute',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-rss', {
              defaultValue: 'Memory (RSS)',
            })}
            value={fmtBytes(k?.rss.value)}
            hint={t('kpi-rss-hint', {
              defaultValue: 'sum across workers',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-heap', {
              defaultValue: 'Heap used',
            })}
            value={fmtPct(k?.heap.value, 0)}
            tone={k?.heap.tone}
            hint={k ? `${fmtBytes(k.heap.used)} / ${fmtBytes(k.heap.limit)}` : undefined}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-cgroup-mem', {
              defaultValue: 'Container memory',
            })}
            value={fmtPct(k?.cgroupMem.value, 0)}
            tone={k?.cgroupMem.tone}
            hint={
              !k
                ? undefined
                : k.cgroupMem.max === null
                ? t('no-limit', {
                    defaultValue: 'no limit reported',
                  })
                : `${fmtBytes(k.cgroupMem.current)} / ${fmtBytes(k.cgroupMem.max)}`
            }
          />
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="t-heading text-site-text">
          {t('section-database', {
            defaultValue: 'Database',
          })}
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,9.5rem),1fr))] gap-x-4 sm:gap-x-6">
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-pool', {
              defaultValue: 'Pool in use',
            })}
            value={
              !k
                ? undefined
                : k.pool.inUse === null
                ? '—'
                : k.pool.max
                  ? `${fmtInt(k.pool.inUse)} / ${fmtInt(k.pool.max)}`
                  : fmtInt(k.pool.inUse)
            }
            hint={t('kpi-pool-hint', {
              defaultValue: 'summed across workers',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-pool-waiting', {
              defaultValue: 'Pool waiting',
            })}
            value={fmtInt(k?.pool.waiting)}
            tone={k?.pool.tone}
            hint={t('kpi-pool-waiting-hint', {
              defaultValue: 'queries queued for a connection',
            })}
          />
          <Kpi
            loading={!k}
            hintLoading
            label={t('kpi-db-avg', {
              defaultValue: 'Avg query',
            })}
            value={fmtMs(k?.dbAvgMs.value)}
            tone={k?.dbAvgMs.tone}
            hint={recentNote}
          />
        </div>
      </section>

      <section className="space-y-3">
        <h2 className="t-heading text-site-text">
          {t('section-trends', {
            defaultValue: 'Last 60 minutes',
          })}
        </h2>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,12rem),1fr))] gap-x-6">
          <SparkCard
            loading={!overview}
            label={t('spark-requests', {
              defaultValue: 'Requests / min',
            })}
            values={series.map((b) => b.requests)}
            format={fmtInt}
            inkClass="text-site-accent"
          />
          <SparkCard
            loading={!overview}
            label={t('spark-5xx', {
              defaultValue: '5xx / min',
            })}
            values={series.map((b) => b.s5xx)}
            format={fmtInt}
            inkClass="text-site-danger"
          />
          <SparkCard
            loading={!overview}
            label={t('spark-p95', {
              defaultValue: 'Latency p95',
            })}
            values={series.map((b) => b.p95)}
            format={fmtMs}
            inkClass="text-site-accent"
          />
          <SparkCard
            loading={!overview}
            label={t('spark-el', {
              defaultValue: 'Event-loop delay p99',
            })}
            values={series.map((b) => b.eventLoopP99)}
            format={fmtMs}
            inkClass="text-site-warning"
          />
          <SparkCard
            loading={!overview}
            label={t('spark-cpu', {
              defaultValue: 'CPU',
            })}
            values={series.map((b) => b.cpu)}
            format={(n) => fmtPct(n, 0)}
            inkClass="text-site-accent"
          />
          <SparkCard
            loading={!overview}
            label={t('spark-heap', {
              defaultValue: 'Heap used',
            })}
            values={series.map((b) => b.heapUsed)}
            format={fmtBytes}
            inkClass="text-site-accent"
          />
        </div>
      </section>
    </div>
  );
}
