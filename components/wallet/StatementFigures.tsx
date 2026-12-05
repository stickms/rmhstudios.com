/**
 * The statement tab's frame and figures (components/wallet/StatementPanel.tsx). The month picker, the balance labels,
 * the table's header, its four category rows and its footer are static, so they render before the summary does; only
 * the numbers wait. WalletPage's Suspense fallback draws the same frame while the tab's chunk loads.
 */
import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { Download } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { cn } from '@/lib/utils';
import {
  STATEMENT_CATEGORIES,
  recentMonths,
  type StatementCategory,
  type StatementSummary,
} from '@/lib/economy/statement';

/** The twelve months the picker offers, newest first. */
export function useStatementMonths(): string[] {
  return useMemo(() => recentMonths(new Date(), 12), []);
}

/** The month picker and the CSV link. */
export function StatementHeader({
  months,
  month,
  onMonth,
  disabled,
}: {
  months: string[];
  month: string;
  onMonth?: (month: string) => void;
  disabled?: boolean;
}) {
  const { t, i18n } = useTranslation('f-economy-plus');
  const fmtMonth = new Intl.DateTimeFormat(i18n.language, {
    month: 'long',
    year: 'numeric',
    timeZone: 'UTC',
  });
  const monthLabel = (m: string) => fmtMonth.format(new Date(`${m}-01T00:00:00Z`));
  return (
    <div className="flex flex-wrap items-end justify-between gap-3 p-4">
      <div className="min-w-0 space-y-1">
        <label htmlFor="stmt-month" className="site-section-label block">
          {t('stmt-month', { defaultValue: 'Statement month' })}
        </label>
        <Select
          id="stmt-month"
          value={month}
          disabled={disabled}
          onChange={(e) => onMonth?.(e.target.value)}
          className="w-52"
        >
          {months.map((m) => (
            <option key={m} value={m}>
              {monthLabel(m)}
            </option>
          ))}
        </Select>
      </div>
      <Button asChild variant="default" size="sm">
        <a href={`/api/coins/statement?month=${month}&format=csv`} download>
          <Download /> {t('stmt-download', { defaultValue: 'Download CSV' })}
        </a>
      </Button>
    </div>
  );
}

/** A number cell's placeholder, end-aligned like the number. */
function Num() {
  return <Skeleton className="ms-auto h-4 w-12" aria-hidden />;
}

/**
 * The opening and closing balances and the movement table. With `data` null the labels render and each number is a
 * skeleton of its place; `arrival` fades the numbers in when they land.
 */
export function StatementFigures({ data, arrival }: { data: StatementSummary | null; arrival?: string }) {
  const { t, i18n } = useTranslation('f-economy-plus');
  const n = (v: number) => v.toLocaleString(i18n.language);

  const labels: Record<StatementCategory, { name: string; hint: string }> = {
    earned: {
      name: t('stmt-earned', { defaultValue: 'Earned' }),
      hint: t('stmt-earned-hint', { defaultValue: 'Rewards, quests, market sales, refunds' }),
    },
    spent: {
      name: t('stmt-spent', { defaultValue: 'Spent' }),
      hint: t('stmt-spent-hint', { defaultValue: 'Shop, memberships, fees' }),
    },
    gifted: {
      name: t('stmt-gifted', { defaultValue: 'Gifted' }),
      hint: t('stmt-gifted-hint', { defaultValue: 'Tips, gifts and pledges, given and received' }),
    },
    staked: {
      name: t('stmt-staked', { defaultValue: 'Staked' }),
      hint: t('stmt-staked-hint', { defaultValue: 'Stakes placed and payouts returned' }),
    },
  };

  type Row = { category: StatementCategory; inTotal: number | null; outTotal: number | null; count: number | null };
  const rows: Row[] = data
    ? data.categories
    : STATEMENT_CATEGORIES.map((category) => ({ category, inTotal: null, outTotal: null, count: null }));
  const cell = (v: number | null, signed = false) =>
    v === null ? (
      <Num />
    ) : (
      <span className={arrival}>
        {signed && v > 0 ? '+' : ''}
        {n(v)}
      </span>
    );
  const balance = (v: number | undefined) =>
    v === undefined ? (
      <Skeleton className="h-5 w-20" aria-hidden />
    ) : (
      <span className={cn('flex items-center gap-2', arrival)}>
        <CoinIcon className="size-4" /> {n(v)}
      </span>
    );

  return (
    <>
      <dl className="grid grid-cols-2 gap-3">
        <div className="p-4">
          <dt className="text-xs text-site-text-muted">{t('stmt-opening', { defaultValue: 'Opening balance' })}</dt>
          <dd className="mt-1 flex h-7 items-center gap-2 text-lg font-semibold tabular-nums text-site-text">
            {balance(data?.openingBalance)}
          </dd>
        </div>
        <div className="p-4">
          <dt className="text-xs text-site-text-muted">{t('stmt-closing', { defaultValue: 'Closing balance' })}</dt>
          <dd className="mt-1 flex h-7 items-center gap-2 text-lg font-semibold tabular-nums text-site-text">
            {balance(data?.closingBalance)}
          </dd>
        </div>
      </dl>

      <div className="overflow-x-auto">
        <table className="w-full min-w-[22rem] text-sm">
          <caption className="sr-only">
            {t('stmt-table-caption', { defaultValue: 'Coin movement by category' })}
          </caption>
          <thead>
            <tr className="text-start text-xs text-site-text-muted">
              <th scope="col" className="px-4 py-3 text-start font-medium">
                {t('stmt-col-category', { defaultValue: 'Category' })}
              </th>
              <th scope="col" className="px-4 py-3 text-end font-medium">
                {t('stmt-col-in', { defaultValue: 'In' })}
              </th>
              <th scope="col" className="px-4 py-3 text-end font-medium">
                {t('stmt-col-out', { defaultValue: 'Out' })}
              </th>
              <th scope="col" className="px-4 py-3 text-end font-medium">
                {t('stmt-col-count', { defaultValue: 'Entries' })}
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-site-border">
            {rows.map((c) => (
              <tr key={c.category}>
                <th scope="row" className="px-4 py-3 text-start font-normal">
                  <span className="block font-semibold text-site-text">{labels[c.category].name}</span>
                  <span className="block text-xs text-site-text-muted">{labels[c.category].hint}</span>
                </th>
                <td className="px-4 py-3 text-end tabular-nums text-site-text">{cell(c.inTotal)}</td>
                <td className="px-4 py-3 text-end tabular-nums text-site-text">{cell(c.outTotal)}</td>
                <td className="px-4 py-3 text-end tabular-nums text-site-text-muted">{cell(c.count)}</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr className="border-t border-site-border font-semibold">
              <th scope="row" className="px-4 py-3 text-start text-site-text">
                {t('stmt-total', { defaultValue: 'Net change' })}
              </th>
              <td className="px-4 py-3 text-end tabular-nums text-site-text">{cell(data?.totalIn ?? null)}</td>
              <td className="px-4 py-3 text-end tabular-nums text-site-text">{cell(data?.totalOut ?? null)}</td>
              <td className="px-4 py-3 text-end tabular-nums text-site-text">{cell(data?.net ?? null, true)}</td>
            </tr>
          </tfoot>
        </table>
      </div>
    </>
  );
}

/** The whole tab while its chunk loads: this month in the (disabled) picker and the figures' frame. */
export function StatementPanelPending() {
  const { t } = useTranslation('f-economy-plus');
  const months = useStatementMonths();
  return (
    <div className="space-y-3 px-3 pb-12">
      <StatementHeader months={months} month={months[0]!} disabled />
      <div
        role="status"
        aria-label={t('stmt-loading', { defaultValue: 'Loading your statement…' })}
        className="space-y-3"
      >
        <StatementFigures data={null} />
      </div>
    </div>
  );
}
