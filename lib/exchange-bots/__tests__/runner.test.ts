import { describe, expect, it } from 'vitest';
import { ExchangeUnavailableError } from '@/lib/exchange/client.server';
import { newWindows, runPass, type RunnerDeps } from '../runner.server';
import { NOW, alwaysBuy, fakeExchange, fakeRepo, market, silentLog, trader } from './fakes';

function deps(repo: RunnerDeps['repo'], ex: RunnerDeps['ex'], over: Partial<RunnerDeps> = {}): RunnerDeps {
  let t = NOW;
  return { repo, ex, now: () => t++, random: () => 0.1, log: silentLog, windows: newWindows(), ...over };
}

const bots = (n: number, strategy: object = alwaysBuy) =>
  Array.from({ length: n }, (_, i) => trader(`bot${i}`, { strategy, strategyKind: 'vibes' }));

describe('runPass', () => {
  it('does nothing while the kill switch is off', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const r = await runPass(deps(fakeRepo(bots(2), { enabled: false }), ex));
    expect(r).toEqual({ skipped: 'disabled' });
    expect(ex.place).not.toHaveBeenCalled();
  });

  it('skips the pass when rmx-server is down', async () => {
    const ex = fakeExchange([], {
      markets: async () => {
        throw new ExchangeUnavailableError('upstream 502');
      },
    });
    expect(await runPass(deps(fakeRepo(bots(2)), ex))).toEqual({ skipped: 'exchange_down' });
    expect(ex.place).not.toHaveBeenCalled();
  });

  it('skips the pass when every market is closed', async () => {
    const ex = fakeExchange([market('PEAR', 'closed'), market('RMHC', 'closed', 'crypto')]);
    expect(await runPass(deps(fakeRepo(bots(2)), ex))).toEqual({ skipped: 'market_closed' });
    expect(ex.place).not.toHaveBeenCalled();
  });

  it('trades open markets only: a closed stock waits while a coin trades', async () => {
    const ex = fakeExchange([market('PEAR', 'closed'), market('RMHC', 'open', 'crypto')]);
    const repo = fakeRepo(bots(1, { ...alwaysBuy, symbols: ['PEAR', 'RMHC'] }));
    const r = await runPass(deps(repo, ex));
    expect(r).toMatchObject({ orders: 1 });
    expect(ex.placed.map((p) => p.order.symbol)).toEqual(['RMHC']);
  });

  it('places orders as the bot itself and records them for /admin/bots', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const repo = fakeRepo(bots(1));
    await runPass(deps(repo, ex));
    expect(ex.placed[0]!.botId).toBe('bot0');
    expect(repo.rows[0]!.ordersToday).toBe(1);
    expect(repo.rows[0]!.equity).toBe('100000.00');
    expect(repo.rows[0]!.nextLookAt!.getTime()).toBeGreaterThan(NOW);
  });

  it('enforces the per-bot order rate across passes', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const repo = fakeRepo(bots(1), { botOrdersPerMin: 2 });
    const d = deps(repo, ex);
    for (let i = 0; i < 5; i++) {
      repo.rows[0]!.nextLookAt = null; // due every pass
      await runPass(d);
    }
    expect(ex.placed).toHaveLength(2);
  });

  it('enforces the global orders-per-minute cap across bots', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const repo = fakeRepo(bots(10), { globalOrdersPerMin: 3 });
    await runPass(deps(repo, ex));
    expect(ex.placed).toHaveLength(3);
  });

  it('stops when the member order limit refuses, as a member would after a 429', async () => {
    const ex = fakeExchange([market('PEAR')], { orderAllowed: async () => false });
    await runPass(deps(fakeRepo(bots(2)), ex));
    expect(ex.placed).toHaveLength(0);
  });

  it('skips bots that are not due yet', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const repo = fakeRepo([trader('later', { strategy: alwaysBuy, nextLookAt: new Date(NOW + 60_000) })]);
    await runPass(deps(repo, ex));
    expect(ex.placed).toHaveLength(0);
  });

  it('isolates a failing bot: the others still trade', async () => {
    const ex = fakeExchange([market('PEAR')]);
    const base = ex.account;
    ex.account = async (id) => {
      if (id === 'bot0') throw new Error('boom');
      return base(id);
    };
    const r = await runPass(deps(fakeRepo(bots(3)), ex));
    expect(r).toMatchObject({ orders: 2 });
  });

  it('ignores a stored strategy that no longer validates', async () => {
    const ex = fakeExchange([market('PEAR')]);
    await runPass(deps(fakeRepo([trader('x', { strategy: { kind: 'martingale' } })]), ex));
    expect(ex.placed).toHaveLength(0);
  });
});
