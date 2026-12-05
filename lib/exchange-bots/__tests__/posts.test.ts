import { describe, expect, it, vi } from 'vitest';
import type { TradeSnapshot } from '@/lib/exchange/trade-share.server';
import { DEFAULT_TRADER_SETTINGS } from '../config';
import { cardBrief, numbersConsistent, pickTopic, posterDue, runPostTick, type PosterDeps } from '../posts.server';
import type { FillRow } from '../repo.server';
import { NOW, account, alwaysBuy, fakeExchange, fakeRepo, market, silentLog, trader } from './fakes';

const S = { ...DEFAULT_TRADER_SETTINGS, enabled: true };

const fill = (id: string, orderId: string, side: 'buy' | 'sell', px: string, qty: string, ts: number): FillRow => ({
  id,
  orderId,
  symbol: 'PEAR',
  side,
  px,
  qty,
  fee: '0.05',
  liquidity: 'taker',
  ts,
});

/** A real round trip: bought 10 at 100.00, sold 10 at 102.00 (order 9). */
const FILLS = [
  fill('1', '8', 'buy', '100.00', '10', NOW - 3_600_000),
  fill('2', '9', 'sell', '102.00', '10', NOW - 600_000),
];

const SNAP: TradeSnapshot = {
  seasonId: 1n,
  symbol: 'PEAR',
  status: 'closed',
  qty: 10n,
  qtyDecimals: 0,
  entryPx: 10_000n,
  exitPx: 10_200n,
  entryAt: new Date(NOW - 3_600_000),
  exitAt: new Date(NOW - 600_000),
  pnl: 1_990n,
  pnlBp: 199,
  chartInterval: '1m',
  chart: [],
};

function deps(over: Partial<PosterDeps> & { text?: string } = {}) {
  const repo = fakeRepo([trader('p', { poster: true, strategy: alwaysBuy })]);
  const ex = fakeExchange([market('PEAR')], { fills: async () => FILLS });
  const shares = {
    build: vi.fn(async () => ({ ok: true as const, snapshot: SNAP })),
    underCap: vi.fn(async () => true),
    insert: vi.fn(async () => 'post1'),
  };
  const d: PosterDeps = {
    repo,
    ex,
    shares,
    now: () => NOW,
    random: () => 0, // always due
    log: silentLog,
    write: vi.fn(async () => over.text ?? 'closed my PEAR swing, +1.99% and 19.90 after fees. not bad for a friday'),
    ...over,
  };
  return { d, repo, shares };
}

describe('pickTopic', () => {
  it('picks the newest round trip from the bot own fills, and not one already posted', () => {
    expect(pickTopic(FILLS, account(), [], new Set(), NOW, () => 0.9)).toEqual({
      kind: 'closed',
      symbol: 'PEAR',
      orderId: '9',
    });
    expect(pickTopic(FILLS, account(), [], new Set(['9']), NOW, () => 0.9)).toEqual({ kind: 'portfolio' });
  });

  it('never invents a trade: no fills and no positions means a portfolio check-in', () => {
    expect(pickTopic([], account(), [], new Set(), NOW, () => 0)).toEqual({ kind: 'portfolio' });
  });
});

describe('numbersConsistent', () => {
  const facts = cardBrief(SNAP).numbers;
  it('passes the card figures and small counts, fails any other number', () => {
    expect(numbersConsistent('+1.99% on PEAR, 19.90 after fees, held 50m, 2 coffees', facts)).toBe(true);
    expect(numbersConsistent('PEAR up 12% today, sold at 104.50', facts)).toBe(false);
    expect(numbersConsistent('made 5000 on PEAR', facts)).toBe(false);
  });
});

describe('runPostTick', () => {
  it('shares the real round trip as a card priced by the trade-share code', async () => {
    const { d, shares, repo } = deps();
    expect(await runPostTick(d, S)).toBe(1);
    expect(shares.build).toHaveBeenCalledWith('p', { kind: 'closed', symbol: 'PEAR', orderId: '9' });
    expect(shares.insert).toHaveBeenCalledWith('p', expect.any(String), SNAP);
    expect(repo.rows[0]!.state.shared).toEqual(['9']);
    expect(repo.rows[0]!.lastPostAt).not.toBeNull();
  });

  it('drops a post whose text names a number the facts do not hold', async () => {
    const { d, shares } = deps({ text: 'PEAR to 150 by friday, I made 40% this week' });
    expect(await runPostTick(d, S)).toBe(0);
    expect(shares.insert).not.toHaveBeenCalled();
  });

  it('posts a portfolio check-in without a card when the trade cannot be priced', async () => {
    const { d, shares } = deps({ text: 'quiet day, still flat on the season' });
    shares.build.mockResolvedValueOnce({ ok: false, status: 422, code: 'history_unavailable' } as never);
    expect(await runPostTick(d, S)).toBe(1);
    expect(shares.insert).toHaveBeenCalledWith('p', 'quiet day, still flat on the season', null);
    const brief = (d.write as ReturnType<typeof vi.fn>).mock.calls[0]![2] as string;
    expect(brief).toContain('100000.00');
  });

  it('respects the share cap', async () => {
    const { d, shares } = deps({ text: 'quiet day' });
    shares.underCap.mockResolvedValue(false);
    await runPostTick(d, S);
    expect(shares.build).not.toHaveBeenCalled();
    expect(shares.insert).toHaveBeenCalledWith('p', 'quiet day', null);
  });

  it('writes nothing when the kill switch is off, in peak hours, or past the LLM budget', async () => {
    const a = deps();
    expect(await runPostTick(a.d, { ...S, enabled: false })).toBe(0);
    const b = deps({ now: () => Date.UTC(2026, 11, 4, 7, 0) });
    expect(await runPostTick(b.d, S)).toBe(0);
    const c = deps();
    expect(await runPostTick(c.d, { ...S, llmCallsPerDay: 1 })).toBe(1);
    c.repo.rows[0]!.lastPostAt = null;
    expect(await runPostTick(c.d, { ...S, llmCallsPerDay: 1 })).toBe(0);
    expect(c.d.write).toHaveBeenCalledTimes(1);
  });

  it('paces posts: never two within the minimum gap', () => {
    expect(posterDue(trader('p', { lastPostAt: new Date(NOW - 10 * 60_000) }), NOW, 0)).toBe(false);
    expect(posterDue(trader('p'), NOW, 0)).toBe(true);
    expect(posterDue(trader('p'), NOW, 0.5)).toBe(false);
  });
});
