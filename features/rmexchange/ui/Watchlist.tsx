/** Watchlist: RMH20, then each sector, then crypto. A row selects the symbol. */
import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { ListRow } from '@/components/ui/list-row';
import { Skeleton } from '@/components/ui/skeleton';
import { INSTRUMENTS, SECTORS } from '@features/rmexchange/engine/instruments';
import { formatDec } from '@features/rmexchange/engine/decimal';
import { toneOf, useExchange, useExchangeStore, Num } from './context';
import { sectorLabel } from './labels';

/** The last price and change while the first tickers load: two bars on the real lines' boxes. */
function ValueSkeleton() {
  return (
    <span aria-hidden className="flex flex-col items-end">
      <span className="t-body flex h-[1lh] items-center">
        <Skeleton className="h-[0.72em] w-14" />
      </span>
      <span className="t-meta flex h-[1lh] items-center">
        <Skeleton className="h-[0.72em] w-10" />
      </span>
    </span>
  );
}

/** Memoized: the index bar re-renders the list every tick; a row re-renders only for its own ticker. */
const Row = memo(function Row({ symbol }: { symbol: string }) {
  const ex = useExchangeStore();
  const selected = useExchange((s) => s.symbol === symbol);
  const tk = useExchange((s) => s.tickers[symbol]);
  const waiting = useExchange((s) => s.status === 'loading') && !tk;
  const arrive = useArrival(!waiting);
  return (
    <li>
      <ListRow
        selected={selected}
        onClick={() => ex.selectSymbol(symbol)}
        className="min-h-9 justify-between px-3 py-1 tabular-nums pointer-coarse:min-h-11"
      >
        <span className="t-body">{symbol}</span>
        {waiting ? (
          <ValueSkeleton />
        ) : (
          <span className={`flex flex-col items-end ${arrive ?? ''}`}>
            <span className="t-body">{formatDec(tk?.last, 2)}</span>
            <span className={`t-meta ${toneOf(tk?.changePct)}`}>
              <Num>{tk?.changePct ? `${formatDec(tk.changePct, 2, { signed: true })}%` : '–'}</Num>
            </span>
          </span>
        )}
      </ListRow>
    </li>
  );
});

export function Watchlist() {
  const { t } = useTranslation('rmexchange');
  const index = useExchange((s) => s.index);
  const waiting = useExchange((s) => s.status === 'loading') && !index;
  const arrive = useArrival(!waiting);
  const change = index ? (Number(index.c) / Number(index.o) - 1) * 100 : null;
  const tone = change === null ? '' : toneOf(String(change));
  return (
    <nav aria-label={t('watchlist.title', { defaultValue: 'Watchlist' })} className="flex min-h-0 flex-col">
      <h2 className="t-label px-3 py-2 text-site-text-muted">{t('watchlist.title', { defaultValue: 'Watchlist' })}</h2>
      <div className="flex items-center justify-between border-b border-site-border px-3 py-2 tabular-nums">
        <span
          className="t-body"
          title={t('watchlist.indexHint', { defaultValue: 'Equal-weighted index of the 20 stocks; not tradable' })}
        >
          RMH20
        </span>
        {waiting ? (
          <ValueSkeleton />
        ) : (
          <span className={`flex flex-col items-end ${arrive ?? ''}`}>
            <span className="t-body">{index ? formatDec(index.c, 2) : '–'}</span>
            <span className={`t-meta ${tone}`}>
              <Num>
                {change === null ? '–' : `${change > 0 ? '+' : change < 0 ? '−' : ''}${Math.abs(change).toFixed(2)}%`}
              </Num>
            </span>
          </span>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {SECTORS.map((sector) => (
          <section key={sector} aria-label={sectorLabel(t, sector)}>
            <h3 className="t-meta border-b border-site-border px-3 pb-1 pt-3 text-site-text-muted">
              {sectorLabel(t, sector)}
            </h3>
            <ul>
              {INSTRUMENTS.filter((i) => i.sector === sector).map((i) => (
                <Row key={i.symbol} symbol={i.symbol} />
              ))}
            </ul>
          </section>
        ))}
      </div>
    </nav>
  );
}
