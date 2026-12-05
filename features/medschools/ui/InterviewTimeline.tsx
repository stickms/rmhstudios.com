import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { calendarDate, cycleCalendarPoints } from '../engine/chart-geometry';
import { cycleLabelIsolated } from '../engine/cycle';
import { formatUtcDay, overlaySource } from '../engine/public-read';
import { WRAP_UP_MAX_CYCLES, WRAP_UP_MIN_TOTAL, WRAP_UP_SHARES, sharePoints, typicalCrossing } from '../engine/wrap-up';
import type { MedSchoolDetailDto, MedSourceId } from '../medschools.contract';
import { historyQuery } from '../medschools.queries';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { CycleOverlay } from './charts/CycleOverlay';
import { useChartLabels } from './chartLabels';
import { useMedLabels } from './labels';
import type { SchoolSearch } from './school-search';
import { ChartSkeleton, SkeletonSwap } from './skeletons';
import { useSourcePref } from './useSourcePref';

/**
 * When this school tends to wrap up its interview invites, from its earlier cycles: one line per finished cycle, the
 * share (0 to 100%) of that cycle's own invites reported by each date, from ONE source (never cross-source), with the
 * typical date half and 90% were out under the chart. The cycle in progress is left out (it has no end to measure
 * against) and so is a cycle with too few reports to say anything about timing. Nothing is drawn when no earlier cycle
 * qualifies.
 */
export function InterviewTimeline({
  slug,
  detail,
  search,
}: {
  slug: string;
  detail: MedSchoolDetailDto;
  search: SchoolSearch;
}) {
  const { t } = useTranslation('medschools');
  const { locale } = useLocaleFormat();
  const { sourceName } = useMedLabels();
  const chartLabels = useChartLabels();
  const pref = useSourcePref();
  const query = useQuery(historyQuery(slug, { program: search.program, type: 'INTERVIEW' }));

  if (query.isError) return null;
  // The same `SkeletonSwap` at the root before and after the data lands, so the chart fades in when it replaces the
  // skeleton (M9).
  if (!query.data)
    return (
      <SkeletonSwap ready={false} skeleton={<ChartSkeleton />}>
        {null}
      </SkeletonSwap>
    );

  const cycles = [...query.data.cycles].sort((a, b) => b.cycleYear - a.cycleYear);
  const source: MedSourceId | null = overlaySource(
    cycles.map((c) => ({ cycleYear: c.cycleYear, sources: c.sources.map((s) => s.source) })),
    pref.source,
  );
  if (!source) return null;
  const past = cycles
    .filter((c) => c.cycleYear < detail.cycleYear)
    .flatMap((c) => {
      const s = c.sources.find((x) => x.source === source);
      return s && s.total >= WRAP_UP_MIN_TOTAL
        ? [{ cycleYear: c.cycleYear, dayZeroOn: c.dayZeroOn, points: s.points, total: s.total }]
        : [];
    })
    .slice(0, WRAP_UP_MAX_CYCLES);
  if (past.length === 0) return null;

  const typical = WRAP_UP_SHARES.map((share) => {
    const x = typicalCrossing(
      past.map((c) => sharePoints(cycleCalendarPoints(c.points, c.dayZeroOn, c.cycleYear), c.total)),
      share,
    );
    return { share, date: x === null ? null : formatUtcDay(calendarDate(x), locale) };
  });
  const [half, most] = typical;
  const labels = {
    ...chartLabels(t('interviews-timeline-title', { defaultValue: 'When interview invites go out' })),
    unitCumulative: t('interviews-timeline-unit', { defaultValue: 'Share of the cycle’s reported invites' }),
    summary: ({ lines }: { lines: { name: string }[] }) =>
      t('interviews-timeline-summary', {
        defaultValue: 'Chart of the share of reported interview invites out by date, one line per cycle: {{cycles}}',
        cycles: lines.map((l) => l.name).join('; '),
      }),
  };
  return (
    <SkeletonSwap ready skeleton={<ChartSkeleton />}>
      <div className="medapp-section">
        <CycleOverlay cycles={past} sourceName={sourceName(source)} labels={labels} share />
        {half?.date && most?.date ? (
          <p className="medapp-meta">
            {t('interviews-timeline-typical', {
              defaultValue:
                'In earlier cycles ({{cycles}}), half of the invites were out by {{half}} and 90% by {{most}}.',
              cycles: past.map((c) => cycleLabelIsolated(c.cycleYear)).join(', '),
              half: half.date,
              most: most.date,
            })}
          </p>
        ) : null}
      </div>
    </SkeletonSwap>
  );
}
