// @vitest-environment node
/**
 * A page arriving takes one fade (lib/route-arrival.ts): the column fades from 40% and every fade inside it that would
 * run at the same time is stood down, in the arrival commit and while the page's fade runs. No DOM library in this
 * suite: a small stand-in for the document, the column and a MutationObserver covers it.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { markRouteArrival } from '../route-arrival';

interface FakeEl {
  style: Record<string, string>;
}
const el = (): FakeEl => ({ style: {} });

function setup(inner: FakeEl[], attrs: Record<string, string> = {}) {
  const observers: Array<() => void> = [];
  const scope = {
    querySelectorAll: vi.fn(() => inner),
  };
  const root = { dataset: {} as Record<string, string>, getAttribute: (name: string) => attrs[name] ?? null };
  vi.stubGlobal('document', {
    documentElement: root,
    getElementById: (id: string) => (id === 'main-content' ? scope : null),
    body: scope,
  });
  vi.stubGlobal(
    'MutationObserver',
    class {
      private cb: () => void;
      constructor(cb: () => void) {
        this.cb = cb;
      }
      observe() {
        observers.push(this.cb);
      }
      disconnect() {
        observers.splice(observers.indexOf(this.cb), 1);
      }
    },
  );
  return { scope, root, observers };
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('page arrival: one fade', () => {
  it('stamps the window, then stands down the inner fades in the commit, before the frame', async () => {
    vi.useFakeTimers();
    const inner = [el(), el()];
    const { scope, root } = setup(inner);
    markRouteArrival('site');
    expect(root.dataset.routeArrival).toBe('site');
    // Not yet: the commit may not have inserted the page.
    expect(inner[0].style.animation).toBeUndefined();
    await Promise.resolve();
    expect(inner.map((e) => e.style.animation)).toEqual(['none', 'none']);
    const selector = (scope.querySelectorAll.mock.calls[0] as unknown[])[0] as string;
    // Only below the column's direct children, which take the page's fade; images the media reveal would fade too.
    expect(selector).toContain(':scope > * .arrive');
    expect(selector).toContain("img[data-loaded='reveal']");
    vi.advanceTimersByTime(320);
    expect(root.dataset.routeArrival).toBeUndefined();
  });

  it('stands down what arrives while the page fades, and stops watching when the fade is done', async () => {
    vi.useFakeTimers();
    const inner: FakeEl[] = [];
    const { observers } = setup(inner);
    markRouteArrival('site');
    await Promise.resolve();
    expect(observers).toHaveLength(1);
    const late = el();
    inner.push(late);
    observers[0]();
    expect(late.style.animation).toBe('none');
    vi.advanceTimersByTime(160);
    expect(observers).toHaveLength(0);
  });

  it('stamps nothing under Still, whoever calls it', async () => {
    vi.useFakeTimers();
    const inner = [el()];
    const { root, observers } = setup(inner, { 'data-jelly-motion': 'still' });
    markRouteArrival('app');
    await Promise.resolve();
    expect(root.dataset.routeArrival).toBeUndefined();
    expect(inner[0].style.animation).toBeUndefined();
    expect(observers).toHaveLength(0);
  });
});
