import { describe, expect, it, vi } from 'vitest';
import { BookFeed, BookState } from '../book';
import { createExchangeStore } from '../store';
import type { ExchangeSource, StreamHandler } from '../source';
import type { StreamMessage } from '../types';

const snap = (seq: number): StreamMessage => ({
  ch: 'book:PEAR',
  type: 'snapshot',
  seq,
  data: { seq, ts: 0, bids: [['182.44', '150'], ['182.42', '2400']], asks: [['182.45', '80'], ['182.46', '300']] },
});
const delta = (seq: number, bids: [string, string][], asks: [string, string][] = []): StreamMessage => ({
  ch: 'book:PEAR',
  type: 'update',
  seq,
  data: { bids, asks },
});

describe('BookState', () => {
  it('applies deltas in seq order and removes zero levels', () => {
    const b = new BookState({ seq: 10, ts: 0, bids: [['182.44', '150']], asks: [['182.45', '80']] });
    expect(b.apply(11, { bids: [['182.43', '500']], asks: [['182.45', '0']] })).toBe('applied');
    expect(b.levels('bids')).toEqual([['182.44', '150'], ['182.43', '500']]);
    expect(b.levels('asks')).toEqual([]);
    expect(b.seq).toBe(11);
  });

  it('ignores a stale delta and reports a gap without applying it', () => {
    const b = new BookState({ seq: 10, ts: 0, bids: [['182.44', '150']], asks: [] });
    expect(b.apply(10, { bids: [['182.44', '1']], asks: [] })).toBe('stale');
    expect(b.apply(12, { bids: [['182.44', '2']], asks: [] })).toBe('gap');
    expect(b.levels('bids')).toEqual([['182.44', '150']]);
  });

  it('sorts price levels numerically, not as strings', () => {
    const b = new BookState({ seq: 1, ts: 0, bids: [['9.99', '1'], ['10.00', '1'], ['100.00', '1']], asks: [] });
    expect(b.levels('bids').map((l) => l[0])).toEqual(['100.00', '10.00', '9.99']);
  });
});

describe('BookFeed', () => {
  it('resubscribes on a seq gap and recovers on the next snapshot', () => {
    const resub = vi.fn();
    const f = new BookFeed(resub);
    expect(f.onMessage(delta(1, []))).toBe('waiting');
    expect(f.onMessage(snap(5))).toBe('snapshot');
    expect(f.onMessage(delta(6, [['182.44', '0']]))).toBe('applied');
    expect(f.onMessage(delta(8, [['182.40', '9']]))).toBe('gap');
    expect(resub).toHaveBeenCalledTimes(1);
    expect(f.book).toBeNull();
    expect(f.onMessage(delta(9, []))).toBe('waiting');
    expect(f.onMessage(snap(9))).toBe('snapshot');
    expect(f.book?.levels('bids', 1)).toEqual([['182.44', '150']]);
  });
});

describe('store', () => {
  it('drops the book and subscribes to book:<SYM> again after a gap', async () => {
    const handlers: { channels: string[]; h: StreamHandler; live: boolean }[] = [];
    const source = {
      markets: async () => [],
      subscribe: (channels: string[], h: StreamHandler) => {
        const entry = { channels, h, live: true };
        handlers.push(entry);
        return () => {
          entry.live = false;
        };
      },
    } as unknown as ExchangeSource;
    const ex = createExchangeStore(source, 'PEAR');
    await ex.start();
    const bookSubs = () => handlers.filter((x) => x.channels.includes('book:PEAR'));
    expect(bookSubs()).toHaveLength(1);
    const first = bookSubs()[0];
    first.h(snap(5));
    first.h(delta(6, [['182.41', '10']]));
    expect(ex.store.getState().book?.seq).toBe(6);
    first.h(delta(9, [['182.40', '10']]));
    expect(ex.store.getState().book).toBeNull();
    await Promise.resolve();
    expect(bookSubs()).toHaveLength(2);
    expect(first.live).toBe(false);
    expect(ex.store.getState().resubscribes).toBe(1);
    bookSubs()[1].h(snap(20));
    expect(ex.store.getState().book?.seq).toBe(20);
    ex.stop();
  });
});
