/**
 * The `~` modal's address (lib/explore-modal.ts): the page's own with `?explore` added while it is open, and exactly the
 * page's own once it closes, every other byte unchanged. The host compares these with the router's idea of the address
 * to tell a Back off the modal's entry (its own to answer) from a Back to another page (the router's).
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  EXPLORE_STATE_KEY,
  exploreModalAvailable,
  exploreModalIsOpen,
  hasExploreParam,
  isExploreEntry,
  isExplorePath,
  markExploreEntry,
  unmarkExploreEntry,
  withExploreParam,
  withoutExploreParam,
} from '@/lib/explore-modal';

describe('the address while the modal is open', () => {
  it("adds ?explore once, as a bare key, after the page's own params and before the hash", () => {
    expect(withExploreParam('/')).toBe('/?explore');
    expect(withExploreParam('/u/maya')).toBe('/u/maya?explore');
    expect(withExploreParam('/tag/photography?sort=top')).toBe('/tag/photography?sort=top&explore');
    expect(withExploreParam('/blog/a?p=2#comments')).toBe('/blog/a?p=2&explore#comments');
    expect(withExploreParam('/u/maya?explore')).toBe('/u/maya?explore');
    expect(withExploreParam('/u/maya?explore=1&tab=posts')).toBe('/u/maya?tab=posts&explore');
  });

  it('removes it and nothing else, leaving every other param spelled as it was', () => {
    expect(withoutExploreParam('/u/maya?explore')).toBe('/u/maya');
    expect(withoutExploreParam('/tag/photography?sort=top&explore')).toBe('/tag/photography?sort=top');
    expect(withoutExploreParam('/news?q=a+b&explore=&page=2#x')).toBe('/news?q=a+b&page=2#x');
    expect(withoutExploreParam('/search?q=%E2%9C%93&explore')).toBe('/search?q=%E2%9C%93');
    expect(withoutExploreParam('/u/maya?explorer=1')).toBe('/u/maya?explorer=1');
    expect(withoutExploreParam('/u/maya')).toBe('/u/maya');
  });

  it('round-trips: closing gives back exactly the address that was open', () => {
    for (const href of ['/', '/u/maya', '/tag/photography?sort=top', '/news?q=a+b&page=2#x', '/c/x?tab=about#top']) {
      expect(withoutExploreParam(withExploreParam(href))).toBe(href);
    }
  });

  it('reads the param from a search string, with or without its ?', () => {
    expect(hasExploreParam('?explore')).toBe(true);
    expect(hasExploreParam('explore')).toBe(true);
    expect(hasExploreParam('?tab=posts&explore=1')).toBe(true);
    expect(hasExploreParam('?%65xplore')).toBe(true);
    expect(hasExploreParam('?explorer')).toBe(false);
    expect(hasExploreParam('?q=explore')).toBe(false);
    expect(hasExploreParam('')).toBe(false);
  });
});

describe('the history entry the modal writes', () => {
  it("keeps the router's keys and adds its own mark", () => {
    const state = { __TSR_index: 4, __TSR_key: 'k', key: 'k' };
    const marked = markExploreEntry(state);
    expect(marked).toEqual({ ...state, [EXPLORE_STATE_KEY]: true });
    expect(isExploreEntry(marked)).toBe(true);
    expect(isExploreEntry(state)).toBe(false);
    expect(isExploreEntry(null)).toBe(false);
    expect(unmarkExploreEntry(marked)).toEqual(state);
    expect(markExploreEntry(null)).toEqual({ [EXPLORE_STATE_KEY]: true });
  });
});

describe('where the modal opens', () => {
  const doc = (opts: { path?: string; surface?: boolean; appRoute?: boolean; open?: boolean } = {}) =>
    ({
      location: { pathname: opts.path ?? '/' },
      querySelector: (sel: string) => (sel === '#main-content' && opts.surface !== false ? {} : null),
      documentElement: {
        classList: { contains: (c: string) => c === 'app-route' && !!opts.appRoute },
        getAttribute: (k: string) => (k === 'data-explore-modal' && opts.open ? 'open' : null),
      },
    }) as unknown as Document;

  it('on every site page, at any width, but not on Explore itself', () => {
    expect(exploreModalAvailable(doc({ path: '/' }))).toBe(true);
    expect(exploreModalAvailable(doc({ path: '/u/maya' }))).toBe(true);
    expect(exploreModalAvailable(doc({ path: '/explore' }))).toBe(false);
    expect(exploreModalAvailable(doc({ path: '/explore/' }))).toBe(false);
    expect(isExplorePath('/explorers')).toBe(false);
  });

  it('never in a full-screen game or app, nor without a document', () => {
    expect(exploreModalAvailable(doc({ surface: false }))).toBe(false);
    expect(exploreModalAvailable(doc({ appRoute: true }))).toBe(false);
    expect(exploreModalAvailable(undefined)).toBe(false);
  });

  it('reads whether it is open from the root', () => {
    expect(exploreModalIsOpen(doc({ open: true }))).toBe(true);
    expect(exploreModalIsOpen(doc())).toBe(false);
  });
});

describe('the guard ahead of the router (lib/explore-pop-guard.ts)', () => {
  /** A window whose address and history the guard reads, with a listener list in order of installation. */
  function fakeWindow(href: string, state: unknown = null) {
    const target = new EventTarget();
    const url = new URL(href, 'https://rmh.test');
    const win = {
      location: { pathname: url.pathname, search: url.search, hash: url.hash },
      history: {
        state,
        replaceState(next: unknown, _title: string, to: string) {
          const u = new URL(to, 'https://rmh.test');
          win.history.state = next;
          Object.assign(win.location, { pathname: u.pathname, search: u.search, hash: u.hash });
        },
      },
      addEventListener: target.addEventListener.bind(target),
      dispatchEvent: target.dispatchEvent.bind(target),
    };
    return win;
  }
  const at = (win: ReturnType<typeof fakeWindow>) =>
    `${win.location.pathname}${win.location.search}${win.location.hash}`;

  beforeEach(async () => {
    (await import('@/lib/explore-pop-guard')).resetExplorePopGuard();
    // The guard writes through `History.prototype`, past any patch on the instance; here the instance is the history.
    vi.stubGlobal('History', {
      prototype: {
        replaceState(this: { replaceState: (...args: unknown[]) => void }, ...args: unknown[]) {
          this.replaceState(...args);
        },
      },
    });
  });
  afterEach(() => vi.unstubAllGlobals());

  it('stops a Back or Forward the modal claims before any later listener hears it, and passes the rest on', async () => {
    const { installExplorePopGuard, setExplorePopHandler } = await import('@/lib/explore-pop-guard');
    const win = fakeWindow('/u/maya');
    installExplorePopGuard(win as never);
    installExplorePopGuard(win as never);
    let routerHeard = 0;
    win.addEventListener('popstate', () => (routerHeard += 1));
    win.dispatchEvent(new Event('popstate'));
    expect(routerHeard).toBe(1);
    setExplorePopHandler(() => true);
    win.dispatchEvent(new Event('popstate'));
    expect(routerHeard).toBe(1);
    setExplorePopHandler(() => false);
    win.dispatchEvent(new Event('popstate'));
    expect(routerHeard).toBe(2);
    setExplorePopHandler(null);
    win.dispatchEvent(new Event('popstate'));
    expect(routerHeard).toBe(3);
  });

  it('takes ?explore off an arriving address before the router reads it, keeping the state and every other byte', async () => {
    const { installExplorePopGuard, takePendingExploreOpen } = await import('@/lib/explore-pop-guard');
    const state = { __TSR_key: 'k1', __TSR_index: 3, [EXPLORE_STATE_KEY]: true };
    const win = fakeWindow('/news?q=a+b&explore&page=2#top', state);
    installExplorePopGuard(win as never);
    expect(at(win)).toBe('/news?q=a+b&page=2#top');
    expect(win.history.state).toBe(state);
    expect(takePendingExploreOpen()).toBe(true);
    expect(takePendingExploreOpen()).toBe(false);
  });

  it('leaves an address without the param, and Explore itself, alone', async () => {
    const { stripExploreParam, takePendingExploreOpen } = await import('@/lib/explore-pop-guard');
    for (const href of ['/u/maya', '/u/maya?explorer=1', '/explore?explore', '/explore/?q=x&explore']) {
      const win = fakeWindow(href);
      expect(stripExploreParam(win as never)).toBe(false);
      expect(new URL(href, 'https://rmh.test').pathname + new URL(href, 'https://rmh.test').search).toBe(at(win));
    }
    expect(takePendingExploreOpen()).toBe(false);
  });

  it('leaves a full-screen game or app alone, so no opening waits for the next site page', async () => {
    const { stripExploreParam, takePendingExploreOpen } = await import('@/lib/explore-pop-guard');
    const doc = { documentElement: { classList: { contains: (c: string) => c === 'app-route' } } };
    vi.stubGlobal('document', doc);
    try {
      const win = fakeWindow('/games/void-breaker?explore');
      expect(stripExploreParam(win as never)).toBe(false);
      expect(at(win)).toBe('/games/void-breaker?explore');
      expect(takePendingExploreOpen()).toBe(false);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('takes the param off a step the modal leaves to the router (Back onto its entry over the page before)', async () => {
    const { installExplorePopGuard, setExplorePopHandler, takePendingExploreOpen } =
      await import('@/lib/explore-pop-guard');
    const win = fakeWindow('/u/lee');
    installExplorePopGuard(win as never);
    let routerSaw = '';
    win.addEventListener('popstate', () => (routerSaw = at(win)));
    setExplorePopHandler(() => false);
    win.history.replaceState({ [EXPLORE_STATE_KEY]: true, __TSR_key: 'maya' }, '', '/u/maya?explore');
    win.dispatchEvent(new Event('popstate'));
    expect(routerSaw).toBe('/u/maya');
    expect(isExploreEntry(win.history.state)).toBe(true);
    expect(takePendingExploreOpen()).toBe(true);
    // A step the modal claims keeps its address.
    setExplorePopHandler(() => true);
    win.history.replaceState({ [EXPLORE_STATE_KEY]: true }, '', '/u/maya?explore');
    win.dispatchEvent(new Event('popstate'));
    expect(at(win)).toBe('/u/maya?explore');
    expect(takePendingExploreOpen()).toBe(false);
  });
});
