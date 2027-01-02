import { beforeEach, describe, expect, it, vi } from 'vitest';

const executed = vi.hoisted(() => vi.fn(async (_sql: TemplateStringsArray, ..._values: unknown[]) => 1));
vi.mock('@/lib/db.server', () => ({ db: { $executeRaw: executed } }));

import { speedBucket } from '../page-speed';
import { flushPageSpeed, recordPageSpeed } from '../page-speed.server';

/** The rows of the last write, back from the columns it was sent as. */
const written = () => {
  const columns = executed.mock.calls.at(-1)!.slice(1) as unknown[][];
  return columns[0]!.map((_, row) => columns.map((column) => column[row]));
};

beforeEach(() => {
  executed.mockClear();
  vi.useFakeTimers({ now: new Date('2027-01-02T23:59:50Z') });
  return () => vi.useRealTimers();
});

describe('speedBucket', () => {
  it('puts a value and one 10% larger a bucket apart, and an edge in the bucket below it', () => {
    expect([0, 10, 10.01, 11, 11.01].map((ms) => speedBucket('LCP', ms))).toEqual([0, 0, 1, 1, 2]);
    expect(speedBucket('LCP', 2750) - speedBucket('LCP', 2500)).toBe(1);
  });

  it('tells a good layout shift from a poor one', () => {
    expect(speedBucket('CLS', 0)).toBe(0);
    expect(speedBucket('CLS', 0.25) - speedBucket('CLS', 0.1)).toBeGreaterThan(5);
  });

  it('fits a smallint for the largest value a beacon may hold', () => {
    expect(speedBucket('CLS', 300_000)).toBeLessThan(32_767);
  });
});

describe('recordPageSpeed', () => {
  it('adds up samples of one bucket, apart by device and by the UTC day they arrived', async () => {
    recordPageSpeed({ route: '/library', device: 'mobile', metric: 'LCP', value: 2500 });
    recordPageSpeed({ route: '/library', device: 'mobile', metric: 'LCP', value: 2510 });
    recordPageSpeed({ route: '/library', device: undefined, metric: 'LCP', value: 2500 });
    vi.setSystemTime(new Date('2027-01-03T00:00:05Z'));
    recordPageSpeed({ route: '/library', device: 'mobile', metric: 'LCP', value: 2500 });
    expect(executed).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(30_000);
    const bucket = speedBucket('LCP', 2500);
    expect(written()).toEqual([
      ['2027-01-02', '/library', 'mobile', 'LCP', bucket, 2],
      ['2027-01-02', '/library', 'unknown', 'LCP', bucket, 1],
      ['2027-01-03', '/library', 'mobile', 'LCP', bucket, 1],
    ]);
    await flushPageSpeed();
    expect(executed).toHaveBeenCalledTimes(1);
  });

  it('names public, signed-in and dynamic pages, and counts made-up ones as one', async () => {
    for (const route of ['/', '/login', '/messages', '/u', '/wp-admin', '/$slug'])
      recordPageSpeed({ route, device: 'desktop', metric: 'TTFB', value: 20 });
    await flushPageSpeed();
    expect(written().map(([, route, , , , samples]) => [route, samples])).toEqual([
      ['(other)', 2],
      ['/', 1],
      ['/login', 1],
      ['/messages', 1],
      ['/u', 1],
    ]);
  });

  it('goes on after a write that failed', async () => {
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => {});
    executed.mockRejectedValueOnce(new Error('down'));
    recordPageSpeed({ route: '/', device: 'mobile', metric: 'INP', value: 90 });
    await flushPageSpeed();
    expect(warned).toHaveBeenCalledWith('[page-speed] samples lost:', 'down');
    recordPageSpeed({ route: '/', device: 'mobile', metric: 'INP', value: 90 });
    await vi.advanceTimersByTimeAsync(30_000);
    expect(executed).toHaveBeenCalledTimes(2);
    warned.mockRestore();
  });
});
