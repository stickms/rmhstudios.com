// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { frameBatched } from '../frame-batch';
import type { ExchangeSource, StreamHandler } from '../source';
import type { StreamMessage } from '../types';

/** A source whose stream the test drives by hand. */
function fakeSource() {
  const handlers = new Set<StreamHandler>();
  const src = {
    subscribe(_channels: string[], h: StreamHandler) {
      handlers.add(h);
      return () => handlers.delete(h);
    },
  } as unknown as ExchangeSource;
  const push = (seq: number) => {
    const msg: StreamMessage = { ch: 'ticker:PEAR', type: 'update', seq, data: { seq } };
    for (const h of handlers) h(msg);
  };
  return { src, push };
}

describe('frameBatched', () => {
  let frames: (() => void)[];
  beforeEach(() => {
    vi.useFakeTimers();
    frames = [];
    vi.stubGlobal('requestAnimationFrame', (cb: () => void) => frames.push(cb));
    vi.stubGlobal('cancelAnimationFrame', () => undefined);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it('delivers every message of a burst in one frame, in order', () => {
    const { src, push } = fakeSource();
    const seen: number[] = [];
    frameBatched(src).subscribe(['ticker:PEAR'], (m) => seen.push(m.seq ?? -1));
    for (let i = 1; i <= 30; i++) push(i);
    expect(seen).toEqual([]);
    expect(frames).toHaveLength(1);
    frames[0]();
    expect(seen).toEqual(Array.from({ length: 30 }, (_, i) => i + 1));
    // The frame cleared the fallback timer: nothing is delivered twice.
    vi.advanceTimersByTime(1_000);
    expect(seen).toHaveLength(30);
  });

  it('flushes on the timer when no frame comes (a hidden tab)', () => {
    const { src, push } = fakeSource();
    const seen: number[] = [];
    frameBatched(src).subscribe(['ticker:PEAR'], (m) => seen.push(m.seq ?? -1));
    push(1);
    push(2);
    vi.advanceTimersByTime(100);
    expect(seen).toEqual([1, 2]);
    push(3);
    expect(frames).toHaveLength(2);
    frames[1]();
    expect(seen).toEqual([1, 2, 3]);
  });

  it('drops what is queued for a handler once it unsubscribes', () => {
    const { src, push } = fakeSource();
    const seen: number[] = [];
    const off = frameBatched(src).subscribe(['ticker:PEAR'], (m) => seen.push(m.seq ?? -1));
    push(1);
    off();
    frames[0]();
    expect(seen).toEqual([]);
  });
});
