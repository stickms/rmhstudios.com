/**
 * The table clocks keep their production lengths in production, whatever CASINO_TEST_CLOCK_SCALE says: a betting
 * window or a restore delay that shrank there would close bets early or pay before a reconnecting player sees the
 * deal (features/casino/server/clock.ts).
 */
import { describe, expect, it } from 'vitest';
import { casinoClockScale, casinoMs } from '../clock';

describe('the casino table clock', () => {
  it('ignores the test scale in production', () => {
    const env = { NODE_ENV: 'production', CASINO_TEST_CLOCK_SCALE: '0.25' };
    expect(casinoClockScale(env)).toBe(1);
    expect(casinoMs(20_000, env)).toBe(20_000);
    expect(casinoMs(10_000, env)).toBe(10_000);
  });

  it('runs on the real clock when no scale is set', () => {
    expect(casinoMs(20_000, { NODE_ENV: 'test' })).toBe(20_000);
    expect(casinoMs(10_000, {})).toBe(10_000);
  });

  it('scales every duration by the same factor outside production', () => {
    const env = { NODE_ENV: 'test', CASINO_TEST_CLOCK_SCALE: '0.25' };
    expect(casinoMs(20_000, env)).toBe(5_000);
    expect(casinoMs(10_000, env)).toBe(2_500);
    expect(casinoMs(800, env)).toBe(200);
    expect(casinoMs(1, env)).toBe(1);
  });

  it.each(['0', '-1', '2', '1.5', 'abc', '0x1', '1e-3', ' 0.5', 'Infinity', 'NaN'])(
    'takes %j as the real clock',
    (raw) => {
      expect(casinoClockScale({ NODE_ENV: 'test', CASINO_TEST_CLOCK_SCALE: raw })).toBe(1);
    },
  );
});
