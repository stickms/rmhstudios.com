// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { newOnly, requestMore } from '../more';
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
  getAttribute: (n: string) => attrs[n] ?? null,
  click: vi.fn(),
  getBoundingClientRect: () => ({ top: 0 }),
});
const column = (marker: unknown) => ({ scrollHeight: 1000, querySelector: () => marker });
const run = (col: unknown, ms?: number) => requestMore({} as Document, col as Element, ms);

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
  it('no marker: false at once', async () => {
    expect(await run(column(null))).toBe(false);
    expect(observed).toBe(0);
  });
  it('a disabled or busy button: false, not clicked', async () => {
    const off = button({}, true);
    expect(await run(column(off))).toBe(false);
    expect(off.click).not.toHaveBeenCalled();
    const busy = button({ 'aria-busy': 'true' });
    expect(await run(column(busy))).toBe(false);
    expect(busy.click).not.toHaveBeenCalled();
  });
  it('a button: clicked, true when the column grows', async () => {
    const b = button();
    const col = column(b);
    const p = run(col);
    expect(b.click).toHaveBeenCalledTimes(1);
    fire(); // nothing grew yet
    col.scrollHeight = 1600;
    fire();
    expect(await p).toBe(true);
    expect(disconnected).toBe(1);
  });
  it('a sentinel: scrolled into view', async () => {
    const s = { tagName: 'DIV', getAttribute: () => null, getBoundingClientRect: () => ({ top: 4200 }) };
    const col = column(s);
    const p = run(col);
    expect(scrollTo).toHaveBeenCalledTimes(1);
    col.scrollHeight = 1200;
    fire();
    expect(await p).toBe(true);
  });
  it('no growth within the timeout: false', async () => {
    vi.useFakeTimers();
    const p = run(column(button()), 8000);
    await vi.advanceTimersByTimeAsync(8000);
    expect(await p).toBe(false);
    expect(disconnected).toBe(1);
  });
});

describe('newOnly', () => {
  const b = (id: number, href?: string) => ({ id, href }) as WorldBlock;
  it('drops blocks whose href is taken, renumbers from `next`, and records hrefs', () => {
    const taken = new Set(['/a']);
    const out = newOnly([b(0, '/a'), b(1, '/b'), b(2), b(3, '/b')], taken, 10);
    expect(out.map((x) => [x.id, x.href])).toEqual([[10, '/b'], [11, undefined]]);
    expect(taken.has('/b')).toBe(true);
  });
});
