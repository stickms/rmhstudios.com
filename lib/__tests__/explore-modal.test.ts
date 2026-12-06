/**
 * The `~` modal's address (lib/explore-modal.ts): the page's own with `?explore` added while it is open, and exactly the
 * page's own once it closes, every other byte unchanged. The host compares these with the router's idea of the address
 * to tell a Back off the modal's entry (its own to answer) from a Back to another page (the router's).
 */
import { describe, expect, it } from 'vitest';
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
  it('stops a Back or Forward the modal claims before any later listener hears it, and passes the rest on', async () => {
    const { installExplorePopGuard, setExplorePopHandler } = await import('@/lib/explore-pop-guard');
    const realWindow = (globalThis as { window?: unknown }).window;
    const win = new EventTarget();
    (globalThis as Record<string, unknown>).window = win;
    try {
      installExplorePopGuard();
      installExplorePopGuard();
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
    } finally {
      (globalThis as Record<string, unknown>).window = realWindow;
    }
  });
});
