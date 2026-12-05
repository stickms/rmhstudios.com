/** Positions | Open orders | Fills | News, under the chart (desktop) or as phone tabs. */
import { memo, useCallback, useMemo, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { formatDec } from '@features/rmexchange/engine/decimal';
import {
  selectPositionBuyIn,
  selectPositionLast,
  selectPositionPnl,
  selectPositionPnlPct,
  selectPositionValue,
} from '@features/rmexchange/engine/live-account';
import { ExchangeError, type Dec, type Position } from '@features/rmexchange/engine/types';
import { toneOf, useExchange, useExchangeStore, Num } from './context';
import { errorMessage } from './errors';
import { ShareTradeDialog } from './ShareTradeDialog';
import type { TradeRef } from '@/lib/exchange/trade-share-client';
import { NewsRowsSkeleton, TableRowsSkeleton } from './skeletons';

const NO_POSITIONS: Position[] = [];

const qdOf = (symbol: string, markets: { symbol: string; qtyDecimals: number }[]) =>
  markets.find((m) => m.symbol === symbol)?.qtyDecimals ?? 0;

// A short row is tinted with a red quantity; the Short badge and buy-in line show from `sm` up, so the phone
// table keeps its width.
const isShort = (p: Position) => p.side === 'short' || p.qty.startsWith('-');

const time = (ts: number) => new Date(ts).toLocaleTimeString([], { hour12: false });

const TH = 't-meta px-3 py-1 text-start font-normal text-site-text-muted';
const TD = 't-body px-3 py-1.5 tabular-nums';

/**
 * One position, at live prices: last, market value, P&L ($ and %) and a short's buy-in price follow the symbol's
 * ticker (engine/live-account.ts). Memoized on the snapshot's position, so a tick re-renders only its own row.
 */
const PositionRow = memo(function PositionRow({
  p,
  qd,
  onShare,
  onClose,
}: {
  p: Position;
  qd: number;
  onShare: (symbol: string) => void;
  onClose: (p: Position, last: Dec | null) => void;
}) {
  const { t } = useTranslation('rmexchange');
  const last = useExchange(useMemo(() => selectPositionLast(p.symbol), [p.symbol]));
  const value = useExchange(useMemo(() => selectPositionValue(p.symbol), [p.symbol]));
  const pnl = useExchange(useMemo(() => selectPositionPnl(p.symbol), [p.symbol])) ?? p.unrealizedPnl;
  const pct = useExchange(useMemo(() => selectPositionPnlPct(p.symbol), [p.symbol]));
  const buyInPx = useExchange(useMemo(() => selectPositionBuyIn(p.symbol), [p.symbol]));
  const short = isShort(p);
  return (
    <tr
      data-rmx-position={short ? 'short' : 'long'}
      className={`border-b border-site-border ${short ? 'bg-site-danger/5' : ''}`}
    >
      <td className={TD}>
        <span className="inline-flex items-center gap-1.5">
          {p.symbol}
          {short && (
            <span className="t-meta rounded-site-sm border border-site-danger/50 px-1 leading-4 text-site-danger max-sm:sr-only">
              {t('positions.short', { defaultValue: 'Short' })}
            </span>
          )}
        </span>
        {short && buyInPx && (
          <span className="t-meta hidden text-site-text-muted sm:block">
            {t('positions.buyInAt', { defaultValue: 'Buy-in near {{px}}', px: formatDec(buyInPx, 2) })}
          </span>
        )}
      </td>
      <td className={`${TD} text-end ${short ? 'text-site-danger' : ''}`}>{formatDec(p.qty, qd)}</td>
      <td className={`${TD} text-end`}>{formatDec(p.avgPx, 2)}</td>
      <td className={`${TD} hidden text-end sm:table-cell`}>{formatDec(last, 2)}</td>
      <td className={`${TD} hidden text-end lg:table-cell`}>
        <Num>{formatDec(value, 2)}</Num>
      </td>
      <td className={`${TD} text-end ${toneOf(pnl)}`}>
        <Num>{formatDec(pnl, 2, { signed: true })}</Num>
        {pct !== null && (
          <span className="t-meta ms-1.5 max-sm:block max-sm:ms-0">
            <Num>({formatDec(pct, 2, { signed: true })}%)</Num>
          </span>
        )}
      </td>
      <td className={`${TD} whitespace-nowrap text-end`}>
        <Button size="xs" variant="ghost" onClick={() => onShare(p.symbol)}>
          {t('share.action', { defaultValue: 'Share' })}
        </Button>{' '}
        <Button size="xs" onClick={() => onClose(p, last)}>
          {short ? t('positions.cover', { defaultValue: 'Cover' }) : t('positions.close', { defaultValue: 'Close' })}
        </Button>
      </td>
    </tr>
  );
});

/**
 * A panel whose first snapshot has not come yet: the table's real head over three placeholder rows. Until then the
 * list is unknown, not empty, so it never says "No positions yet" (or orders, fills, news) before the account answers.
 */
function LoadingTable({ label, head, cols }: { label: string; head: ReactNode; cols: readonly string[] }) {
  return (
    <div role="status" aria-busy="true">
      <span className="sr-only">{label}</span>
      <table className="w-full" aria-hidden>
        <thead>{head}</thead>
        <TableRowsSkeleton cols={cols} />
      </table>
    </div>
  );
}

export function Positions() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const positions = useExchange((s) => s.account?.positions ?? NO_POSITIONS);
  const markets = useExchange((s) => s.markets);
  const [share, setShare] = useState<TradeRef | null>(null);
  const onShare = useCallback((symbol: string) => setShare({ kind: 'open', symbol }), []);
  // Close sells a long; Cover buys a short back. At market while the session is open, else a limit at the last.
  const close = useCallback(
    async (p: Position, last: Dec | null) => {
      const m = markets.find((x) => x.symbol === p.symbol);
      const short = isShort(p);
      const side = short ? 'buy' : 'sell';
      const qty = short ? p.qty.replace(/^-/, '') : p.qty;
      try {
        await ex.source.placeOrder(
          m?.status === 'open'
            ? { symbol: p.symbol, side, type: 'market', qty, tif: 'ioc' }
            : { symbol: p.symbol, side, type: 'limit', qty, price: last ?? p.avgPx, tif: 'gtc' },
        );
      } catch (err) {
        toast.error(errorMessage(t, err instanceof ExchangeError ? err.code : 'exchange_unavailable'));
      }
    },
    [ex, markets, t],
  );
  const loading = useExchange((s) => !s.loaded.account && !s.account);
  const arrive = useArrival(!loading);
  const head = (
    <tr className="border-b border-site-border">
      <th className={TH}>{t('col.symbol', { defaultValue: 'Symbol' })}</th>
      <th className={`${TH} text-end`}>{t('col.qty', { defaultValue: 'Qty' })}</th>
      <th className={`${TH} text-end`}>{t('col.avg', { defaultValue: 'Avg' })}</th>
      <th className={`${TH} hidden text-end sm:table-cell`}>{t('col.last', { defaultValue: 'Last' })}</th>
      <th className={`${TH} hidden text-end lg:table-cell`}>{t('col.value', { defaultValue: 'Value' })}</th>
      <th className={`${TH} text-end`}>{t('col.pnl', { defaultValue: 'P&L' })}</th>
      <th className={TH}>
        <span className="sr-only">{t('col.actions', { defaultValue: 'Actions' })}</span>
      </th>
    </tr>
  );
  if (loading)
    return (
      <LoadingTable
        label={t('positions.loading', { defaultValue: 'Loading positions…' })}
        head={head}
        cols={['', '', '', 'hidden sm:table-cell', 'hidden lg:table-cell', '', '']}
      />
    );
  if (!positions.length)
    return <EmptyState className={arrive} title={t('positions.empty', { defaultValue: 'No positions yet' })} />;
  return (
    <>
      <ShareTradeDialog target={share} onClose={() => setShare(null)} />
      <table className={`w-full ${arrive ?? ''}`}>
        <thead>{head}</thead>
        <tbody>
          {positions.map((p) => (
            <PositionRow key={p.symbol} p={p} qd={qdOf(p.symbol, markets)} onShare={onShare} onClose={close} />
          ))}
        </tbody>
      </table>
    </>
  );
}

export function OpenOrders() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const orders = useExchange((s) => s.orders);
  const markets = useExchange((s) => s.markets);
  const loading = useExchange((s) => !s.loaded.orders);
  const arrive = useArrival(!loading);
  const head = (
    <tr className="border-b border-site-border">
      <th className={TH}>{t('col.symbol', { defaultValue: 'Symbol' })}</th>
      <th className={TH}>{t('col.side', { defaultValue: 'Side' })}</th>
      <th className={`${TH} text-end`}>{t('col.price', { defaultValue: 'Price' })}</th>
      <th className={`${TH} text-end`}>{t('col.filled', { defaultValue: 'Filled / qty' })}</th>
      <th className={TH}>{t('col.tif', { defaultValue: 'TIF' })}</th>
      <th className={TH}>
        <span className="sr-only">{t('col.actions', { defaultValue: 'Actions' })}</span>
      </th>
    </tr>
  );
  if (loading && !orders.length)
    return (
      <LoadingTable
        label={t('orders.loading', { defaultValue: 'Loading open orders…' })}
        head={head}
        cols={['', '', '', '', '', '']}
      />
    );
  if (!orders.length) return <EmptyState className={arrive} title={t('orders.empty', { defaultValue: 'No open orders' })} />;
  return (
    <table className={`w-full ${arrive ?? ''}`}>
      <thead>{head}</thead>
      <tbody>
        {orders.map((o) => {
          const qd = qdOf(o.symbol, markets);
          return (
            <tr key={o.id} className="border-b border-site-border">
              <td className={TD}>{o.symbol}</td>
              <td className={`${TD} ${o.side === 'buy' ? 'text-site-success' : 'text-site-danger'}`}>
                {o.side === 'buy'
                  ? t('ticket.buy', { defaultValue: 'Buy' })
                  : t('ticket.sell', { defaultValue: 'Sell' })}
              </td>
              <td className={`${TD} text-end`}>
                {o.price ? formatDec(o.price, 2) : t('ticket.market', { defaultValue: 'Market' })}
              </td>
              <td className={`${TD} text-end`}>
                {formatDec(o.filledQty ?? '0', qd)} / {formatDec(o.qty, qd)}
              </td>
              <td className={`${TD} uppercase`}>{o.tif}</td>
              <td className={`${TD} text-end`}>
                <Button
                  size="xs"
                  onClick={() =>
                    void ex.source
                      .cancelOrder(o.id)
                      .catch((err: unknown) =>
                        toast.error(errorMessage(t, err instanceof ExchangeError ? err.code : 'exchange_unavailable')),
                      )
                  }
                >
                  {t('orders.cancel', { defaultValue: 'Cancel' })}
                </Button>
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export function Fills() {
  const { t } = useTranslation('rmexchange');
  const fills = useExchange((s) => s.fills);
  const markets = useExchange((s) => s.markets);
  const [share, setShare] = useState<TradeRef | null>(null);
  const loading = useExchange((s) => !s.loaded.fills);
  const arrive = useArrival(!loading);
  const head = (
    <tr className="border-b border-site-border">
      <th className={TH}>{t('col.time', { defaultValue: 'Time' })}</th>
      <th className={TH}>{t('col.symbol', { defaultValue: 'Symbol' })}</th>
      <th className={TH}>{t('col.side', { defaultValue: 'Side' })}</th>
      <th className={`${TH} text-end`}>{t('col.price', { defaultValue: 'Price' })}</th>
      <th className={`${TH} text-end`}>{t('col.qty', { defaultValue: 'Qty' })}</th>
      <th className={`${TH} text-end`}>{t('col.fee', { defaultValue: 'Fee' })}</th>
      <th className={TH}>{t('col.liquidity', { defaultValue: 'Liquidity' })}</th>
      <th className={TH}>
        <span className="sr-only">{t('col.actions', { defaultValue: 'Actions' })}</span>
      </th>
    </tr>
  );
  if (loading && !fills.length)
    return (
      <LoadingTable
        label={t('fills.loading', { defaultValue: 'Loading fills…' })}
        head={head}
        cols={['', '', '', '', '', '', '', '']}
      />
    );
  if (!fills.length) return <EmptyState className={arrive} title={t('fills.empty', { defaultValue: 'No fills yet' })} />;
  // A sell order closes a round trip: one Share per sell order, on its newest fill.
  const shareRow = new Set<string>();
  const seenOrders = new Set<string>();
  for (const f of fills)
    if (f.side === 'sell' && !seenOrders.has(f.orderId)) {
      seenOrders.add(f.orderId);
      shareRow.add(f.id);
    }
  return (
    <>
      <ShareTradeDialog target={share} onClose={() => setShare(null)} />
      <table className={`w-full ${arrive ?? ''}`}>
        <thead>{head}</thead>
        <tbody>
          {fills.slice(0, 50).map((f) => (
            <tr key={f.id} className="border-b border-site-border">
              <td className={`${TD} text-site-text-muted`}>{time(f.ts)}</td>
              <td className={TD}>{f.symbol}</td>
              <td className={`${TD} ${f.side === 'buy' ? 'text-site-success' : 'text-site-danger'}`}>
                {f.side === 'buy'
                  ? t('ticket.buy', { defaultValue: 'Buy' })
                  : t('ticket.sell', { defaultValue: 'Sell' })}
              </td>
              <td className={`${TD} text-end`}>{formatDec(f.px, 2)}</td>
              <td className={`${TD} text-end`}>{formatDec(f.qty, qdOf(f.symbol, markets))}</td>
              <td className={`${TD} text-end`}>{formatDec(f.fee, 2)}</td>
              <td className={TD}>
                {f.liquidity === 'maker'
                  ? t('ticket.maker', { defaultValue: 'maker' })
                  : t('ticket.taker', { defaultValue: 'taker' })}
              </td>
              <td className={`${TD} text-end`}>
                {shareRow.has(f.id) && (
                  <Button
                    size="xs"
                    variant="ghost"
                    onClick={() => setShare({ kind: 'closed', symbol: f.symbol, orderId: f.orderId })}
                  >
                    {t('share.action', { defaultValue: 'Share' })}
                  </Button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

export function News() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const news = useExchange((s) => s.news);
  const loading = useExchange((s) => !s.loaded.news);
  const arrive = useArrival(!loading);
  if (loading && !news.length)
    return (
      <div role="status" aria-busy="true">
        <span className="sr-only">{t('news.loading', { defaultValue: 'Loading news…' })}</span>
        <NewsRowsSkeleton />
      </div>
    );
  if (!news.length) return <EmptyState className={arrive} title={t('news.empty', { defaultValue: 'No news yet' })} />;
  return (
    <ul className={arrive}>
      {news.slice(0, 40).map((n) => (
        <li key={n.id} className="flex items-baseline gap-3 border-b border-site-border px-3 py-1.5">
          <span className="t-meta tabular-nums text-site-text-muted">{time(n.ts)}</span>
          <span className="t-body flex-1">{n.headline}</span>
          {n.symbols.map((s) => (
            <Button key={s} size="xs" variant="ghost" onClick={() => ex.selectSymbol(s)}>
              {s}
            </Button>
          ))}
        </li>
      ))}
    </ul>
  );
}
