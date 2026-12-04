/**
 * Trade-share cards (R10), the pure half: FIFO round trips (partial fills, several entries, fees in the P&L), the open
 * position left over, the sign rule at exactly zero, the chart bucket and the mini chart's geometry.
 */
import { describe, expect, it } from 'vitest';
import {
  bpToPct,
  centsToDec,
  chartInterval,
  decToUnits,
  divRound,
  holdLabel,
  matchFifo,
  openResult,
  pnlTone,
  sparkGeometry,
  thinPoints,
  type ShareFill,
} from '@/lib/exchange/trade-share';

let seq = 0;
const fill = (
  side: 'buy' | 'sell',
  orderId: string,
  px: number,
  qty: number,
  fee = 0,
  ts = ++seq * 1000,
): ShareFill => ({
  id: String(seq),
  orderId,
  side,
  px: BigInt(px),
  qty: BigInt(qty),
  fee: BigInt(fee),
  ts,
});

describe('matchFifo', () => {
  it('prices a simple round trip net of both fees', () => {
    const { closed } = matchFifo([fill('buy', 'b1', 10_000, 10, 100), fill('sell', 's1', 11_000, 10, 110)], 0);
    const t = closed.get('s1')!;
    expect(t.qty).toBe(10n);
    expect(t.entryPx).toBe(10_000n);
    expect(t.exitPx).toBe(11_000n);
    // (1100.00 - 1000.00) - 1.00 - 1.10
    expect(t.pnl).toBe(9_790n);
    // over a cost of 1000.00 + 1.00
    expect(t.pnlBp).toBe(978);
  });

  it('treats the partial fills of one sell order as one round trip', () => {
    const { closed } = matchFifo(
      [fill('buy', 'b1', 10_000, 10), fill('sell', 's1', 11_000, 4, 44), fill('sell', 's1', 11_100, 6, 67)],
      0,
    );
    expect(closed.size).toBe(1);
    const t = closed.get('s1')!;
    expect(t.qty).toBe(10n);
    expect(t.exitPx).toBe(11_060n);
    expect(t.pnl).toBe(110_600n - 100_000n - 44n - 67n);
  });

  it('matches several entries oldest first and prorates the buy fee it takes', () => {
    const fills = [fill('buy', 'b1', 10_000, 5, 0), fill('buy', 'b2', 12_000, 5, 60), fill('sell', 's1', 13_000, 7, 0)];
    const { closed, open, scale } = matchFifo(fills, 0);
    const t = closed.get('s1')!;
    // 5 @ 100.00 and 2 @ 120.00
    expect(t.entryPx).toBe(divRound(74_000n, 7n));
    // 2/5 of the second lot's 0.60 fee
    expect(t.pnl).toBe(91_000n - 74_000n - 24n);
    expect(t.entryAt).toBe(fills[0]!.ts);
    expect(t.exitAt).toBe(fills[2]!.ts);

    const o = openResult(open, 12_500n, scale, 99_000)!;
    expect(o.qty).toBe(3n);
    expect(o.entryPx).toBe(12_000n);
    expect(o.exitPx).toBe(12_500n);
    expect(o.pnl).toBe(1_500n - 36n);
    expect(o.pnlBp).toBe(406);
    expect(o.entryAt).toBe(fills[1]!.ts);
    expect(o.exitAt).toBe(99_000);
  });

  it('handles fractional quantities (crypto, 4 decimals)', () => {
    const { closed } = matchFifo([fill('buy', 'b', 20_000, 5_000), fill('sell', 's', 22_000, 5_000)], 4);
    expect(closed.get('s')!.pnl).toBe(1_000n);
    expect(closed.get('s')!.pnlBp).toBe(1_000);
  });

  it('leaves out a sell it cannot match to a buy', () => {
    const { closed } = matchFifo([fill('buy', 'b', 10_000, 2), fill('sell', 's', 11_000, 3)], 0);
    expect(closed.has('s')).toBe(false);
  });

  it('orders by time, not by input order', () => {
    const buy = fill('buy', 'b', 10_000, 1);
    const sell = fill('sell', 's', 9_000, 1);
    const { closed } = matchFifo([sell, buy], 0);
    expect(closed.get('s')!.pnl).toBe(-1_000n);
    expect(closed.get('s')!.pnlBp).toBe(-1_000);
  });

  it('is flat with no open position after a full close', () => {
    const { open, scale } = matchFifo([fill('buy', 'b', 10_000, 2), fill('sell', 's', 10_000, 2)], 0);
    expect(openResult(open, 10_000n, scale, 0)).toBeNull();
  });
});

describe('the sign rule', () => {
  it('is a gain at exactly zero and a loss below it', () => {
    expect(pnlTone(0)).toBe('gain');
    expect(pnlTone(1)).toBe('gain');
    expect(pnlTone(-1)).toBe('loss');
    expect(bpToPct(0)).toBe('+0.00');
    expect(bpToPct(-5)).toBe('-0.05');
    expect(bpToPct(1234)).toBe('+12.34');
  });

  it('marks a break-even trade before fees as a loss after them', () => {
    const { closed } = matchFifo([fill('buy', 'b', 10_000, 1, 10), fill('sell', 's', 10_000, 1, 10)], 0);
    expect(closed.get('s')!.pnl).toBe(-20n);
    expect(pnlTone(closed.get('s')!.pnlBp)).toBe('loss');
  });
});

describe('helpers', () => {
  it('rounds half away from zero', () => {
    expect(divRound(5n, 2n)).toBe(3n);
    expect(divRound(-5n, 2n)).toBe(-3n);
    expect(divRound(4n, 3n)).toBe(1n);
  });

  it('formats cents and parses decimals', () => {
    expect(centsToDec(12_345n)).toBe('123.45');
    expect(centsToDec(-5n)).toBe('-0.05');
    expect(decToUnits('182.44', 2)).toBe(18_244n);
    expect(decToUnits('0.25', 4)).toBe(2_500n);
    expect(decToUnits('-1.5', 2)).toBe(-150n);
  });

  it('picks 1m, 5m or 1h buckets from the hold', () => {
    expect(chartInterval(3 * 3_600_000)).toBe('1m');
    expect(chartInterval(3 * 3_600_000 + 1)).toBe('5m');
    expect(chartInterval(2 * 86_400_000)).toBe('5m');
    expect(chartInterval(2 * 86_400_000 + 1)).toBe('1h');
  });

  it('labels a hold', () => {
    expect(holdLabel(45 * 60_000)).toBe('45m');
    expect(holdLabel(200 * 60_000)).toBe('3h 20m');
    expect(holdLabel(52 * 3_600_000)).toBe('2d 4h');
  });

  it('thins a series to the cap and keeps both ends', () => {
    const pts = Array.from({ length: 500 }, (_, i) => [i, i] as [number, number]);
    const out = thinPoints(pts, 120);
    expect(out).toHaveLength(120);
    expect(out[0]).toEqual([0, 0]);
    expect(out[119]).toEqual([499, 499]);
  });

  it('keeps both markers inside the box even off the candle range', () => {
    const g = sparkGeometry(
      [
        [10, 100],
        [20, 110],
      ],
      { t: 0, px: 90 },
      { t: 30, px: 130 },
      200,
      60,
    );
    for (const p of [g.entry, g.exit]) {
      expect(p.x).toBeGreaterThanOrEqual(0);
      expect(p.x).toBeLessThanOrEqual(200);
      expect(p.y).toBeGreaterThanOrEqual(0);
      expect(p.y).toBeLessThanOrEqual(60);
    }
    expect(g.d.startsWith('M')).toBe(true);
    // The exit is the highest price, so it sits at the top padding.
    expect(g.exit.y).toBe(6);
  });
});
