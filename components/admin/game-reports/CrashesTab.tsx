import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { send, useInsight } from '@/components/admin/insights/api';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { useArrival } from '@/components/ui/arrive';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Select } from '@/components/ui/select';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { GameReportGroup, GameReportList } from '@/lib/game-reports/game-reports.contract';
import { toast } from '@/lib/toast';
import { cn } from '@/lib/utils';

export function CrashesTab() {
  const { t } = useTranslation('f-ops');
  const [version, setVersion] = useState('');
  const url = version ? `/api/admin/game-reports?version=${version}` : '/api/admin/game-reports';
  const { data, loading, failed, reload } = useInsight<GameReportList>(url);
  const arrival = useArrival(!loading);

  const toggle = async (g: GameReportGroup) => {
    const r = await send('/api/admin/game-reports', 'PATCH', {
      id: g.id,
      resolved: !g.resolved,
    });
    if (!r.ok)
      return void toast.error(t('errors-update-failed', { defaultValue: 'Could not update.' }));
    await reload();
  };

  if (loading) {
    return (
      <AdminRowsSkeleton
        label={t('gr-loading', { defaultValue: 'Loading reports' })}
        rows={5}
        lines={['t-meta', 't-body', 't-meta']}
        widths={['6rem', '70%', '40%']}
        lineClassName="mt-2"
        rowClassName="border-b border-site-border py-3"
      />
    );
  }
  if (failed && !data) {
    return (
      <EmptyState
        description={t('gr-failed', {
          defaultValue: 'Could not load the reports.',
        })}
      />
    );
  }
  const groups = data?.groups ?? [];
  return (
    <>
      <label className="flex flex-wrap items-center gap-2 t-body">
        <span>{t('gr-version', { defaultValue: 'Version' })}</span>
        <Select value={version} onChange={(e) => setVersion(e.target.value)}>
          <option value="">{t('gr-all-versions', { defaultValue: 'All versions' })}</option>
          {(data?.versions ?? []).map((v) => (
            <option key={v} value={v}>
              {v}
            </option>
          ))}
        </Select>
      </label>
      {groups.length === 0 ? (
        <EmptyState
          className={arrival}
          description={t('gr-no-crashes', {
            defaultValue: 'No reports from the game yet.',
          })}
        />
      ) : (
        <ul className={cn('divide-y divide-site-border border-t border-site-border', arrival)}>
          {groups.map((g) => (
            <Group key={g.id} group={g} onToggle={() => void toggle(g)} />
          ))}
        </ul>
      )}
    </>
  );
}

function Group({ group: g, onToggle }: { group: GameReportGroup; onToggle: () => void }) {
  const { t } = useTranslation('f-ops');
  const fmt = useLocaleFormat();
  const s = g.sample;
  const facts = [s.version, s.commit, s.os, s.processor, s.graphics, s.driver, s.preset]
    .filter(Boolean)
    .join(' · ');
  return (
    <li className="space-y-2 py-3">
      <div className="flex flex-wrap items-center gap-2">
        {g.regressed && (
          <Badge variant="danger">{t('errors-regressed', { defaultValue: 'Regressed' })}</Badge>
        )}
        {g.resolved && (
          <Badge variant="success">{t('errors-resolved', { defaultValue: 'Resolved' })}</Badge>
        )}
        <Badge>
          {g.kind === 'broke'
            ? t('gr-broke', { defaultValue: 'Broke off' })
            : t('gr-error', { defaultValue: 'Error' })}
        </Badge>
        <span className="font-mono t-meta">
          {t('gr-count', {
            defaultValue_one: '{{count}} report',
            defaultValue: '{{count}} reports',
            count: g.count,
          })}
        </span>
      </div>
      <p className="break-words t-body font-semibold text-site-text" dir="auto">
        {g.message || t('gr-no-message', { defaultValue: 'No error was logged.' })}
      </p>
      {g.topFrame && (
        <p className="break-all font-mono t-meta" dir="ltr">
          {g.topFrame}
        </p>
      )}
      <p className="t-body text-site-text-muted">
        {t('gr-seen', {
          defaultValue:
            'First seen {{first}} in {{firstVersion}}, last seen {{last}} in {{lastVersion}}',
          first: fmt.date(new Date(g.firstSeenAt)),
          firstVersion: g.firstVersion,
          last: fmt.dateTime(new Date(g.lastSeenAt)),
          lastVersion: g.lastVersion,
        })}
      </p>
      <p className="font-mono t-meta" dir="ltr">
        {g.versionCounts.map(([v, n]) => `${v} × ${n}`).join(' · ')}
      </p>
      <details>
        <summary className="min-h-11 cursor-pointer content-center t-body">
          {t('gr-sample', { defaultValue: 'Newest report' })}
        </summary>
        <div className="space-y-2" dir="ltr">
          <p className="break-words t-meta">{facts}</p>
          <p className="t-meta">
            {t('gr-ran', {
              defaultValue: 'Ran for {{seconds}} s',
              seconds: s.seconds,
            })}
          </p>
          {s.errors.map((error, i) => (
            <div key={i}>
              <p className="break-words t-body">{error.text}</p>
              {error.at.length > 0 && (
                <ol className="break-all font-mono t-meta">
                  {error.at.map((frame, j) => (
                    <li key={j}>{frame}</li>
                  ))}
                </ol>
              )}
            </div>
          ))}
        </div>
      </details>
      <Button size="xs" variant="default" onClick={onToggle}>
        {g.resolved
          ? t('errors-reopen', { defaultValue: 'Reopen' })
          : t('errors-resolve', { defaultValue: 'Mark resolved' })}
      </Button>
    </li>
  );
}
