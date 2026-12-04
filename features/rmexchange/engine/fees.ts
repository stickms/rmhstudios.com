/**
 * The fee schedule (spec "Units", fees) for the ticket's estimate. Rates are integer micro-units as the
 * engine stores them: stocks in 1/10,000 cent per share, crypto in 1/100 bp of notional. Each fill's fee
 * rounds up to a whole cent; a buyer's notional rounds up. The engine's copy is config and can be re-tuned
 * per season; this one is display only, so the real fee is whatever the fill reports.
 */
import { PRICE_DECIMALS, fromUnits, toUnits } from './decimal';
import type { Dec, InstrumentKind } from './types';

export type Liquidity = 'maker' | 'taker';

export interface FeeTier {
  tier: number;
  /** Lower bound of the 30-day volume, whole RMHUSD. */
  minVolume: number;
  stock: { maker: number; taker: number };
  crypto: { maker: number; taker: number };
}

export const FEE_TIERS: readonly FeeTier[] = [
  { tier: 0, minVolume: 0, stock: { maker: 1000, taker: 4000 }, crypto: { maker: 500, taker: 1500 } },
  { tier: 1, minVolume: 1_000_000, stock: { maker: 500, taker: 3000 }, crypto: { maker: 300, taker: 1200 } },
  { tier: 2, minVolume: 10_000_000, stock: { maker: 0, taker: 2000 }, crypto: { maker: 100, taker: 800 } },
  { tier: 3, minVolume: 50_000_000, stock: { maker: 0, taker: 1000 }, crypto: { maker: 0, taker: 500 } },
];

/** Stock rate denominator: micro-units per cent. Crypto: micro-units per 1 (1/100 bp = 1e-6). */
const STOCK_PER_CENT = 10_000n;
const CRYPTO_PER_ONE = 1_000_000n;

const ceilDiv = (a: bigint, b: bigint) => (a + b - 1n) / b;

/** Notional in cents of `qtyUnits` at `priceCents`, rounded up (a buyer's debit). */
export function notionalCents(priceCents: number, qtyUnits: number, qtyDecimals: number): bigint {
  return ceilDiv(BigInt(priceCents) * BigInt(qtyUnits), 10n ** BigInt(qtyDecimals));
}

/** The fee, in cents, of one fill. */
export function feeCents(
  kind: InstrumentKind,
  tier: number,
  liquidity: Liquidity,
  priceCents: number,
  qtyUnits: number,
  qtyDecimals: number,
): bigint {
  const t = FEE_TIERS[Math.max(0, Math.min(FEE_TIERS.length - 1, tier))];
  if (kind === 'stock') {
    const rate = BigInt(t.stock[liquidity]);
    // per share: qty in shares is qtyUnits / 10^qtyDecimals
    return ceilDiv(rate * BigInt(qtyUnits), STOCK_PER_CENT * 10n ** BigInt(qtyDecimals));
  }
  const rate = BigInt(t.crypto[liquidity]);
  return ceilDiv(notionalCents(priceCents, qtyUnits, qtyDecimals) * rate, CRYPTO_PER_ONE);
}

/** The estimate the ticket shows, as a decimal string, or null when price or qty do not parse. */
export function estimateFee(args: {
  kind: InstrumentKind;
  tier: number;
  liquidity: Liquidity;
  price: Dec;
  qty: Dec;
  qtyDecimals: number;
}): Dec | null {
  const px = toUnits(args.price, PRICE_DECIMALS);
  const q = toUnits(args.qty, args.qtyDecimals);
  if (px === null || q === null || px <= 0 || q <= 0) return null;
  return fromUnits(Number(feeCents(args.kind, args.tier, args.liquidity, px, q, args.qtyDecimals)), PRICE_DECIMALS);
}

/** Display a rate: stocks "$0.0040 / share", crypto "0.15%". */
export function formatRate(kind: InstrumentKind, micro: number): string {
  if (kind === 'stock') return `$${(micro / 1_000_000).toFixed(4)}`;
  return `${(micro / 10_000).toFixed(2)}%`;
}

/** The tier a 30-day volume (whole RMHUSD) earns. */
export function tierForVolume(volume: number): number {
  let tier = 0;
  for (const t of FEE_TIERS) if (volume >= t.minVolume) tier = t.tier;
  return tier;
}
