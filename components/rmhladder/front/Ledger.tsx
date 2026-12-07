/**
 * The ledger on the front page: the live counts (new this week, verified active, expiring soon, and the reader's
 * saved jobs or an admin's open review), the last automated run, and two quick lists — top matches and expiring
 * soon. This is the old Overview, re-set in the vault's type; its data and links are unchanged.
 */
import { Link } from '@tanstack/react-router';
import { Flag, ListX } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { JobRow } from '@/lib/rmhladder/server/queries';
import { formatRelativeTime } from '@/lib/i18n/relative-time';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RungMeter } from '../RungMeter';
import { EmptyState } from '../ui/empty-state';
import { Counter } from '../motion/Counter';

export interface LedgerData {
  overview: {
    newThisWeek: number;
    verifiedActive: number;
    expiringSoon: number;
    openReviewTasks?: number;
    savedCount?: number;
    lastRun: Record<string, unknown> | null;
  };
  topRows: JobRow[];
  expiringRows: JobRow[];
  isAdmin: boolean;
  isAuthenticated: boolean;
}

export function useLastRunLine(lastRun: Record<string, unknown> | null): string {
  const { t, i18n } = useTranslation('site');
  if (!lastRun) {
    return t('ladder-awaiting-first-run-line', {
      defaultValue: 'Awaiting the first automated update',
    });
  }
  return t('ladder-last-run-line', {
    count: Number(lastRun.errorCount ?? 0),
    defaultValue_one: 'Last run · {{ago}} · {{found}} found · {{errors}} error',
    defaultValue: 'Last run · {{ago}} · {{found}} found · {{errors}} errors',
    ago: formatRelativeTime(lastRun.startedAt as Date, i18n.language),
    found: lastRun.discoveredCount ?? 0,
    errors: lastRun.errorCount ?? 0,
  });
}

function Stat({ label, value }: { label: string; value: number }) {
  return (
    <div className="lx-stat" data-rise>
      <p className="lx-stat__value">
        <Counter value={Number(value) || 0} />
      </p>
      <p className="lx-stat__label">{label}</p>
    </div>
  );
}

function QuickList({
  title,
  emptyTitle,
  emptyHint,
  rows,
  renderMeta,
}: {
  title: string;
  emptyTitle: string;
  emptyHint: string;
  rows: JobRow[];
  renderMeta: (row: JobRow) => React.ReactNode;
}) {
  return (
    <section className="lx-quicklist" data-rise>
      <h3 className="lx-quicklist__title">{title}</h3>
      {rows.length === 0 ? (
        <EmptyState icon={ListX} title={emptyTitle} description={emptyHint} />
      ) : (
        <ul>
          {rows.map((row) => (
            <li key={row.id as string} className="lx-quicklist__row">
              <Link to="/rmhladder/jobs/$jobId" params={{ jobId: row.id as string }} className="lx-quicklist__link">
                <span className="lx-quicklist__job">
                  <span className="lx-quicklist__name">{row.title as string}</span>
                  <span className="lx-quicklist__company">
                    {(row.company as Record<string, unknown> | undefined)?.name as string}
                  </span>
                </span>
                {renderMeta(row)}
              </Link>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function Ledger({ data }: { data: LedgerData }) {
  const fmt = useLocaleFormat();
  const { t } = useTranslation('site');
  const { overview, topRows, expiringRows, isAdmin, isAuthenticated } = data;
  const lastRun = useLastRunLine(overview.lastRun);
  return (
    <div className="lx-ledger">
      <div className="lx-ledger__stats">
        <Stat label={t('ladder-stat-new', { defaultValue: 'New this week' })} value={overview.newThisWeek} />
        <Stat label={t('ladder-stat-verified', { defaultValue: 'Verified active' })} value={overview.verifiedActive} />
        <Stat label={t('ladder-stat-expiring', { defaultValue: 'Expiring soon' })} value={overview.expiringSoon} />
        {isAdmin ? (
          <Link
            to="/rmhladder/review"
            className="lx-stat-link"
            aria-label={t('ladder-open-review-queue', { defaultValue: 'Open review queue' })}
          >
            <Stat
              label={t('ladder-stat-review', { defaultValue: 'Open review' })}
              value={overview.openReviewTasks ?? 0}
            />
          </Link>
        ) : isAuthenticated ? (
          <Stat label={t('ladder-stat-saved', { defaultValue: 'Saved jobs' })} value={overview.savedCount ?? 0} />
        ) : null}
      </div>
      <p className="lx-ledger__run" data-rise>
        {lastRun}
      </p>
      <div className="lx-ledger__lists">
        <QuickList
          title={
            isAuthenticated
              ? t('ladder-top-matches', { defaultValue: 'Top matches' })
              : t('ladder-top-opportunities', { defaultValue: 'Top opportunities' })
          }
          emptyTitle={t('ladder-no-matches', { defaultValue: 'No roles to show yet' })}
          emptyHint={t('ladder-no-matches-hint', { defaultValue: 'The next automated run will fill this in.' })}
          rows={topRows}
          renderMeta={(row) => (
            <span className="lx-quicklist__meta">
              <RungMeter score={row.finalRelevance as number} size="sm" />
              <span className="lx-num">{row.finalRelevance as number}</span>
            </span>
          )}
        />
        <QuickList
          title={t('ladder-expiring-soon', { defaultValue: 'Expiring soon' })}
          emptyTitle={t('ladder-no-expiring', { defaultValue: 'Nothing expiring soon' })}
          emptyHint={t('ladder-no-expiring-hint', {
            defaultValue: 'Roles approaching their deadline will be listed here.',
          })}
          rows={expiringRows}
          renderMeta={(row) => (
            <span className="lx-quicklist__meta lx-num lx-expiring">
              <Flag aria-hidden />
              {row.applicationDeadline
                ? fmt.date(new Date(row.applicationDeadline as Date), { month: 'short', day: 'numeric' })
                : '—'}
            </span>
          )}
        />
      </div>
    </div>
  );
}
