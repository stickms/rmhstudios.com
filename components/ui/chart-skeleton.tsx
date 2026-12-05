import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * The shared charts before their numbers arrive, at the charts' own geometry so nothing moves when they land.
 *
 * `BarChartSkeleton` is `BarChart` (components/ui/bar-chart.tsx): the 112px (`h-28`) plot on its baseline rule, then
 * the `t-meta` line that labels the first and last bar. `DayHeatmapSkeleton` is `DayHeatmap`
 * (components/ui/day-heatmap.tsx): `weeks` columns of seven square cells, capped at 16px a column, so its box is that
 * grid's aspect ratio. Both are `aria-hidden`: the loading region around them carries the status.
 */
export function BarChartSkeleton() {
  return (
    <div aria-hidden data-slot="bar-chart-skeleton">
      <div className="flex h-28 items-end border-b border-site-border">
        <Skeleton className="h-full w-full rounded-none" />
      </div>
      <div className="mt-1 flex justify-between">
        <SkeletonText variant="t-meta" widths={['3rem']} />
        <SkeletonText variant="t-meta" widths={['3rem']} />
      </div>
    </div>
  );
}

export function DayHeatmapSkeleton({ weeks = 53 }: { weeks?: number }) {
  return (
    <Skeleton aria-hidden className="w-full" style={{ maxWidth: `${weeks * 16}px`, aspectRatio: `${weeks} / 7` }} />
  );
}

/**
 * `LineChart` (components/ui/line-chart.tsx) before its series arrive: the caption row with the real caption (it is the
 * caller's own string, so it is not waiting on anything) and the table toggle's 28px slot (44px on touch), the plot at
 * the chart's 640:260 viewBox, and the reading line under it.
 */
export function LineChartSkeleton({ label }: { label: string }) {
  return (
    <div data-slot="line-chart-skeleton">
      <div className="flex items-center justify-between gap-3">
        <p className="t-label">{label}</p>
        <Skeleton aria-hidden className="h-7 w-24 pointer-coarse:h-11" />
      </div>
      <Skeleton aria-hidden className="mt-2 aspect-[640/260] w-full" />
      <p aria-hidden className="t-meta mt-1 min-h-[1.2em]" />
    </div>
  );
}
