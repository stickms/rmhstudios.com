import { afterEach, describe, expect, it, vi } from 'vitest';
import { fetchFile, retryDelay } from '../fetch-file';

const answers = (...list: (Response | Error)[]) => {
  const calls = vi.fn(async () => {
    const next = list.shift()!;
    if (next instanceof Error) throw next;
    return next;
  });
  vi.stubGlobal('fetch', calls);
  return calls;
};
const refused = (after?: string) => new Response(null, { status: 429, headers: after ? { 'Retry-After': after } : {} });

describe('fetchFile', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('asks again after a refusal, when the server says to', async () => {
    const calls = answers(refused('7'), new Error('offline'), new Response('art'));
    const waits: number[] = [];
    const res = await fetchFile('/a.vtf', async (ms) => void waits.push(ms));
    expect(await res.text()).toBe('art');
    expect(calls).toHaveBeenCalledTimes(3);
    expect(waits[0]).toBeGreaterThanOrEqual(7000);
    expect(waits[0]).toBeLessThan(9000);
  });

  it('takes a missing file for an answer', async () => {
    const calls = answers(new Response(null, { status: 404 }));
    expect((await fetchFile('/a.vtf', async () => {})).status).toBe(404);
    expect(calls).toHaveBeenCalledTimes(1);
  });

  it('gives up in the end, with what it was last told', async () => {
    answers(...Array.from({ length: 5 }, () => refused()));
    expect((await fetchFile('/a.vtf', async () => {})).status).toBe(429);
    answers(...Array.from({ length: 5 }, () => new Error('offline')));
    await expect(fetchFile('/a.vtf', async () => {})).rejects.toThrow('offline');
  });

  it('never waits past a minute', () => {
    expect(retryDelay(0, '3600')).toBe(60_000);
    expect(retryDelay(1, 'soon')).toBe(1000);
  });
});
