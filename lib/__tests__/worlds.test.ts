import { afterEach, describe, expect, it, vi } from 'vitest';
import { LEAVE_EVENT } from '../stale-build';
import { installWorlds, worldOf } from '../worlds';

const IDS: Record<string, string[]> = {
  '/news': ['__root__', '/_site', '/_site/news'],
  '/store': ['__root__', '/_site', '/_site/store'],
  '/login': ['__root__', '/login'],
  '/hearthworks': ['__root__', '/hearthworks'],
  '/altair': ['__root__', '/altair'],
  '/altair/hangar': ['__root__', '/altair', '/altair/hangar'],
  '/games': ['__root__', '/games'],
  '/arcade': ['__root__', '/arcade'],
};

function routerAt(pathname: string) {
  const navigate = vi.fn(async (_options: unknown) => {});
  const router = {
    navigate: navigate as (options: never) => Promise<void>,
    buildLocation: (options: never) => ({ pathname: (options as { to: string }).to }),
    getMatchedRoutes: (path: string) => [(IDS[path] ?? ['__root__']).map((id) => ({ id }))] as const,
    state: { location: { pathname } },
  };
  installWorlds(router);
  return { go: (options: unknown) => router.navigate(options as never), navigate };
}

describe('moves between the site and its games and apps', () => {
  afterEach(() => vi.unstubAllGlobals());
  const browser = (onCall = false) => {
    const sent: string[] = [];
    const self = { dispatchEvent: (event: Event) => sent.push(event.type) } as Record<string, unknown>;
    self.parent = self;
    vi.stubGlobal('window', self);
    vi.stubGlobal('document', { documentElement: { matches: () => onCall }, querySelectorAll: () => [] });
    return sent;
  };

  it('names the world of a page', () => {
    const world = (path: string) => worldOf(path, IDS[path]);
    expect(['/news', '/store', '/login'].map(world)).toEqual(['site', 'site', 'site']);
    expect(world('/hearthworks')).toBe('/hearthworks');
    expect(world('/altair/hangar')).toBe(world('/altair'));
    expect(world('/arcade')).toBe(world('/games'));
  });

  it('loads the page of another world and says it is leaving', async () => {
    const sent = browser();
    const { go, navigate } = routerAt('/news');
    await go({ to: '/hearthworks' });
    expect(navigate).toHaveBeenCalledWith({ to: '/hearthworks', reloadDocument: true });
    await go({ href: '/altair?x=1' });
    expect(navigate).toHaveBeenLastCalledWith({ href: '/altair?x=1', reloadDocument: true });
    expect(sent).toEqual([LEAVE_EVENT, LEAVE_EVENT]);
  });

  it('stays in the document inside a world, for an address with a scheme, and on a call', async () => {
    browser();
    const site = routerAt('/news');
    for (const options of [{ to: '/store' }, { href: 'https://example.com/' }]) {
      await site.go(options);
      expect(site.navigate).toHaveBeenLastCalledWith(options);
    }
    browser(true);
    await site.go({ to: '/hearthworks' });
    expect(site.navigate).toHaveBeenLastCalledWith({ to: '/hearthworks' });
  });
});
