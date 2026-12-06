// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { IN_VIEW_MS, newOnly, requestMore, whenAllRows } from '../more';
import type { WorldBlock } from '../page';

/** Hand-made fakes: the repo's tests run in node, so a column is an object with a marker lookup and a height. */
let fire: () => void;
let observed = 0;
let disconnected = 0;
const scrollTo = vi.fn();

class FakeObserver {
  constructor(cb: () => void) {
    fire = cb;
  }
  observe() {
    observed++;
  }
  disconnect() {
    disconnected++;
  }
}

const button = (attrs: Record<string, string | null> = {}, disabled = false) => ({
  tagName: 'BUTTON',
  disabled,
  isConnected: true,
  getAttribute: (n: string) => attrs[n] ?? null,
  click: vi.fn(),
  getBoundingClientRect: () => ({ top: 0 }),
});
const column = (marker: unknown) => ({ scrollHeight: 1000, querySelector: () => marker });
const run = (col: unknown, ms?: number, signal?: AbortSignal) => requestMore(col as Element, ms, signal);

beforeEach(() => {
  observed = 0;
  disconnected = 0;
  scrollTo.mockClear();
  vi.stubGlobal('ResizeObserver', FakeObserver);
  vi.stubGlobal('window', { scrollTo, innerHeight: 800 });
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('requestMore', () => {
  it('no marker: done at once', async () => {
    expect(await run(column(null))).toBe('done');
    expect(observed).toBe(0);
  });
  it('a disabled or busy button: busy (ask again), not clicked', async () => {
    const off = button({}, true);
    expect(await run(column(off))).toBe('busy');
    expect(off.click).not.toHaveBeenCalled();
    const b = button({ 'aria-busy': 'true' });
    expect(await run(column(b))).toBe('busy');
    expect(b.click).not.toHaveBeenCalled();
  });
  it('a button: clicked, grew when the column grows', async () => {
    const b = button();
    const col = column(b);
    const p = run(col);
    expect(b.click).toHaveBeenCalledTimes(1);
    fire(); // nothing grew yet
    col.scrollHeight = 1600;
    fire();
    expect(await p).toBe('grew');
    expect(disconnected).toBe(1);
  });
  it('a skeleton that grows the column does not count while the button is still busy', async () => {
    vi.useFakeTimers();
    const attrs: Record<string, string | null> = {};
    const b = button(attrs);
    const col = column(b);
    const p = run(col);
    attrs['aria-busy'] = 'true';
    col.scrollHeight = 1200; // the skeleton
    fire();
    await vi.advanceTimersByTimeAsync(1000);
    let settled = false;
    void p.then(() => (settled = true));
    await vi.advanceTimersByTimeAsync(0);
    expect(settled).toBe(false);
    attrs['aria-busy'] = null; // the data arrived
    col.scrollHeight = 2000;
    await vi.advanceTimersByTimeAsync(300);
    expect(await p).toBe('grew');
  });
  it('a sentinel: scrolled into view', async () => {
    const s = { tagName: 'DIV', getAttribute: () => null, getBoundingClientRect: () => ({ top: 4200 }) };
    const col = column(s);
    const p = run(col);
    expect(scrollTo).toHaveBeenCalledTimes(1);
    // At once: `html { scroll-behavior: smooth }` would otherwise animate the hidden page.
    expect(scrollTo).toHaveBeenCalledWith({ top: 4200 - 400, behavior: 'instant' });
    col.scrollHeight = 1200;
    fire();
    expect(await p).toBe('grew');
  });
  it('a sentinel already on screen: busy after a short wait, not the whole timeout', async () => {
    vi.useFakeTimers();
    // Centred already: scrolling to it fires no new intersection, so nothing will press the feed's observer.
    const s = { tagName: 'DIV', getAttribute: () => null, getBoundingClientRect: () => ({ top: 400 }) };
    let settled: string | undefined;
    void run(column(s), 8000).then((r) => (settled = r));
    await vi.advanceTimersByTimeAsync(IN_VIEW_MS - 1);
    expect(settled).toBeUndefined();
    await vi.advanceTimersByTimeAsync(1);
    expect(settled).toBe('busy');
    expect(disconnected).toBe(1);
  });
  it('a sentinel already on screen whose feed is loading by itself: grew', async () => {
    const s = { tagName: 'DIV', getAttribute: () => null, getBoundingClientRect: () => ({ top: 400 }) };
    const col = column(s);
    const p = run(col);
    col.scrollHeight = 1800;
    fire();
    expect(await p).toBe('grew');
  });
  it('a sentinel off screen that never grows the column: done after the whole timeout', async () => {
    vi.useFakeTimers();
    const s = { tagName: 'DIV', getAttribute: () => null, getBoundingClientRect: () => ({ top: 4200 }) };
    let settled: string | undefined;
    void run(column(s), 8000).then((r) => (settled = r));
    await vi.advanceTimersByTimeAsync(IN_VIEW_MS);
    expect(settled).toBeUndefined();
    await vi.advanceTimersByTimeAsync(8000 - IN_VIEW_MS);
    expect(settled).toBe('done');
  });
  it('no growth within the timeout: done, or busy while the button still is', async () => {
    vi.useFakeTimers();
    const p = run(column(button()), 8000);
    await vi.advanceTimersByTimeAsync(8000);
    expect(await p).toBe('done');
    expect(disconnected).toBe(1);
    const attrs: Record<string, string | null> = {};
    const q = run(column(button(attrs)), 8000);
    attrs['aria-busy'] = 'true';
    await vi.advanceTimersByTimeAsync(8000);
    expect(await q).toBe('busy');
  });
  it('an abort releases the observer', async () => {
    const ac = new AbortController();
    const p = run(column(button()), 8000, ac.signal);
    ac.abort();
    expect(await p).toBe('done');
    expect(disconnected).toBe(1);
  });
});

describe('newOnly', () => {
  const b = (id: number, key?: string, href = '/u/ana') => ({ id, key, href }) as WorldBlock;
  it('keeps posts by one author (same href), drops a post already held, renumbers from `next`', () => {
    const taken = new Set(['p1']);
    const out = newOnly([b(0, 'p1'), b(1, 'p2'), b(2), b(3, 'p3'), b(4, 'p2')], taken, 10);
    expect(out.map((x) => [x.id, x.key])).toEqual([[10, 'p2'], [11, undefined], [12, 'p3']]);
    expect(taken.has('p3')).toBe(true);
  });
});

describe('whenAllRows', () => {
  const root = (state: { windowed: boolean }) => ({ querySelector: () => (state.windowed ? {} : null) }) as unknown as ParentNode;
  it('resolves at once when no list is windowed', async () => {
    vi.useFakeTimers();
    let settled = false;
    void whenAllRows(root({ windowed: false })).then(() => (settled = true));
    await vi.advanceTimersByTimeAsync(0);
    expect(settled).toBe(true);
  });
  it('waits for a windowed list to render every row', async () => {
    vi.useFakeTimers();
    const state = { windowed: true };
    let settled = false;
    void whenAllRows(root(state), 1000).then(() => (settled = true));
    await vi.advanceTimersByTimeAsync(100);
    expect(settled).toBe(false);
    state.windowed = false;
    await vi.advanceTimersByTimeAsync(20);
    expect(settled).toBe(true);
  });
  it('gives up after the timeout, or on abort', async () => {
    vi.useFakeTimers();
    let settled = false;
    void whenAllRows(root({ windowed: true }), 1000).then(() => (settled = true));
    await vi.advanceTimersByTimeAsync(999);
    expect(settled).toBe(false);
    await vi.advanceTimersByTimeAsync(1);
    expect(settled).toBe(true);
    const ac = new AbortController();
    let aborted = false;
    void whenAllRows(root({ windowed: true }), 1000, ac.signal).then(() => (aborted = true));
    ac.abort();
    await vi.advanceTimersByTimeAsync(0);
    expect(aborted).toBe(true);
  });
});
