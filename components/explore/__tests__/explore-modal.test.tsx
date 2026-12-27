/**
 * Explore over the page (`~`, components/explore/ExploreModal.tsx) as the server would render its sheet: a labelled
 * title, a search form, the way to the full page and the hero, with the hero's own grid as the skeleton while the index
 * loads (never a blank sheet), and a way to try again when it fails. Plus the pure halves: which clicks the modal
 * follows in the app, where a search goes, and the five-minute copy of the index.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o: Record<string, unknown> = {}) =>
      String((o.count === 1 && o.defaultValue_one) || o.defaultValue || k).replace(/\{\{(\w+)\}\}/g, (_, v) =>
        String(o[v]),
      ),
  }),
}));
// `/explore`'s defaults (`q: ''`, `tab: 'top'`) never reach the address: the route strips them (its search middleware).
const exploreHref = (to: string, search?: Record<string, string>) => {
  const kept = Object.entries(search ?? {}).filter(([k, v]) => v !== '' && !(k === 'tab' && v === 'top'));
  return kept.length ? `${to}?${new URLSearchParams(kept).toString()}` : to;
};
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    children,
    to,
    search,
    activeOptions: _a,
    ...rest
  }: {
    children: unknown;
    to: string;
    search?: Record<string, string>;
    activeOptions?: unknown;
  }) => (
    <a href={exploreHref(to, search)} {...rest}>
      {children as never}
    </a>
  ),
}));
vi.mock('../explore-index.css', () => ({}));
vi.mock('../explore-modal.css', () => ({}));
vi.mock('@/components/ui/dialog.css', () => ({}));

import { Dialog } from '@/components/ui/dialog';
import { ExploreModalBody, exploreSearchHref, followableHref, type ExploreMapState } from '../ExploreModal';
import { loadExploreMap, peekExploreMap, resetExploreMap, EXPLORE_MAP_TTL_MS } from '../explore-map-cache';
import { layoutExploreIndex, type ExploreIndexModel } from '@/lib/explore-index';

const model: ExploreIndexModel = {
  ...layoutExploreIndex([
    { id: 'games', href: '/games', leaves: [{ key: 'a', title: 'Altair', href: '/altair' }] },
    { id: 'people', href: '/explore?tab=people', leaves: [{ key: 'u', title: 'Maya', href: '/u/maya', round: true }] },
  ]),
  stats: [{ id: 'people', value: 1284 }],
};

const render = (state: ExploreMapState) =>
  renderToString(
    <Dialog open>
      <ExploreModalBody state={state} onSearch={() => {}} onRetry={() => {}} />
    </Dialog>,
  );

describe('the sheet', () => {
  it('has a title, a search form and a link to the full page, before the index has loaded', () => {
    const html = render({ status: 'loading' });
    // The dialog's title, which names it (`aria-labelledby` on the content points at this id).
    expect(html).toMatch(/<h2 id="[^"]+-title" class="[^"]*xm-title">Explore<\/h2>/);
    expect(html).toMatch(/<form role="search" class="xm-search">/);
    expect(html).toMatch(/<input[^>]*type="search"[^>]*aria-label="Search RMH Studios"/);
    expect(html).toMatch(/<a href="\/explore" class="xm-open">Open Explore/);
    expect(html).toContain('title="Open or close Explore"');
  });

  it("shows the hero's own grid as the skeleton while the index loads: eight rows, the map's pool, three cards", () => {
    const html = render({ status: 'loading' });
    expect(html).toContain('class="xi xm-skeleton" aria-busy="true"');
    // No second, decorative "Explore": the sheet's head already names it.
    expect(html).not.toContain('xi-title');
    expect(html.match(/class="xi-index__row"/g)).toHaveLength(8);
    expect(html).toContain('<div class="xi-map" aria-hidden="true"></div>');
    expect(html.match(/class="xi-stat"/g)).toHaveLength(3);
    expect(html).toContain('data-slot="skeleton"');
    expect(html).not.toContain('<a href="/games"');
  });

  it("shows the hero once the index is in hand, its rows leading to Explore's sections", () => {
    const html = render({ status: 'ready', model });
    expect(html).not.toContain('xm-skeleton');
    expect(html).toContain('href="/explore?tab=games"');
    expect(html).toContain('href="/explore?tab=people"');
    expect(html).toContain('href="/u/maya"');
    expect(html).toContain('1,284 people on RMH');
  });

  it('says so, and offers to try again, when the index could not load', () => {
    const html = render({ status: 'error' });
    expect(html).toContain('role="alert"');
    expect(html).toContain('The map of the site could not load.');
    expect(html).toContain('Try again');
    expect(html).toContain('href="/explore"');
  });

  it('points to Explore when there is nothing to map', () => {
    const html = render({ status: 'ready', model: { hubs: [], stats: [], ties: [] } });
    expect(html).toContain('Nothing to map yet.');
  });
});

describe('links inside the sheet', () => {
  const origin = 'https://rmhstudios.com';
  const plain = { button: 0, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false };
  const a = (href: string, extra: { target?: string; download?: boolean } = {}) => ({
    href,
    target: extra.target,
    hasAttribute: (n: string) => n === 'download' && !!extra.download,
  });

  it('follows a plain click on a link to this site in the app, path, query and hash', () => {
    expect(followableHref(a(`${origin}/u/maya`), plain, origin)).toBe('/u/maya');
    expect(followableHref(a(`${origin}/explore#explore-games`), plain, origin)).toBe('/explore#explore-games');
    expect(followableHref(a(`${origin}/games?kind=app`), plain, origin)).toBe('/games?kind=app');
  });

  it('leaves the browser a modified or secondary click, a new tab, a download and another site', () => {
    expect(followableHref(a(`${origin}/u/maya`), { ...plain, metaKey: true }, origin)).toBeNull();
    expect(followableHref(a(`${origin}/u/maya`), { ...plain, ctrlKey: true }, origin)).toBeNull();
    expect(followableHref(a(`${origin}/u/maya`), { ...plain, shiftKey: true }, origin)).toBeNull();
    expect(followableHref(a(`${origin}/u/maya`), { ...plain, button: 1 }, origin)).toBeNull();
    expect(followableHref(a(`${origin}/u/maya`, { target: '_blank' }), plain, origin)).toBeNull();
    expect(followableHref(a(`${origin}/f.zip`, { download: true }), plain, origin)).toBeNull();
    expect(followableHref(a('https://example.com/b'), plain, origin)).toBeNull();
    expect(followableHref(null, plain, origin)).toBeNull();
  });

  it("sends a search to Explore's results, and an empty one to Explore", () => {
    expect(exploreSearchHref('  photo walks ')).toBe('/explore?q=photo%20walks');
    expect(exploreSearchHref('a&b')).toBe('/explore?q=a%26b');
    expect(exploreSearchHref('   ')).toBe('/explore');
  });
});

describe('the index the sheet fetches', () => {
  afterEach(() => resetExploreMap());

  it('is fetched once and kept five minutes, then fetched again', async () => {
    const fetch = vi.fn(async () => model);
    await loadExploreMap(1_000, fetch);
    await loadExploreMap(1_000 + EXPLORE_MAP_TTL_MS - 1, fetch);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(peekExploreMap(2_000)).toBe(model);
    await loadExploreMap(1_000 + EXPLORE_MAP_TTL_MS, fetch);
    expect(fetch).toHaveBeenCalledTimes(2);
  });

  it('is not kept when the fetch fails, so the next opening asks again', async () => {
    const fail = vi.fn(async (): Promise<ExploreIndexModel> => {
      throw new Error('offline');
    });
    await expect(loadExploreMap(1_000, fail)).rejects.toThrow('offline');
    expect(peekExploreMap(1_000)).toBeNull();
    const ok = vi.fn(async () => model);
    await loadExploreMap(1_001, ok);
    expect(ok).toHaveBeenCalledTimes(1);
  });
});
