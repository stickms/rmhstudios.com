/**
 * The page ships before the engine runs: a 503 from `/api/v1/exchange/*` or a stream that cannot connect must put
 * the screen in a clean `offline` state (no throw, no endless loading), and it must recover by itself.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HttpExchangeSource } from '../http-source';
import type { ExchangeSource } from '../source';
import { OFFLINE_RETRY_MS, createExchangeStore } from '../store';
import { ExchangeError, type Market } from '../types';

const MARKET: Market = {
  symbol: 'PEAR',
  name: 'Pear Computer',
  kind: 'stock',
  sector: 'tech',
  tickSize: '0.01',
  qtyDecimals: 0,
  status: 'open',
  nextChange: null,
};

function fakeSource(markets: () => Promise<Market[]>) {
  let conn: ((up: boolean) => void) | null = null;
  const source = {
    markets: vi.fn(markets),
    subscribe: vi.fn(() => () => {}),
    onConnection: (cb: (up: boolean) => void) => {
      conn = cb;
      return () => {
        conn = null;
      };
    },
  } as unknown as ExchangeSource & { markets: ReturnType<typeof vi.fn>; subscribe: ReturnType<typeof vi.fn> };
  return { source, setUp: (up: boolean) => conn?.(up) };
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('exchange offline', () => {
  it('a 503 on markets is offline, never a throw, and it retries until the exchange answers', async () => {
    let up = false;
    const { source } = fakeSource(async () => {
      if (!up) throw new ExchangeError('exchange_unavailable');
      return [MARKET];
    });
    const ex = createExchangeStore(source);
    await expect(ex.start()).resolves.toBeUndefined();
    expect(ex.store.getState().status).toBe('offline');
    expect(source.subscribe).not.toHaveBeenCalled();

    up = true;
    await vi.advanceTimersByTimeAsync(OFFLINE_RETRY_MS);
    expect(ex.store.getState().status).toBe('live');
    expect(ex.store.getState().markets).toEqual([MARKET]);
    ex.stop();
  });

  it('stop() cancels a pending retry', async () => {
    const { source } = fakeSource(async () => {
      throw new ExchangeError('exchange_unavailable');
    });
    const ex = createExchangeStore(source);
    await ex.start();
    ex.stop();
    await vi.advanceTimersByTimeAsync(OFFLINE_RETRY_MS * 3);
    expect(source.markets).toHaveBeenCalledTimes(1);
  });

  it('follows the stream: down is offline, back up is live', async () => {
    const { source, setUp } = fakeSource(async () => [MARKET]);
    const ex = createExchangeStore(source);
    await ex.start();
    expect(ex.store.getState().status).toBe('live');
    setUp(false);
    expect(ex.store.getState().status).toBe('offline');
    setUp(true);
    expect(ex.store.getState().status).toBe('live');
    ex.stop();
  });

  it('the HTTP source reports a stream that never connects as down at once', () => {
    class DeadSocket {
      static OPEN = 1;
      readyState = 0;
      onopen: (() => void) | null = null;
      onclose: (() => void) | null = null;
      onmessage: ((e: { data: string }) => void) | null = null;
      constructor() {
        queueMicrotask(() => this.onclose?.());
      }
      send() {}
      close() {}
    }
    vi.stubGlobal('WebSocket', DeadSocket);
    vi.stubGlobal('fetch', async () => new Response('{}', { status: 503 }));
    const src = new HttpExchangeSource(() => 'ws://exchange.test/exchange-ws/v1/stream');
    const seen: boolean[] = [];
    src.onConnection((up) => seen.push(up));
    const off = src.subscribe(['ticker:PEAR'], () => {});
    return Promise.resolve().then(() => {
      expect(seen).toEqual([false]);
      off();
    });
  });
});
