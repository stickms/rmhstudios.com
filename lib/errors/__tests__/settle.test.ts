import { afterEach, describe, expect, it, vi } from 'vitest';
import { AppError } from '../codes';
import { ABSENT_STATUSES, isExpectedFailure, orFallback } from '../settle';
import { HttpError } from '@/lib/http';

afterEach(() => vi.restoreAllMocks());

describe('orFallback', () => {
  it('returns the value when the call succeeds', async () => {
    expect(await orFallback(Promise.resolve(7), null, { source: 't' })).toBe(7);
  });

  it('accepts a function, so a synchronous throw falls back too', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const work = (): Promise<number> => {
      throw new Error('boom');
    };
    expect(await orFallback(work, 'fb', { source: 'sync' })).toBe('fb');
    expect(warn).toHaveBeenCalledWith('[settle:sync] boom');
  });

  it('stays silent for an expected 404 from HttpError and AppError', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    expect(await orFallback(Promise.reject(new HttpError(404)), null, { source: 'a' })).toBeNull();
    expect(await orFallback(Promise.reject(new AppError('NOT_FOUND')), null, { source: 'b' })).toBeNull();
    expect(warn).not.toHaveBeenCalled();
  });

  it('reports a 500 and still returns the fallback', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    expect(await orFallback(Promise.reject(new HttpError(500, 'db down')), [], { source: 'route:x' })).toEqual([]);
    expect(warn).toHaveBeenCalledTimes(1);
    expect(String(warn.mock.calls[0]?.[0])).toContain('[settle:route:x] db down');
  });

  it('reports a failure with no status (network, bug)', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    await orFallback(Promise.reject(new TypeError('x is undefined')), null, { source: 'n' });
    expect(warn).toHaveBeenCalledTimes(1);
  });

  it('honours a custom expect list', async () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    await orFallback(Promise.reject(new HttpError(409)), null, { source: 'c', expect: [409] });
    expect(warn).not.toHaveBeenCalled();
    await orFallback(Promise.reject(new HttpError(404)), null, { source: 'c', expect: [409] });
    expect(warn).toHaveBeenCalledTimes(1);
  });
});

describe('isExpectedFailure', () => {
  it('defaults to the absent family', () => {
    for (const s of ABSENT_STATUSES) expect(isExpectedFailure(new HttpError(s))).toBe(true);
    expect(isExpectedFailure(new HttpError(500))).toBe(false);
    expect(isExpectedFailure(new Error('x'))).toBe(false);
    expect(isExpectedFailure('nope')).toBe(false);
  });
});
