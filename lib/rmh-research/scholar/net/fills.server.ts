/**
 * Per-source result caches and shared fills for the joined search.
 *
 * Each index's answer to one query slice is cached on its own (`sourceCacheKey`), so the joined list is recomputed
 * from those caches on every request and a sort change that reuses a pool costs nothing. A fill is the one request
 * that fetches a slice: it runs in the process that started it and keeps running after the response that started it
 * is sent, so a slow index (arXiv takes seconds) lands in the cache for the next pass. A Redis marker
 * (`rr:fill:<key>`) keeps two processes from fetching the same slice; a process that finds another's marker polls the
 * cache plane until the value lands. With Redis off an in-process map does the same.
 *
 * A failure is never cached: the next pass, or the next reader, tries again.
 */
import { createHash } from 'node:crypto';
import { CACHE_PROCESS_ID, peekL1, putL1 } from '@/lib/cached.server';
import { redisGetJSON, redisSetJSON, redisStateDelIfValue, redisStateSetNx } from '@/lib/redis.server';
import type { IndexId } from '../sources';
import { Inflight } from './inflight';

/** How long each pass of a joined search waits for its sources, by pass number. */
export const PASS_DEADLINE_MS = [2500, 6000, 8000, 10000] as const;

const POLL_MS = 300;

export function sourceCacheKey(source: IndexId | 'openalex-titles', sq: object): string {
  const hash = createHash('sha1').update(JSON.stringify(sq)).digest('hex');
  return `rr:src:v1:${source}:${hash}`;
}

export type FillState = 'ok' | 'pending' | 'error';

export interface Fill<T> {
  /** Resolves with the value, or null when the fill failed or another process's fill never landed. Never rejects. */
  settled: Promise<T | null>;
  state: () => FillState;
  /** The failure, once `state()` is 'error'. */
  error: () => unknown;
}

interface Entry {
  v: unknown;
}

let tokenSeq = 0;
/** A marker token unique to this process and fill: a counter, since the token only has to be distinct. */
function newToken(): string {
  tokenSeq = (tokenSeq + 1) % Number.MAX_SAFE_INTEGER;
  return `${CACHE_PROCESS_ID}:fill:${tokenSeq}`;
}

/** Fills running in this process, by key, so concurrent requests share one. */
const running = new Inflight<Fill<unknown>>();

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function readCache<T>(key: string): Promise<{ hit: true; v: T } | { hit: false }> {
  const local = peekL1<Entry>(key);
  if (local && typeof local === 'object' && 'v' in local) return { hit: true, v: local.v as T };
  const remote = await redisGetJSON<Entry>(key);
  if (remote && typeof remote === 'object' && 'v' in remote) {
    return { hit: true, v: remote.v as T };
  }
  return { hit: false };
}

function writeCache(key: string, value: unknown, ttlSec: number): void {
  const entry: Entry = { v: value };
  putL1(key, entry, ttlSec * 1000);
  void redisSetJSON(key, entry, ttlSec * 1000);
}

/**
 * The cached value of a slice, or a fill that fetches it: joined when this process or another already runs one,
 * started otherwise. `ttlSec` may depend on the value (an empty answer is kept for less time). The fill is not tied to
 * the request: it runs to its own timeout whatever the caller does.
 */
export function fillSource<T>(
  key: string,
  ttlSec: number | ((value: T) => number),
  timeoutMs: number,
  run: (signal: AbortSignal) => Promise<T>,
): Fill<T> {
  const existing = running.get(key);
  if (existing) return existing as Fill<T>;

  let state: FillState = 'pending';
  let failure: unknown = null;
  const ttlOf = (v: T) => (typeof ttlSec === 'function' ? ttlSec(v) : ttlSec);

  const settle = async (): Promise<T | null> => {
    const cached = await readCache<T>(key);
    if (cached.hit) {
      state = 'ok';
      return cached.v;
    }
    const token = newToken();
    const markerKey = `rr:fill:${key}`;
    const claimed = await redisStateSetNx(markerKey, token, timeoutMs + 5000);
    if (claimed === false) {
      // Another process is fetching this slice: wait for its value on the cache plane.
      const deadline = Date.now() + timeoutMs + 5000;
      while (Date.now() < deadline) {
        await sleep(POLL_MS);
        const landed = await readCache<T>(key);
        if (landed.hit) {
          state = 'ok';
          return landed.v;
        }
      }
      state = 'error';
      failure = new Error('another process did not finish the fill');
      return null;
    }
    try {
      const value = await run(AbortSignal.timeout(timeoutMs));
      writeCache(key, value, ttlOf(value));
      state = 'ok';
      return value;
    } catch (err) {
      state = 'error';
      failure = err;
      return null;
    } finally {
      if (claimed) await redisStateDelIfValue(markerKey, token);
    }
  };

  const fill: Fill<T> = {
    settled: settle().finally(() => {
      running.settle(key, fill as Fill<unknown>);
    }),
    state: () => state,
    error: () => failure,
  };
  running.start(key, fill as Fill<unknown>);
  return fill;
}

/** The cached value of a slice without starting a fill: for passes that only read what has landed. */
export async function peekSource<T>(key: string): Promise<T | undefined> {
  const cached = await readCache<T>(key);
  return cached.hit ? cached.v : undefined;
}

/** Tests only: forget the fills running in this process. */
export function resetFillsForTests(): void {
  running.clear();
}
