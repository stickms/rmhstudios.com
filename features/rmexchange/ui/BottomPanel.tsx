/** Positions | Open orders | Fills | News, under the chart (desktop) or as phone tabs. */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { formatDec } from '@features/rmexchange/engine/decimal';
import { ExchangeError, type Position } from '@features/rmexchange/engine/types';
import { toneOf, useExchange, useExchangeStore, Num } from './context';
import { errorMessage } from './errors';
import { ShareTradeDialog } from './ShareTradeDialog';
import type { TradeRef } from '@/lib/exchange/trade-share-client';

const NO_POSITIONS: Position[] = [];

const qdOf = (symbol: string, markets: { symbol: string; qtyDecimals: number }[]) =>
  markets.find((m) => m.symbol === symbol)?.qtyDecimals ?? 0;

const time = (ts: number) => new Date(ts).toLocaleTimeString([], { hour12: false });

const TH = 't-meta px-3 py-1 text-start font-normal text-site-text-muted';
const TD = 't-body px-3 py-1.5 tabular-nums';

export function Positions() {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const positions = useExchange((s) => s.account?.positions ?? NO_POSITIONS);
  const markets = useExchange((s) => s.markets);
  const [share, setShare] = useState<TradeRef | null>(null);
  const close = async (p: Position) => {
    const m = markets.find((x) => x.symbol === p.symbol);
    try {
      await ex.source.placeOrder(
        m?.status === 'open'
          ? { symbol: p.symbol, side: 'sell', type: 'market', qty: p.qty, tif: 'ioc' }
          : { symbol: p.symbol, side: 'sell', type: 'limit', qty: p.qty, price: p.last ?? p.avgPx, tif: 'gtc' },
      );
    } catch (err) {
      toast.error(errorMessage(t, err instanceof ExchangeError ? err.code : 'exchange_unavailable'));
    }
  };
  if (!positions.length) return <EmptyState title={t('positions.empty', { defaultValue: 'No positions yet' })} />;
  return (
    <>
      <ShareTradeDialog target={share} onClose={() => setShare(null)} />
      <table className="w-full">
        <thead>
          <tr className="border-b border-site-border">
            <th className={TH}>{t('col.symbol', { defaultValue: 'Symbol' })}</th>
            <th className={`${TH} text-end`}>{t('col.qty', { defaultValue: 'Qty' })}</th>
            <th className={`${TH} text-end`}>{t('col.avg', { defaultValue: 'Avg' })}</th>
            <th className={`${TH} hidden text-end sm:table-cell`}>{t('col.last', { defaultValue: 'Last' })}</th>
            <th className={`${TH} text-end`}>{t('col.pnl', { defaultValue: 'P&L' })}</th>
            <th className={TH}>
              <span className="sr-only">{t('col.actions', { defaultValue: 'Actions' })}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {positions.map((p) => (
            <tr key={p.symbol} className="border-b border-site-border">
              <td className={TD}>{p.symbol}</td>
              <td className={`${TD} text-end`}>{formatDec(p.qty, qdOf(p.symbol, markets))}</td>
              <td className={`${TD} text-end`}>{formatDec(p.avgPx, 2)}</td>
              <td className={`${TD} hidden text-end sm:table-cell`}>{formatDec(p.last, 2)}</td>
              <td className={`${TD} text-end ${toneOf(p.unrealizedPnl)}`}>
                <Num>{formatDec(p.unrealizedPnl, 2, { signed: true })}</Num>
              </td>
              <td className={`${TD} whitespace-nowrap text-end`}>
                <Button size="xs" variant="ghost" onClick={() => setShare({ kind: 'open', symbol: p.symbol })}>
                  {t('share.action', { defaultValue: 'Share' })}
                </Button>{' '}
                <Button size="xs" onClick={() => close(p)}>
                  {t('positions.close', { defaultValue: 'Close' })}
                </Button>
              </td>
            </tr>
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
  if (!orders.length) return <EmptyState title={t('orders.empty', { defaultValue: 'No open orders' })} />;
  return (
    <table className="w-full">
      <thead>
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
      </thead>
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
  if (!fills.length) return <EmptyState title={t('fills.empty', { defaultValue: 'No fills yet' })} />;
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
      <table className="w-full">
        <thead>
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
        </thead>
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
  if (!news.length) return <EmptyState title={t('news.empty', { defaultValue: 'No news yet' })} />;
  return (
    <ul>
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
