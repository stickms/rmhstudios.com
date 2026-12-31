/**
 * What the order ticket makes of what is in it: the checks, the fee estimate, the short's preview and whether the order
 * may be sent. `OrderTicket.tsx` draws from this; the screen in Rust has the same sums
 * (`web-rs/games/rmexchange/src/engine/ticket.rs`), held to these by `pnpm games:traces rmexchange`.
 */
import { PRICE_DECIMALS, checkPrice, checkQty, toUnits } from './decimal';
import { FEE_TIERS, estimateFee, formatRate, type Liquidity } from './fees';
import { shortPreview } from './margin';
import type { Account, Dec, Market, NewOrderRequest, OrderKind, Side, TimeInForce } from './types';

export interface TicketForm {
  side: Side;
  type: OrderKind;
  tif: TimeInForce;
  postOnly: boolean;
  price: string;
  qty: string;
}

export interface TicketAround {
  symbol: string;
  market: Pick<Market, 'kind' | 'tickSize' | 'qtyDecimals'> | undefined;
  bid: Dec | null | undefined;
  ask: Dec | null | undefined;
  tier: number;
  /** The account with `equity` and `shortValue` at live prices. */
  account: Pick<Account, 'equity' | 'shortValue' | 'available' | 'cash' | 'reserved'> | null;
  held: Dec;
}

export function ticketMath(form: TicketForm, around: TicketAround) {
  const { side, type, tif, postOnly, price, qty } = form;
  const { symbol, market, tier, account, held, bid, ask } = around;
  const qd = market?.qtyDecimals ?? 0;
  const tick = market?.tickSize ?? '0.01';
  const qtyCheck = qty ? checkQty(qty, qd) : null;
  const touch = side === 'buy' ? ask : bid;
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
  const tierRates = FEE_TIERS[Math.max(0, Math.min(FEE_TIERS.length - 1, tier))]!;
  const rate = market ? formatRate(market.kind, tierRates[market.kind][liquidity]) : null;
  const heldUnits = toUnits(held, qd) ?? 0;
  const qtyUnits = qtyCheck?.ok ? qtyCheck.units : 0;
  // The short part fills no higher than the better of the limit and the bid; size the preview there.
  const bidUnits = bid ? (toUnits(bid, PRICE_DECIMALS) ?? 0) : 0;
  const marginPx = type === 'limit' ? Math.max(pxUnits, bidUnits) : bidUnits;
  const short =
    side === 'sell' && qtyUnits > 0
      ? shortPreview({ qtyUnits, priceCents: marginPx, heldUnits, qtyDecimals: qd, account })
      : null;
  const opensShort = Boolean(short && short.shortUnits > 0);
  const noMargin = opensShort && !short!.enough;
  const covers = side === 'buy' && heldUnits < 0;
  const valid =
    Boolean(qtyCheck?.ok) && (type === 'market' || Boolean(priceCheck?.ok)) && !(postOnly && crosses) && !noMargin;
  const request: NewOrderRequest | null =
    valid && market
      ? {
          symbol,
          side,
          type,
          qty,
          ...(type === 'limit' ? { price: limitPx } : {}),
          tif: type === 'market' ? 'ioc' : tif,
          ...(type === 'limit' && postOnly ? { postOnly: true } : {}),
        }
      : null;
  return {
    qd,
    tick,
    qtyCheck,
    touch,
    limitPx,
    priceCheck,
    crosses,
    liquidity,
    fee,
    rate,
    heldUnits,
    short,
    opensShort,
    noMargin,
    covers,
    valid,
    request,
  };
}
