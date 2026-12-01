// @vitest-environment node
/**
 * The margin's lists on a page with no app (components/reading/margin-island.tsx): mounted only where the margin is
 * displayed, after the search field, once; never on a phone, never without a margin. The suite is `node` (the repo has no
 * DOM environment), so the document is a small fake and React's `createRoot` is a recorder;
 * `testing/e2e` and the browser checks in docs/static-articles.md drive the real thing.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const rendered = vi.hoisted(() => ({ roots: [] as { host: unknown; tree: unknown }[] }));

vi.mock('react-dom/client', () => ({
  createRoot: (host: unknown) => ({ render: (tree: unknown) => rendered.roots.push({ host, tree }) }),
}));
vi.mock('@/components/shell/MarginLists', () => ({ default: () => null }));
vi.mock('../ReadingIslandProviders', () => ({ ReadingIslandProviders: () => null }));

import { mountMarginLists } from '../margin-island';

type Listener = () => void;

function fakeDocument(withMargin = true) {
  const placed: { host: FakeElement }[] = [];
  const search = { after: (host: FakeElement) => placed.push({ host }) };
  const margin = { querySelector: (sel: string) => (sel === 'form.site-margin__search' ? search : null) };
  interface FakeElement {
    style: Record<string, string>;
    attrs: Record<string, string>;
    setAttribute(name: string, value: string): void;
  }
  const doc = {
    querySelector: (sel: string) => (withMargin && sel === 'aside.site-margin' ? margin : null),
    createElement: (): FakeElement => ({
      style: {},
      attrs: {},
      setAttribute(name, value) {
        this.attrs[name] = value;
      },
    }),
  } as unknown as Document;
  return { doc, placed };
}

function stubViewport(matches: boolean) {
  const listeners = new Set<Listener>();
  const query = {
    matches,
    addEventListener: (_: string, fn: Listener) => listeners.add(fn),
    removeEventListener: (_: string, fn: Listener) => listeners.delete(fn),
  };
  vi.stubGlobal('window', { matchMedia: () => query });
  // Idle work runs at once in the test.
  vi.stubGlobal('requestIdleCallback', (run: () => void) => run());
  return {
    widen() {
      query.matches = true;
      for (const fn of [...listeners]) fn();
    },
    listeners,
  };
}

const flush = () => new Promise((r) => setTimeout(r, 20));

describe('mountMarginLists', () => {
  beforeEach(() => {
    rendered.roots.length = 0;
  });
  afterEach(() => vi.unstubAllGlobals());

  it('renders the lists in a box-less host right after the search field on a wide viewport', async () => {
    stubViewport(true);
    const { doc, placed } = fakeDocument();
    mountMarginLists(doc);
    await flush();
    expect(placed).toHaveLength(1);
    expect(placed[0].host.style.display).toBe('contents');
    expect(placed[0].host.attrs['data-rmh-margin-lists']).toBe('');
    expect(rendered.roots).toHaveLength(1);
    expect(rendered.roots[0].host).toBe(placed[0].host);
  });

  it('does nothing below the margin width, and mounts once if the window widens', async () => {
    const viewport = stubViewport(false);
    const { doc, placed } = fakeDocument();
    mountMarginLists(doc);
    await flush();
    expect(placed).toHaveLength(0);
    expect(viewport.listeners.size).toBe(1);
    viewport.widen();
    viewport.widen();
    await flush();
    expect(placed).toHaveLength(1);
    expect(rendered.roots).toHaveLength(1);
    expect(viewport.listeners.size).toBe(0);
  });

  it('does nothing when the page has no margin', async () => {
    stubViewport(true);
    const { doc, placed } = fakeDocument(false);
    mountMarginLists(doc);
    await flush();
    expect(placed).toHaveLength(0);
    expect(rendered.roots).toHaveLength(0);
  });
});
