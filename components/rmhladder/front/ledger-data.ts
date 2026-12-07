/**
 * The live ledger the front page reads (the counts and the two quick lists the old Overview showed, from the same
 * queries), and the one-line "last run" sentence built from it.
 */
import { useTranslation } from 'react-i18next';
import type { JobRow } from '@/lib/rmhladder/server/queries';
import { formatRelativeTime } from '@/lib/i18n/relative-time';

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
