import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { planetStep } from '../planet';
import type { PrepaintCtx } from '../types';

const NOW = 1_800_000_000_000;

/** Runs the step on a page being read, with what the last page left behind. */
function run(kept: object | null, page: { file?: string; readyState?: string } = {}) {
  vi.stubGlobal('sessionStorage', { getItem: () => (kept ? JSON.stringify(kept) : null) });
  const attrs = new Set<string>();
  const props: Record<string, string> = {};
  const written: string[] = [];
  planetStep({
    html: {
      setAttribute: (name: string) => attrs.add(name),
      style: { setProperty: (name: string, value: string) => (props[name] = value) },
    },
    doc: {
      readyState: page.readyState ?? 'loading',
      querySelector: () => (page.file ? { href: page.file } : null),
      write: (text: string) => written.push(text),
    },
  } as unknown as PrepaintCtx);
  return { still: attrs.has('data-ember-kept'), props, written };
}

describe('the water across a page load', () => {
  beforeEach(() => void vi.useFakeTimers({ now: NOW }));
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });
  const left = { at: NOW - 300, ember: '81 506 21', cost: 20 };

  it('shows the ember where the last page left it', () => {
    const { still, props } = run(left);
    expect(still).toBe(true);
    expect(props).toEqual({ '--ember-x': '81px', '--ember-y': '506px', '--ember-r': '21px' });
  });

  it('waits for a planet that was quick, and for no other', () => {
    expect(run(left, { file: '/planet.js' }).written).toEqual([
      '<script type="module" blocking="render" src="/planet.js"></script>',
    ]);
    expect(run({ ...left, cost: 240 }, { file: '/planet.js' }).written).toEqual([]);
    expect(run({ ...left, cost: undefined }, { file: '/planet.js' }).written).toEqual([]);
  });

  it('never writes into a page already read, nor one without the planet', () => {
    expect(run(left, { file: '/planet.js', readyState: 'complete' }).written).toEqual([]);
    expect(run(left).written).toEqual([]);
  });

  it('does nothing on a first page, after a while, or with the planet out', () => {
    for (const kept of [null, { ...left, at: NOW - 9000 }, { ...left, ember: '' }]) {
      expect(run(kept).still).toBe(false);
    }
  });
});
