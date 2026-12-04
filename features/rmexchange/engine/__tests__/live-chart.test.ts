import { afterEach, describe, expect, it, vi } from 'vitest';
import { createExchangeStore } from '../store';
import type { ExchangeSource, StreamHandler } from '../source';
import type { Trade } from '../types';

function fakeSource() {
  const subs: { channels: string[]; h: StreamHandler; live: boolean }[] = [];
  const source = {
    markets: async () => [],
    subscribe: (channels: string[], h: StreamHandler) => {
      const entry = { channels, h, live: true };
      subs.push(entry);
      return () => {
        entry.live = false;
      };
    },
  } as unknown as ExchangeSource;
  const live = (ch: string) => subs.filter((s) => s.live && s.channels.includes(ch));
  return { source, live };
}

const tr = (id: number, ts: number): Trade => ({ id: String(id), px: '1.00', qty: '1', aggressor: 'buy', ts });

function memoryStorage() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
}

afterEach(() => vi.unstubAllGlobals());

describe('tick mode in the store', () => {
  it('keeps the trades oldest first for the tick line, from the snapshot and each update', async () => {
    const { source, live } = fakeSource();
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    const [trades] = live('trades:PEAR');
    // Newest first, as REST and the stream deliver them.
    trades.h({ ch: 'trades:PEAR', type: 'snapshot', seq: 0, data: [tr(3, 30), tr(2, 20), tr(1, 10)] });
    trades.h({ ch: 'trades:PEAR', type: 'update', seq: 4, data: [tr(4, 40)] });
    expect(ex.store.getState().ticks.map((t) => t.id)).toEqual(['1', '2', '3', '4']);
    expect(ex.store.getState().trades.map((t) => t.id)).toEqual(['4', '3', '2', '1']);
    ex.stop();
  });

  it('drops the candle channel in tick mode and takes it back for an interval', async () => {
    vi.stubGlobal('localStorage', memoryStorage());
    const { source, live } = fakeSource();
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    expect(live('candles:PEAR:1m')).toHaveLength(1);
    ex.setInterval('tick');
    expect(live('candles:PEAR:1m')).toHaveLength(0);
    expect(ex.store.getState().candles).toEqual([]);
    ex.setInterval('1s');
    expect(live('candles:PEAR:1s')).toHaveLength(1);
    ex.stop();
  });

  it('remembers the last interval on this device and ignores a stored value it does not know', async () => {
    const storage = memoryStorage();
    vi.stubGlobal('localStorage', storage);
    const first = createExchangeStore(fakeSource().source, 'PEAR');
    first.setInterval('5s');
    expect(createExchangeStore(fakeSource().source, 'PEAR').store.getState().interval).toBe('5s');
    storage.setItem('rmexchange.chartInterval', '2m');
    expect(createExchangeStore(fakeSource().source, 'PEAR').store.getState().interval).toBe('1m');
  });
});
