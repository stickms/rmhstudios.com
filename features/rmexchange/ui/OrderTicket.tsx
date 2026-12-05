/**
 * The order ticket: side, type, quantity, price, time in force, post-only, the fee estimate from the tier
 * table, and one primary submit. Validation mirrors the engine's: price on the tick, quantity within
 * qtyDecimals. The fee estimate assumes maker for a resting limit and taker for anything that crosses.
 * A sell beyond the holding opens a short: the ticket says so and previews its margin (spec "Shorting and
 * margin"); a buy against a short is labelled a cover.
 */
import { useEffect, useId, useRef, useState, type FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { PRICE_DECIMALS, checkPrice, checkQty, formatDec, fromUnits, toUnits } from '@features/rmexchange/engine/decimal';
import { FEE_TIERS, estimateFee, formatRate, type Liquidity } from '@features/rmexchange/engine/fees';
import { shortPreview } from '@features/rmexchange/engine/margin';
import { ExchangeError, type OrderKind, type TimeInForce } from '@features/rmexchange/engine/types';
import { selectEquity, selectShortValue } from '@features/rmexchange/engine/live-account';
import { useExchange, useExchangeStore, useMarket, useTicket, Num } from './context';
import { errorMessage } from './errors';
import { MarginBanner } from './Margin';

export function OrderTicket({ onSubmitted }: { onSubmitted?: () => void }) {
  const { t } = useTranslation('rmexchange');
  const ex = useExchangeStore();
  const symbol = useExchange((s) => s.symbol);
  const market = useMarket(symbol);
  const tk = useExchange((s) => s.tickers[symbol]);
  const tier = useExchange((s) => s.account?.feeTier ?? 0);
  const account = useExchange((s) => s.account);
  const liveEq = useExchange(selectEquity);
  const liveShorts = useExchange(selectShortValue);
  const held = useExchange((s) => s.account?.positions.find((p) => p.symbol === symbol)?.qty ?? '0');
  const { side, setSide, price, setPrice, qty, setQty, focusRev } = useTicket();
  const [type, setType] = useState<OrderKind>('limit');
  const [tif, setTif] = useState<TimeInForce>('gtc');
  const [postOnly, setPostOnly] = useState(false);
  const [busy, setBusy] = useState(false);
  const qtyRef = useRef<HTMLInputElement>(null);
  const id = useId();

  useEffect(() => {
    if (focusRev) qtyRef.current?.focus();
  }, [focusRev]);

  // A price typed for one symbol means nothing for the next.
  useEffect(() => {
    setPrice('');
  }, [symbol, setPrice]);

  const qd = market?.qtyDecimals ?? 0;
  const tick = market?.tickSize ?? '0.01';
  const qtyCheck = qty ? checkQty(qty, qd) : null;
  const touch = side === 'buy' ? tk?.ask : tk?.bid;
  // An empty limit price means the touch shown as its placeholder.
  const limitPx = price || touch || '';
  const priceCheck = type === 'limit' && limitPx ? checkPrice(limitPx, tick) : null;
  const effPrice = type === 'limit' ? limitPx : (touch ?? '');
  const pxUnits = toUnits(effPrice || '0', PRICE_DECIMALS) ?? 0;
  const touchUnits = touch ? (toUnits(touch, PRICE_DECIMALS) ?? 0) : null;
  const crosses =
    type === 'market' || (touchUnits !== null && (side === 'buy' ? pxUnits >= touchUnits : pxUnits <= touchUnits));
  const liquidity: Liquidity = crosses ? 'taker' : 'maker';
  const fee =
    market && qtyCheck?.ok && effPrice
      ? estimateFee({ kind: market.kind, tier, liquidity, price: effPrice, qty, qtyDecimals: qd })
      : null;
  // Before a quantity is typed, the rate itself: per share for stocks, of notional for crypto.
  const tierRates = FEE_TIERS[Math.max(0, Math.min(FEE_TIERS.length - 1, tier))];
  const rate = market
    ? market.kind === 'stock'
      ? t('ticket.ratePerShare', { defaultValue: '{{rate}} / share', rate: formatRate('stock', tierRates.stock[liquidity]) })
      : t('ticket.rateOfNotional', { defaultValue: '{{rate}} of notional', rate: formatRate('crypto', tierRates.crypto[liquidity]) })
    : '–';
  const heldUnits = toUnits(held, qd) ?? 0;
  const qtyUnits = qtyCheck?.ok ? qtyCheck.units : 0;
  // The short part fills no higher than the better of the limit and the bid; size the preview there.
  const bidUnits = tk?.bid ? (toUnits(tk.bid, PRICE_DECIMALS) ?? 0) : 0;
  const marginPx = type === 'limit' ? Math.max(pxUnits, bidUnits) : bidUnits;
  const short =
    side === 'sell' && qtyUnits > 0
      ? shortPreview({
          qtyUnits,
          priceCents: marginPx,
          heldUnits,
          qtyDecimals: qd,
          // At live prices: the snapshot's equity and shorts' value are as of the member's last trade.
          account: account && { ...account, equity: liveEq ?? account.equity, shortValue: liveShorts ?? account.shortValue },
        })
      : null;
  const opensShort = Boolean(short && short.shortUnits > 0);
  const noMargin = opensShort && !short!.enough;
  const covers = side === 'buy' && heldUnits < 0;
  const valid =
    Boolean(qtyCheck?.ok) && (type === 'market' || Boolean(priceCheck?.ok)) && !(postOnly && crosses) && !noMargin;

  const submit = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!valid || busy || !market) return;
    setBusy(true);
    try {
      const o = await ex.source.placeOrder({
        symbol,
        side,
        type,
        qty,
        ...(type === 'limit' ? { price: limitPx } : {}),
        tif: type === 'market' ? 'ioc' : tif,
        ...(type === 'limit' && postOnly ? { postOnly: true } : {}),
      });
      toast.success(
        o.status === 'filled'
          ? t('ticket.filled', { defaultValue: 'Filled: {{side}} {{qty}} {{symbol}}', side: side === 'buy' ? t('ticket.buy', { defaultValue: 'Buy' }) : t('ticket.sell', { defaultValue: 'Sell' }), qty, symbol })
          : o.status === 'open'
            ? t('ticket.placed', { defaultValue: 'Order placed' })
            : t('ticket.notFilled', { defaultValue: 'Nothing filled; the order was cancelled' }),
      );
      onSubmitted?.();
    } catch (err) {
      toast.error(errorMessage(t, err instanceof ExchangeError ? err.code : 'exchange_unavailable'));
    } finally {
      setBusy(false);
    }
  };

  const sideLabel =
    side === 'buy'
      ? covers
        ? t('ticket.cover', { defaultValue: 'Cover' })
        : t('ticket.buy', { defaultValue: 'Buy' })
      : opensShort
        ? heldUnits > 0
          ? t('ticket.sellAndShort', { defaultValue: 'Sell & short' })
          : t('ticket.short', { defaultValue: 'Short' })
        : t('ticket.sell', { defaultValue: 'Sell' });
  const submitLabel = valid
    ? type === 'limit'
      ? t('ticket.submitLimit', { defaultValue: '{{side}} {{qty}} {{symbol}} @ {{price}}', side: sideLabel, qty, symbol, price: formatDec(limitPx, 2) })
      : t('ticket.submitMarket', { defaultValue: '{{side}} {{qty}} {{symbol}} at market', side: sideLabel, qty, symbol })
    : t('ticket.submitIdle', { defaultValue: '{{side}} {{symbol}}', side: sideLabel, symbol });

  return (
    <form
      onSubmit={submit}
      aria-label={t('ticket.title', { defaultValue: 'Order ticket' })}
      data-rmx-ticket=""
      className="flex flex-col gap-3 px-3 py-3"
    >
      <MarginBanner />
      <div role="group" aria-label={t('ticket.side', { defaultValue: 'Side' })} className="grid grid-cols-2 gap-2">
        <Button
          type="button"
          aria-pressed={side === 'buy'}
          onClick={() => setSide('buy')}
          className={side === 'buy' ? 'border-site-success text-site-success' : 'text-site-text-muted'}
        >
          {t('ticket.buy', { defaultValue: 'Buy' })}
        </Button>
        <Button
          type="button"
          aria-pressed={side === 'sell'}
          onClick={() => setSide('sell')}
          className={side === 'sell' ? 'border-site-danger text-site-danger' : 'text-site-text-muted'}
        >
          {t('ticket.sellShort', { defaultValue: 'Sell / Short' })}
        </Button>
      </div>
      <div className="grid grid-cols-2 gap-2">
        <label className="flex flex-col gap-1">
          <span className="t-meta text-site-text-muted">{t('ticket.type', { defaultValue: 'Type' })}</span>
          <Select controlSize="sm" value={type} onChange={(e) => setType(e.target.value as OrderKind)}>
            <option value="limit">{t('ticket.limit', { defaultValue: 'Limit' })}</option>
            <option value="market">{t('ticket.market', { defaultValue: 'Market' })}</option>
          </Select>
        </label>
        <label className="flex flex-col gap-1">
          <span className="t-meta text-site-text-muted">{t('ticket.tif', { defaultValue: 'Time in force' })}</span>
          <Select controlSize="sm" value={type === 'market' ? 'ioc' : tif} disabled={type === 'market'} onChange={(e) => setTif(e.target.value as TimeInForce)}>
            <option value="gtc">{t('ticket.gtc', { defaultValue: 'GTC' })}</option>
            <option value="ioc">{t('ticket.ioc', { defaultValue: 'IOC' })}</option>
            <option value="day">{t('ticket.day', { defaultValue: 'Day' })}</option>
          </Select>
        </label>
      </div>
      <div className="grid grid-cols-2 gap-2">
        <label className="flex flex-col gap-1">
          <span className="t-meta text-site-text-muted">{t('ticket.qty', { defaultValue: 'Quantity' })}</span>
          <Input
            ref={qtyRef}
            inputMode="decimal"
            autoComplete="off"
            value={qty}
            onChange={(e) => setQty(e.target.value)}
            aria-invalid={qtyCheck && !qtyCheck.ok ? true : undefined}
            aria-describedby={`${id}-qty`}
            className="h-9 tabular-nums pointer-coarse:h-11"
          />
        </label>
        <label className="flex flex-col gap-1">
          <span className="t-meta text-site-text-muted">{t('ticket.price', { defaultValue: 'Price' })}</span>
          <Input
            inputMode="decimal"
            autoComplete="off"
            value={type === 'market' ? '' : price}
            placeholder={type === 'market' ? t('ticket.atMarket', { defaultValue: 'Market' }) : (touch ?? '')}
            disabled={type === 'market'}
            onChange={(e) => setPrice(e.target.value)}
            aria-invalid={priceCheck && !priceCheck.ok ? true : undefined}
            aria-describedby={`${id}-px`}
            className="h-9 tabular-nums pointer-coarse:h-11"
          />
        </label>
      </div>
      <div className="t-meta min-h-4 text-site-danger" aria-live="polite">
        <span id={`${id}-qty`}>
          {qtyCheck && !qtyCheck.ok
            ? qd === 0
              ? t('ticket.qtyWhole', { defaultValue: 'Whole shares only.' })
              : t('ticket.qtyDecimals', { defaultValue: 'Up to {{n}} decimal places.', n: qd })
            : ''}
        </span>
        <span id={`${id}-px`}>
          {priceCheck && !priceCheck.ok ? t('ticket.priceTick', { defaultValue: 'Price must be a multiple of {{tick}}.', tick }) : ''}
          {postOnly && crosses && type === 'limit' ? t('ticket.wouldCross', { defaultValue: 'Post-only would cross the book.' }) : ''}
        </span>
      </div>
      <label className="t-body flex items-center gap-2 pointer-coarse:min-h-11">
        <Checkbox checked={postOnly} disabled={type === 'market'} onChange={(e) => setPostOnly(e.target.checked)} />
        {t('ticket.postOnly', { defaultValue: 'Post-only' })}
      </label>
      {opensShort && short && (
        <div data-rmx-short-preview="" className="t-meta flex flex-col gap-1 rounded-site-sm border border-site-danger/40 px-2.5 py-2 tabular-nums">
          <p className="text-site-text">
            {heldUnits > 0
              ? t('ticket.flipNote', {
                  defaultValue: 'Sells your {{held}} and opens a short of {{short}}.',
                  held: formatDec(held, qd),
                  short: fromUnits(short.shortUnits, qd),
                })
              : t('ticket.shortNote', {
                  defaultValue: 'Opens a short of {{short}}.',
                  short: fromUnits(short.shortUnits, qd),
                })}
          </p>
          <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-0.5 text-site-text-muted">
            <dt>{t('ticket.marginRequired', { defaultValue: 'Margin required (50%)' })}</dt>
            <dd className={`text-end ${noMargin ? 'text-site-danger' : 'text-site-text'}`}>
              <Num>{formatDec(fromUnits(short.required, PRICE_DECIMALS), 2)}</Num>
            </dd>
            <dt>{t('ticket.marginAvailable', { defaultValue: 'Free cash' })}</dt>
            <dd className="text-end text-site-text">
              <Num>{formatDec(fromUnits(short.available, PRICE_DECIMALS), 2)}</Num>
            </dd>
            <dt>{t('ticket.marginLocked', { defaultValue: 'Locked until covered' })}</dt>
            <dd className="text-end text-site-text">
              <Num>{formatDec(fromUnits(short.locked, PRICE_DECIMALS), 2)}</Num>
            </dd>
            <dt>{t('ticket.buyInAt', { defaultValue: 'Bought in near' })}</dt>
            <dd className="text-end text-site-text">
              <Num>{short.buyInPx !== null ? formatDec(fromUnits(short.buyInPx, PRICE_DECIMALS), 2) : '–'}</Num>
            </dd>
          </dl>
          {noMargin && (
            <p className="text-site-danger">
              {t('ticket.noMargin', { defaultValue: 'Not enough free cash for this short’s margin.' })}
            </p>
          )}
        </div>
      )}
      <dl className="t-meta flex items-baseline justify-between gap-3 tabular-nums text-site-text-muted">
        <dt>{t('ticket.estFee', { defaultValue: 'Est. fee ({{liq}}, tier {{tier}})', liq: liquidity === 'maker' ? t('ticket.maker', { defaultValue: 'maker' }) : t('ticket.taker', { defaultValue: 'taker' }), tier })}</dt>
        <dd className="text-end text-site-text">{fee ? formatDec(fee, 2) : rate}</dd>
      </dl>
      <Button type="submit" variant="primary" disabled={!valid} loading={busy} className="w-full">
        {submitLabel}
      </Button>
    </form>
  );
}
