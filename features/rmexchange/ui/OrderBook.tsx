/** The order book ladder and the trades tape. A book level's price loads into the ticket. */
import { memo } from 'react';
import { useTranslation } from 'react-i18next';
import { PRICE_DECIMALS, formatDec, toUnits } from '@features/rmexchange/engine/decimal';
import { useExchange, useMarket, useTicketActions } from './context';

const ROWS = 8;

/** Memoized on the level's price and size (strings): a book delta re-renders only the rows it changed. */
const LevelRow = memo(function LevelRow({ px, qty, side, qd }: { px: string; qty: string; side: 'bid' | 'ask'; qd: number }) {
  const { t } = useTranslation('rmexchange');
  const { setPrice } = useTicketActions();
  return (
    <li>
      {/* ui-handrolled-ok: a ladder row is 24px dense data with a 44px touch target from pointer-coarse; ListRow is fixed at 44px for every pointer */}
      <button
        type="button"
        onClick={() => setPrice(px)}
        aria-label={t('book.useLevel', { defaultValue: 'Use {{px}} in the ticket', px })}
        className="grid h-6 w-full grid-cols-2 items-center px-3 text-start tabular-nums transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle pointer-coarse:h-11"
      >
        <span className={`t-body ${side === 'bid' ? 'text-site-success' : 'text-site-danger'}`}>{formatDec(px, 2)}</span>
        <span className="t-body text-end text-site-text">{formatDec(qty, qd)}</span>
      </button>
    </li>
  );
});

export function OrderBook() {
  const { t } = useTranslation('rmexchange');
  const symbol = useExchange((s) => s.symbol);
  const book = useExchange((s) => s.book);
  const qd = useMarket(symbol)?.qtyDecimals ?? 0;
  const asks = book ? book.asks.slice(0, ROWS).reverse() : [];
  const bids = book ? book.bids.slice(0, ROWS) : [];
  const bestBid = bids[0] ? toUnits(bids[0][0], PRICE_DECIMALS) : null;
  const bestAsk = book?.asks[0] ? toUnits(book.asks[0][0], PRICE_DECIMALS) : null;
  const spread = bestBid !== null && bestAsk !== null ? bestAsk - bestBid : null;
  return (
    <section aria-label={t('book.title', { defaultValue: 'Order book' })} className="flex flex-col">
      <div className="t-meta grid grid-cols-2 px-3 py-1 text-site-text-muted">
        <span>{t('book.price', { defaultValue: 'Price' })}</span>
        <span className="text-end">{t('book.size', { defaultValue: 'Size' })}</span>
      </div>
      {!book ? (
        <p className="t-meta px-3 py-6 text-site-text-muted">{t('book.loading', { defaultValue: 'Loading the book…' })}</p>
      ) : (
        <>
          <ul aria-label={t('book.asks', { defaultValue: 'Asks' })}>
            {asks.map((l) => (
              <LevelRow key={`a${l[0]}`} px={l[0]} qty={l[1]} side="ask" qd={qd} />
            ))}
          </ul>
          <div className="t-meta flex items-center justify-between border-y border-site-border px-3 py-1 tabular-nums text-site-text-muted">
            <span>{t('book.spread', { defaultValue: 'Spread' })}</span>
            <span>{spread === null ? '–' : formatDec(String(spread / 100), 2)}</span>
          </div>
          <ul aria-label={t('book.bids', { defaultValue: 'Bids' })}>
            {bids.map((l) => (
              <LevelRow key={`b${l[0]}`} px={l[0]} qty={l[1]} side="bid" qd={qd} />
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

export function TradesTape({ rows = 14 }: { rows?: number }) {
  const { t } = useTranslation('rmexchange');
  const symbol = useExchange((s) => s.symbol);
  const trades = useExchange((s) => s.trades);
  const qd = useMarket(symbol)?.qtyDecimals ?? 0;
  return (
    <section aria-label={t('tape.title', { defaultValue: 'Trades' })} className="flex flex-col">
      <div className="t-meta grid grid-cols-[1fr_auto_4.5rem] gap-2 px-3 py-1 text-site-text-muted">
        <span>{t('book.price', { defaultValue: 'Price' })}</span>
        <span className="text-end">{t('book.size', { defaultValue: 'Size' })}</span>
        <span className="text-end">{t('tape.time', { defaultValue: 'Time' })}</span>
      </div>
      <ul>
        {trades.slice(0, rows).map((tr) => (
          <li key={tr.id} className="grid h-6 grid-cols-[1fr_auto_4.5rem] items-center gap-2 px-3 tabular-nums">
            <span className={`t-body ${tr.aggressor === 'buy' ? 'text-site-success' : 'text-site-danger'}`}>
              <span className="sr-only">
                {tr.aggressor === 'buy'
                  ? t('tape.buy', { defaultValue: 'Buy' })
                  : t('tape.sell', { defaultValue: 'Sell' })}{' '}
              </span>
              {formatDec(tr.px, 2)}
            </span>
            <span className="t-body text-end">{formatDec(tr.qty, qd)}</span>
            <span className="t-meta text-end text-site-text-muted">
              {new Date(tr.ts).toLocaleTimeString([], { hour12: false })}
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
