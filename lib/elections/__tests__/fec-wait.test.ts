import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const page = {
  results: [{ election_date: '2026-06-02', election_state: 'CA', election_type_id: 'P' }],
  pagination: { pages: 1 },
};

describe('a slow FEC', () => {
  beforeEach(() => {
    vi.resetModules();
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('holds a reader for 2.5 seconds at most, and the next one has its days', async () => {
    let answer = (_: Response) => {};
    const fetched = vi.fn(() => new Promise<Response>((resolve) => (answer = resolve)));
    vi.stubGlobal('fetch', fetched);
    const { getFecDays } = await import('../fec.server');

    const readers = [getFecDays(2026), getFecDays(2026)];
    await vi.advanceTimersByTimeAsync(2_500);
    expect(await Promise.all(readers)).toEqual([
      { days: [], status: 'unavailable' },
      { days: [], status: 'unavailable' },
    ]);

    answer(Response.json(page));
    await vi.advanceTimersByTimeAsync(0);
    const next = await getFecDays(2026);
    expect(next.status).toBe('ok');
    expect(next.days).toHaveLength(1);
    expect(fetched).toHaveBeenCalledTimes(1);
  });
});
