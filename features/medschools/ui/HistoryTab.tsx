import type { ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { CHARTED_TYPES, PRIMARY_ORDER, overlaySource } from '../engine/public-read';
import { historyQuery } from '../medschools.queries';
import type { MedChartedTypeId, MedSchoolDetailDto, MedSourceId } from '../medschools.contract';
import { CycleOverlay } from './charts/CycleOverlay';
import { useChartLabels } from './chartLabels';
import { useMedLabels } from './labels';
import { MedEmpty } from './MedEmpty';
import { OptionGroup } from './OptionGroup';
import type { SchoolSearch, SetSchoolSearch } from './school-search';
import { ArrivalsSection } from './ArrivalsSection';
import { ChartSkeleton, SkeletonSwap } from './skeletons';
import { SourceLinks } from './SourceLinks';
import { useSourcePref } from './useSourcePref';

/** History: one source's cumulative line per cycle, newest first (D4: never cross-source). */
export function HistoryTab({
  slug,
  detail,
  search,
  setSearch,
  programControl,
}: {
  slug: string;
  detail: MedSchoolDetailDto;
  search: SchoolSearch;
  setSearch: SetSchoolSearch;
  /** The school page's program toggles: one controls row with the category and source groups. */
  programControl: ReactNode;
}) {
  const { t } = useTranslation('medschools');
  const { eventLabel, sourceName } = useMedLabels();
  const chartLabels = useChartLabels();
  const type = search.type as MedChartedTypeId;
  const query = useQuery(historyQuery(slug, { program: search.program, type }));
  const pref = useSourcePref();

  if (query.isError) {
    return (
      <MedEmpty
        title={t('school-history-failed', { defaultValue: 'Could not load the history.' })}
        onRetry={() => void query.refetch()}
      />
    );
  }

  const cycles = [...(query.data?.cycles ?? [])].sort((a, b) => b.cycleYear - a.cycleYear);
  const present = new Set<MedSourceId>(cycles.flatMap((c) => c.sources.map((s) => s.source)));
  const options = PRIMARY_ORDER.filter((s) => present.has(s));
  // The header's CycleTrack / Admit.org choice leads the automatic pick; the picker below (the URL's `source`) wins.
  const auto = overlaySource(
    cycles.map((c) => ({ cycleYear: c.cycleYear, sources: c.sources.map((s) => s.source) })),
    pref.source,
  );
  const chosen: MedSourceId | null = search.source && present.has(search.source) ? search.source : auto;
  const lines = chosen
    ? cycles.flatMap((c) => {
        const s = c.sources.find((x) => x.source === chosen);
        return s
          ? [{ cycleYear: c.cycleYear, dayZeroOn: c.dayZeroOn, points: s.points, estimated: c.dayZeroEstimated }]
          : [];
      })
    : [];
  const sharedLinks = detail.links.filter((l) => l.cycleYear === null);

  // The controls are chrome: the program and category choices need no data, so they are drawn (and work) while the
  // history loads; only the chart and its notes wait. They used to be inside the skeleton swap and arrived with it.
  return (
    <div className="medapp-tab">
      <div className="medapp-controls">
          {programControl}
          <OptionGroup
            label={t('school-type-label', { defaultValue: 'Category' })}
            value={type}
            options={CHARTED_TYPES.map((ty) => ({
              value: ty as MedChartedTypeId,
              label: eventLabel(ty as MedChartedTypeId),
            }))}
            onChange={(next) => setSearch({ type: next })}
          />
          {options.length > 1 && chosen ? (
            <OptionGroup
              label={t('school-source-label', { defaultValue: 'Source' })}
              value={chosen}
              options={options.map((s) => ({ value: s, label: sourceName(s) }))}
              onChange={(source) => setSearch({ source })}
            />
          ) : null}
      </div>
      <SkeletonSwap
        ready={!!query.data}
        stale={query.isPlaceholderData}
        skeleton={<ChartSkeleton />}
        label={t('school-history-loading', { defaultValue: 'Loading the history…' })}
      >
        <div className="medapp-tab">
        {lines.length === 0 || !chosen ? (
          <MedEmpty title={t('school-history-empty', { defaultValue: 'No earlier cycles have data yet.' })} />
        ) : (
          <>
            <CycleOverlay
              cycles={lines.slice(0, 4)}
              sourceName={sourceName(chosen)}
              labels={chartLabels(
                t('school-history-title', {
                  defaultValue: '{{type}} by cycle',
                  type: eventLabel(type),
                }),
              )}
            />
            <div>
              {lines.some((l) => l.estimated) ? (
                <p className="medapp-meta">
                  {t('school-history-estimated', {
                    defaultValue: '{{year}}: cycle start estimated as June 1.',
                    year: lines
                      .filter((l) => l.estimated)
                      .map((l) => String(l.cycleYear))
                      .join(', '),
                  })}
                </p>
              ) : null}
              {lines.map((l) => (
                <SourceLinks key={l.cycleYear} links={detail.links.filter((k) => k.cycleYear === l.cycleYear)} />
              ))}
              <SourceLinks links={sharedLinks} />
            </div>
          </>
        )}
        <ArrivalsSection slug={slug} type={type} program={search.program} />
        </div>
      </SkeletonSwap>
    </div>
  );
}
