/**
 * The table clocks of blackjack, baccarat and roulette, so a test can run them faster.
 *
 * Each of those modules declares its phase durations (betting windows, turn and insurance clocks, card reveals, the
 * results display, the restore delays) through `casinoMs()`. In production that returns the duration unchanged: the
 * hub runs from the web image, which sets NODE_ENV=production (Dockerfile `runtime-base`), and there the scale is
 * never read. Anywhere else, CASINO_TEST_CLOCK_SCALE, a number above 0 and at most 1, multiplies every one of them by
 * the same factor, so a round keeps the order of its events and only takes less time. Anything else is the real
 * clock. The value is read when a table module loads.
 *
 * testing/integration/casino-restart.test.ts sets 0.25: on the real clocks (a 20 s baccarat betting window, a 10 s
 * wait before a restored deal pays) its three restarts took 65 s of a 90 s suite.
 */
export const CASINO_CLOCK_SCALE_ENV = 'CASINO_TEST_CLOCK_SCALE';

export function casinoClockScale(env: NodeJS.ProcessEnv = process.env): number {
  if (env.NODE_ENV === 'production') return 1;
  const raw = env[CASINO_CLOCK_SCALE_ENV];
  if (!raw || !/^(0|[1-9]\d*)?(\.\d+)?$/.test(raw)) return 1;
  const scale = Number(raw);
  return scale > 0 && scale <= 1 ? scale : 1;
}

/** `ms` on the table clock: unchanged in production, scaled by CASINO_TEST_CLOCK_SCALE elsewhere. */
export function casinoMs(ms: number, env: NodeJS.ProcessEnv = process.env): number {
  const scale = casinoClockScale(env);
  return scale === 1 ? ms : Math.max(1, Math.round(ms * scale));
}
