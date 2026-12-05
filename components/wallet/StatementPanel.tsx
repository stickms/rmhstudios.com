/**
 * Monthly coin statement (C4) — the wallet's "Statement" tab. Lazy-loaded when
 * the tab opens. Read-only: it summarises the ledger and links the CSV download.
 */
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { STATEMENT_CSV_MAX_ROWS, type StatementSummary } from '@/lib/economy/statement';
import { apiJson } from './api';
import { StatementFigures, StatementHeader, useStatementMonths } from './StatementFigures';

export default function StatementPanel() {
  const { t, i18n } = useTranslation('f-economy-plus');
  const months = useStatementMonths();
  const [month, setMonth] = useState(months[0]!);

  const { data, isLoading, isError } = useQuery({
    queryKey: ['economy-plus', 'statement', month],
    queryFn: () => apiJson<StatementSummary>(`/api/coins/statement?month=${month}`),
    staleTime: 60_000,
  });
  const arrival = useArrival(!isLoading);

  const n = (v: number) => v.toLocaleString(i18n.language);

  // The picker, the labels and the table frame are static (StatementFigures.tsx): only the numbers wait for the
  // summary, where a single block used to stand in for the whole statement.
  return (
    <div className="space-y-3 px-3 pb-12">
      <StatementHeader months={months} month={month} onMonth={setMonth} />

      {isLoading ? (
        <div role="status" aria-label={t('stmt-loading', { defaultValue: 'Loading your statement…' })} className="space-y-3">
          <StatementFigures data={null} />
        </div>
      ) : isError || !data ? (
        <p className={cn('px-1 text-sm text-site-danger', arrival)}>
          {t('stmt-error', { defaultValue: "Couldn't load that statement." })}
        </p>
      ) : (
        <>
          <StatementFigures data={data} arrival={arrival} />

          {data.rowCount > STATEMENT_CSV_MAX_ROWS ? (
            <p className={cn('px-1 text-xs text-site-text-muted', arrival)}>
              {t('stmt-truncated', {
                count: Number(n(STATEMENT_CSV_MAX_ROWS)), defaultValue_one: 'This month has more than {{max}} entry; the CSV contains the first {{max}}.', defaultValue:
                  'This month has more than {{max}} entries; the CSV contains the first {{max}}.',
                max: n(STATEMENT_CSV_MAX_ROWS),
              })}
            </p>
          ) : null}
          <p className="px-1 text-xs text-site-text-muted">
            {t('stmt-note', {
              defaultValue:
                'Months run from the 1st at 00:00 UTC. The opening balance is the closing balance less the month’s net change.',
            })}
          </p>
        </>
      )}
    </div>
  );
}
