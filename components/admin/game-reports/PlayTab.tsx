import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { VersionFilter } from './VersionFilter';
import { useInsight } from '@/components/admin/insights/api';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { useArrival } from '@/components/ui/arrive';
import { EmptyState } from '@/components/ui/empty-state';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { GamePlayStats } from '@/lib/game-reports/game-reports.contract';
import { cn } from '@/lib/utils';

export function PlayTab() {
  const { t } = useTranslation('f-ops');
  const fmt = useLocaleFormat();
  const [version, setVersion] = useState('');
  const url = version
    ? `/api/admin/game-reports/play?version=${version}`
    : '/api/admin/game-reports/play';
  const { data, loading, failed } = useInsight<GamePlayStats>(url);
  const arrival = useArrival(!loading);

  if (loading) {
    return (
      <AdminRowsSkeleton
        label={t('gr-play-loading', { defaultValue: 'Loading statistics' })}
        rows={6}
        lines={['t-body']}
        widths={['70%']}
        rowClassName="border-b border-site-border py-3"
      />
    );
  }
  if (failed || !data) {
    return (
      <EmptyState
        description={t('gr-play-failed', { defaultValue: 'Could not load the statistics.' })}
      />
    );
  }
  if (data.versions.length === 0) {
    return (
      <EmptyState
        className={arrival}
        description={t('gr-no-play', { defaultValue: 'No sessions reported yet.' })}
      />
    );
  }
  const most = Math.max(1, ...data.steps.map((s) => s.finished));
  const n = (value: number) => fmt.number(Math.round(value));
  return (
    <div className={cn('space-y-[var(--site-section-gap)]', arrival)}>
      <Table
        caption={t('gr-by-version', { defaultValue: 'Sessions by version' })}
        heads={[
          t('gr-version', { defaultValue: 'Version' }),
          t('gr-sessions', { defaultValue: 'Sessions' }),
          t('gr-minutes', { defaultValue: 'Minutes' }),
        ]}
        rows={data.versions.map((v) => [v.version, n(v.sessions), n(v.minutes)])}
      />
      <VersionFilter
        value={version}
        versions={data.versions.map((v) => v.version)}
        onChange={setVersion}
      />
      <Table
        caption={t('gr-by-preset', { defaultValue: 'Speed by preset' })}
        heads={[
          t('gr-preset', { defaultValue: 'Preset' }),
          t('gr-sessions', { defaultValue: 'Sessions' }),
          t('gr-fps', { defaultValue: 'Average fps' }),
          t('gr-slow', { defaultValue: 'Slowest 1%' }),
          t('gr-crew', { defaultValue: 'Players' }),
          t('gr-planet', { defaultValue: 'Garden' }),
        ]}
        rows={data.presets.map((p) => [
          p.preset || '-',
          n(p.sessions),
          n(p.fps),
          n(p.slow),
          fmt.number(Math.round(p.crew * 10) / 10),
          fmt.number(Math.round(p.planet * 10) / 10),
        ])}
      />
      <Table
        caption={t('gr-funnel', { defaultValue: 'The guide' })}
        heads={[
          t('gr-step', { defaultValue: 'Step' }),
          t('gr-finished', { defaultValue: 'Finished' }),
          t('gr-median', { defaultValue: 'Median playing time, minutes' }),
        ]}
        rows={data.steps.map((s) => [
          <span key="step" className="block min-w-32">
            <span className="font-mono">{s.step}</span>
            <span
              aria-hidden="true"
              className="mt-1 block h-1.5 bg-site-accent"
              style={{ inlineSize: `${(s.finished / most) * 100}%` }}
            />
          </span>,
          n(s.finished),
          n(s.medianSeconds / 60),
        ])}
      />
    </div>
  );
}

/** Numbers under their heads, scrolling in its own box on a phone. */
function Table({
  caption,
  heads,
  rows,
}: {
  caption: string;
  heads: string[];
  rows: React.ReactNode[][];
}) {
  return (
    <div className="overflow-x-auto" role="region" aria-label={caption} tabIndex={0}>
      <table className="w-full border-collapse t-body">
        <caption className="mb-2 text-start font-semibold">{caption}</caption>
        <thead>
          <tr>
            {heads.map((head, i) => (
              <th
                key={head}
                scope="col"
                className={cn(
                  'border-b border-site-border py-2 pe-3',
                  i ? 'text-end' : 'text-start',
                )}
              >
                {head}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, i) => (
            <tr key={i}>
              {row.map((cell, j) => (
                <td
                  key={j}
                  className={cn(
                    'border-b border-site-border py-2 pe-3',
                    j ? 'text-end tabular-nums' : 'text-start',
                  )}
                >
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
