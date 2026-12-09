/**
 * The bot's optional daily AI spend ceiling: how the variable reads, and that the gate refuses at
 * the ceiling, on a ledger error and for a typo, while costing one ledger read a minute.
 */
import { describe, expect, it, vi } from 'vitest';
import { Sql, type RawClient } from './db';
import { BOT_LEDGER_TASK, DAILY_CAP_ENV, DailySpendGate, dailyCapMicros, utcDayStart } from './spend-cap';

function ledger(micros: () => number | Error) {
  const query = vi.fn(async (_sql: string, ..._args: unknown[]) => {
    const v = micros();
    if (v instanceof Error) throw v;
    return [{ micros: BigInt(v) }];
  });
  const raw = { $queryRawUnsafe: query, $executeRawUnsafe: vi.fn(async () => 0) } as unknown as RawClient;
  return { sql: new Sql(raw), query };
}

const T0 = Date.UTC(2026, 11, 9, 15, 30);

describe('dailyCapMicros', () => {
  it('is no ceiling when unset or blank, micro-dollars when set, closed for a typo', () => {
    expect(dailyCapMicros({})).toBeNull();
    expect(dailyCapMicros({ [DAILY_CAP_ENV]: '  ' })).toBeNull();
    expect(dailyCapMicros({ [DAILY_CAP_ENV]: '2.5' })).toBe(2_500_000);
    expect(dailyCapMicros({ [DAILY_CAP_ENV]: '0' })).toBe(0);
    const warn = vi.fn();
    expect(dailyCapMicros({ [DAILY_CAP_ENV]: '5usd' }, { warn })).toBe(0);
    expect(dailyCapMicros({ [DAILY_CAP_ENV]: '-1' })).toBe(0);
    expect(warn).toHaveBeenCalledTimes(1);
  });
});

describe('DailySpendGate', () => {
  it('lets everything through with no ceiling, and reads nothing', async () => {
    const { sql, query } = ledger(() => 10 ** 12);
    expect(await new DailySpendGate(sql, null).allow()).toBe(true);
    expect(query).not.toHaveBeenCalled();
  });

  it("sums today's discord-bot spend and refuses at the ceiling", async () => {
    let spent = 999_999;
    let now = T0;
    const { sql, query } = ledger(() => spent);
    const gate = new DailySpendGate(sql, 1_000_000, null, () => now);
    expect(await gate.allow()).toBe(true);
    const [statement, task, since] = query.mock.calls[0]!;
    expect(statement).toContain('"ai_usage"');
    expect(task).toBe(BOT_LEDGER_TASK);
    expect(since).toEqual(utcDayStart(T0));
    expect((since as Date).toISOString()).toBe('2026-12-09T00:00:00.000Z');

    // Cached for a minute: one read, however many calls.
    spent = 1_000_000;
    expect(await gate.allow()).toBe(true);
    expect(query).toHaveBeenCalledTimes(1);
    now += 60_000;
    expect(await gate.allow()).toBe(false);
    expect(query).toHaveBeenCalledTimes(2);

    // A new UTC day reads again.
    spent = 0;
    now = Date.UTC(2026, 11, 10, 0, 0, 5);
    expect(await gate.allow()).toBe(true);
    expect(query).toHaveBeenCalledTimes(3);
    expect((query.mock.calls[2]![2] as Date).toISOString()).toBe('2026-12-10T00:00:00.000Z');
  });

  it('fails closed when the ledger cannot be read, and for a closed ceiling', async () => {
    const warn = vi.fn();
    const { sql } = ledger(() => new Error('db down'));
    expect(await new DailySpendGate(sql, 1_000_000, { warn }, () => T0).allow()).toBe(false);
    expect(warn).toHaveBeenCalledWith(expect.objectContaining({ event: 'discord_bot.ai_daily_cap_read_failed' }));
    const ok = ledger(() => 0);
    expect(await new DailySpendGate(ok.sql, 0).allow()).toBe(false);
    expect(ok.query).not.toHaveBeenCalled();
  });
});
