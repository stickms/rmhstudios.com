import { describe, expect, it, vi } from 'vitest';
import { DEFAULT_TRADER_SETTINGS, LIQUIDITY_SHARE, assignTiers, clampTraderSettings, llmBudget } from '../config';
import { designPrompt, designStrategies, planRoster, syncRoster, type PlannerDeps } from '../planner.server';
import { NOW, account, alwaysBuy, fakeExchange, fakeRepo, market, silentLog, trader } from './fakes';

const ids = (n: number, p = 'b') => Array.from({ length: n }, (_, i) => `${p}${i}`);
const S = { ...DEFAULT_TRADER_SETTINGS, enabled: true };

const momentum = JSON.stringify({
  ...alwaysBuy,
  kind: 'momentum',
  tradeProb: undefined,
  lookbackMin: 10,
  thresholdPct: 1,
});

function deps(repo: PlannerDeps['repo'], over: Partial<PlannerDeps> = {}): PlannerDeps {
  return {
    repo,
    ex: fakeExchange([market('PEAR'), market('RMHC', 'open', 'crypto')]),
    now: () => NOW,
    log: silentLog,
    llm: vi.fn(async () => momentum),
    ...over,
  };
}

describe('roster', () => {
  it('enrolls the pool share plus the personas, meets the tier mix and the liquidity share', () => {
    const roster = planRoster(S, [...ids(40), ...ids(5, 'p')], ids(5, 'p'));
    // 35% of the 40 pool bots, plus 5 personas.
    expect(roster).toHaveLength(14 + 5);
    const tiers = roster.reduce<Record<string, number>>((m, r) => ({ ...m, [r.tier]: (m[r.tier] ?? 0) + 1 }), {});
    // 19 bots at 50/35/15: 9.5, 6.65, 2.85 -> 9, 7, 3 by largest remainder.
    expect(tiers).toEqual({ sloppy: 9, average: 7, skilled: 3 });
    expect(roster.filter((r) => r.liquidity).length / roster.length).toBeGreaterThanOrEqual(0.3);
    expect(roster.filter((r) => r.poster).map((r) => r.botId)).toEqual(['p0', 'p1', 'p2']);
    expect(roster.filter((r) => r.persona)).toHaveLength(5);
  });

  it('is stable: the same pool picks the same bots and tiers every time', () => {
    const a = planRoster(S, ids(30), []);
    const b = planRoster(S, [...ids(30)].reverse(), []);
    expect(new Set(a.map((r) => `${r.botId}:${r.tier}`))).toEqual(new Set(b.map((r) => `${r.botId}:${r.tier}`)));
  });

  it('assigns tiers by largest remainder', () => {
    // 3 bots at 50/35/15: 1.5, 1.05, 0.45 -> 1, 1, 0, and the spare bot goes to the largest remainder (sloppy).
    const counts = [...assignTiers(ids(3), S).values()].reduce<Record<string, number>>(
      (m, t) => ({ ...m, [t]: (m[t] ?? 0) + 1 }),
      {},
    );
    expect(counts).toEqual({ sloppy: 2, average: 1 });
    expect(Math.ceil(10 * LIQUIDITY_SHARE)).toBe(4);
  });

  it('falls back to the default tier mix when the saved mix does not sum to 100', () => {
    const c = clampTraderSettings({ ...S, tierSloppyPct: 90, tierAveragePct: 90 });
    expect([c.tierSloppyPct, c.tierAveragePct, c.tierSkilledPct]).toEqual([50, 35, 15]);
  });

  it('retires pool bots that left the share and cancels their orders', async () => {
    const repo = fakeRepo([trader('gone'), trader('p0', { persona: true })], { ...S, sharePct: 0, personas: 1 }, [
      'p0',
      'gone',
    ]);
    const d = deps(repo);
    await syncRoster(d, await repo.loadSettings());
    expect(repo.rows.map((r) => r.botId)).toEqual(['p0']);
    expect(d.ex.cancelAll).toHaveBeenCalledWith('gone');
  });

  it('retires a persona past the count and drops a banned one (gone from the pool) with its strategy', async () => {
    const strat = { strategy: alwaysBuy, poster: true };
    const repo = fakeRepo(
      [
        trader('p0', { persona: true, ...strat }),
        trader('p1', { persona: true, ...strat }),
        trader('p2', { persona: true, ...strat }),
      ],
      { ...S, sharePct: 0, personas: 1 },
      // p2 is banned, so the pool no longer lists it.
      ['p0', 'p1'],
    );
    const d = deps(repo);
    await syncRoster(d, await repo.loadSettings());
    expect(repo.rows.map((r) => r.botId)).toEqual(['p0']);
    expect(d.ex.cancelAll).toHaveBeenCalledWith('p1');
    expect(d.ex.cancelAll).toHaveBeenCalledWith('p2');
  });
});

describe('strategy design', () => {
  it('designs a strategy from the LLM and stores the validated config', async () => {
    const repo = fakeRepo([trader('a')]);
    const d = deps(repo);
    expect(await designStrategies(d, S, 1)).toBe(1);
    expect(repo.rows[0]!.strategyKind).toBe('momentum');
    expect(repo.rows[0]!.strategyDay).toBe('2026-12-04');
  });

  it('forces the liquidity role to rest orders', async () => {
    const repo = fakeRepo([trader('a', { liquidity: true })]);
    await designStrategies(deps(repo), S, 1);
    expect((repo.rows[0]!.strategy as { orderStyle: string }).orderStyle).toBe('resting_limit');
  });

  it('never calls the LLM past the daily budget; new bots get the safe fallback instead', async () => {
    const rows = ids(5).map((id) => trader(id));
    const repo = fakeRepo(rows, { llmCallsPerDay: 2 });
    const d = deps(repo);
    await designStrategies(d, await repo.loadSettings(), 5);
    expect(d.llm).toHaveBeenCalledTimes(2);
    expect(repo.llm.calls).toBe(2);
    expect(rows.every((r) => r.strategy !== null)).toBe(true);
    expect(rows.filter((r) => r.strategyKind === 'momentum')).toHaveLength(2);
  });

  it('defaults the budget to two calls per trader bot', () => {
    expect(llmBudget(S, 20)).toBe(40);
    expect(llmBudget({ ...S, llmCallsPerDay: 7 }, 20)).toBe(7);
  });

  it('revises at most once a day: a bot revised today is left alone', async () => {
    const repo = fakeRepo([trader('a', { strategy: JSON.parse(momentum), strategyDay: '2026-12-04' })]);
    const d = deps(repo);
    expect(await designStrategies(d, S, 1)).toBe(0);
    expect(d.llm).not.toHaveBeenCalled();
  });

  it('keeps a working strategy when the revision comes back as junk', async () => {
    const prev = JSON.parse(momentum);
    const repo = fakeRepo([trader('a', { strategy: prev, strategyKind: 'momentum', strategyDay: '2026-12-03' })]);
    await designStrategies(deps(repo, { llm: vi.fn(async () => '{"kind":"rm -rf"}') }), S, 1);
    expect(repo.rows[0]!.strategy).toEqual(prev);
    expect(repo.rows[0]!.strategyDay).toBe('2026-12-04');
  });

  it('waits for off-peak hours to revise, but designs a new bot at once', async () => {
    const peak = Date.UTC(2026, 11, 4, 7, 0); // Friday 07:00 UTC, DeepSeek peak
    const repo = fakeRepo([
      trader('old', { strategy: JSON.parse(momentum), strategyDay: '2026-12-03' }),
      trader('new'),
    ]);
    const d = deps(repo, { now: () => peak });
    expect(await designStrategies(d, S, 2)).toBe(1);
    expect(repo.rows[0]!.strategyDay).toBe('2026-12-03');
    expect(repo.rows[1]!.strategy).not.toBeNull();
  });
});

describe('designPrompt', () => {
  it('holds only public data, the bot persona and its own account', () => {
    const p = designPrompt({
      persona: 'THEME: coins.',
      tier: 'skilled',
      liquidity: true,
      markets: [market('PEAR')],
      stats: new Map([['PEAR', { last: '100.00', changePct: '1.20', volume: '5000' }]]),
      news: [{ id: '1', ts: NOW, symbols: ['PEAR'], headline: 'Pear beats estimates' }],
      account: account({ equity: '101000.00' }),
    });
    const text = `${p.system}\n${p.user}`;
    expect(text).toContain('PEAR');
    expect(text).toContain('Pear beats estimates');
    expect(text).toContain('101000.00');
    expect(text).toContain('passive_lp');
    expect(text).toMatch(/Short selling is not available/);
    // Nothing a member cannot see: no firm state, no hidden value, nobody else's account.
    expect(text).not.toMatch(/firm|true value|fundamental|seed|inventory of/i);
  });
});
