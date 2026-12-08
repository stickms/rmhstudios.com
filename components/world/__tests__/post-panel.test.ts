/**
 * A post opened over the world (components/world/post-panel.ts): its entries in a browser history kept in memory, under
 * a real TanStack router on the same history, with the pop guard ahead of it as in the app. The page under the world
 * is never navigated or loaded again while posts open, stack and close; Back steps back through stacked posts.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createBrowserHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router';
import { installExplorePopGuard, resetExplorePopGuard, setWorldPostPopHandler } from '@/lib/explore-pop-guard';
import {
  BACK_TIMEOUT_MS,
  createPostPanel,
  GHOST_CLICK_MS,
  panelHref,
  postEntry,
  postOf,
  removedBy,
  sameAddress,
  swallowNextClick,
  swallowTapClick,
  WORLD_POST_KEY,
} from '../post-panel';

const ORIGIN = 'https://rmh.test';

/** A browser's session history: `popstate` a task after a step, as browsers do; methods on the prototype, like `History`'s. */
class FakeHistory {
  entries: { state: unknown; url: URL }[];
  index = 0;
  constructor(
    private win: FakeWindow,
    href: string,
  ) {
    this.entries = [{ state: null, url: new URL(href, ORIGIN) }];
  }
  get state() {
    return this.entries[this.index]!.state;
  }
  get length() {
    return this.entries.length;
  }
  get url() {
    return this.entries[this.index]!.url;
  }
  pushState(state: unknown, _title: string, to?: string | null) {
    this.entries.splice(this.index + 1, Infinity, { state, url: new URL(to ?? this.url.href, this.url) });
    this.index += 1;
  }
  replaceState(state: unknown, _title: string, to?: string | null) {
    this.entries[this.index] = { state, url: new URL(to ?? this.url.href, this.url) };
  }
  go(delta: number) {
    const next = this.index + delta;
    if (next < 0 || next >= this.entries.length) return;
    setTimeout(() => {
      this.index = next;
      this.win.dispatchEvent(Object.assign(new Event('popstate'), { state: this.state }));
    }, 0);
  }
  back() {
    this.go(-1);
  }
  forward() {
    this.go(1);
  }
}

class FakeWindow extends EventTarget {
  origin = ORIGIN;
  history: FakeHistory;
  document = { baseURI: `${ORIGIN}/` };
  location: { pathname: string; search: string; hash: string; href: string; origin: string };
  constructor(href: string) {
    super();
    this.history = new FakeHistory(this, href);
    const h = this.history;
    this.location = {
      get pathname() {
        return h.url.pathname;
      },
      get search() {
        return h.url.search;
      },
      get hash() {
        return h.url.hash;
      },
      get href() {
        return h.url.href;
      },
      origin: ORIGIN,
    };
  }
  at() {
    return `${this.location.pathname}${this.location.search}${this.location.hash}`;
  }
}

async function settle() {
  for (let i = 0; i < 8; i += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

beforeEach(() => {
  resetExplorePopGuard();
  vi.stubGlobal('History', FakeHistory);
});
afterEach(() => {
  vi.unstubAllGlobals();
  resetExplorePopGuard();
});

async function boot(href = '/') {
  const win = new FakeWindow(href);
  vi.stubGlobal('window', win);
  // As app/router.tsx: the guard first, then the router's history.
  installExplorePopGuard(win as never);
  const loads: Record<string, number> = {};
  const count = (k: string) => (loads[k] = (loads[k] ?? 0) + 1);
  const root = createRootRoute();
  const home = createRoute({ getParentRoute: () => root, path: '/', loader: () => void count('home') });
  const post = createRoute({
    getParentRoute: () => root,
    path: '/u/$userid/post/$postid',
    loader: ({ params }) => void count(params.postid),
  });
  const router = createRouter({
    routeTree: root.addChildren([home, post]),
    history: createBrowserHistory({ window: win as never }),
    isServer: false,
  });
  router.history.subscribe(() => void router.load());
  await router.load();
  const shown: (string | null)[] = [];
  let available = true;
  const panel = createPostPanel({
    history: {
      state: () => win.history.state,
      href: () => win.at(),
      push: (state, to) => FakeHistory.prototype.pushState.call(win.history, state, '', to),
      go: (delta) => win.history.go(delta),
    },
    showing: () => router.history.location.href,
    available: () => available,
    sameAddress: (a, b) => sameAddress(a, b, ORIGIN),
    onChange: (href) => shown.push(href),
    setTimer: (fn, ms) => {
      const id = setTimeout(fn, ms);
      return () => clearTimeout(id);
    },
  });
  const release = setWorldPostPopHandler(panel.onPop);
  let heard = 0;
  router.history.subscribe(() => (heard += 1));
  return {
    win,
    router,
    panel,
    shown,
    loads,
    release,
    heard: () => heard,
    setAvailable: (next: boolean) => (available = next),
    key: () => router.state.location.state.__TSR_key,
  };
}

describe('a post over the world', () => {
  it('opens on the post’s own address, and Back closes it without the router hearing or loading anything', async () => {
    const t = await boot('/');
    const key = t.key();
    t.panel.show('/u/ada/post/p1');
    expect(t.win.at()).toBe('/u/ada/post/p1');
    expect(t.panel.current()).toBe('/u/ada/post/p1');
    expect(postEntry(t.win.history.state)).toEqual({ depth: 1, base: '/' });
    // A fresh key of its own: the router never takes the entry for the page under it.
    expect((t.win.history.state as Record<string, unknown>).__TSR_key).not.toBe(key);
    await settle();
    expect(t.router.state.location.href).toBe('/');
    t.win.history.back();
    await settle();
    expect(t.panel.current()).toBe(null);
    expect(t.win.at()).toBe('/');
    expect(t.router.state.location.href).toBe('/');
    expect(t.key()).toBe(key);
    expect(t.heard()).toBe(0);
    expect(t.loads).toEqual({ home: 1 });
    expect(t.shown).toEqual(['/u/ada/post/p1', null]);
  });

  it('Back steps back through two stacked posts, then closes', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.panel.show('/u/grace/post/p2');
    expect(t.win.at()).toBe('/u/grace/post/p2');
    expect(postEntry(t.win.history.state)?.depth).toBe(2);
    t.win.history.back();
    await settle();
    expect(t.panel.current()).toBe('/u/ada/post/p1');
    expect(t.win.at()).toBe('/u/ada/post/p1');
    t.win.history.back();
    await settle();
    expect(t.panel.current()).toBe(null);
    expect(t.win.at()).toBe('/');
    // Forward steps onto them again, post by post.
    t.win.history.forward();
    await settle();
    expect(t.panel.current()).toBe('/u/ada/post/p1');
    t.win.history.forward();
    await settle();
    expect(t.panel.current()).toBe('/u/grace/post/p2');
    expect(t.heard()).toBe(0);
    expect(t.router.state.location.href).toBe('/');
    expect(t.loads).toEqual({ home: 1 });
  });

  it('Escape, the close button or a press outside steps back off every entry at once, then runs what follows', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.panel.show('/u/grace/post/p2');
    const then = vi.fn();
    t.panel.close(then);
    // The panel goes at once; what follows waits for the Back to land on the page.
    expect(t.panel.current()).toBe(null);
    expect(then).not.toHaveBeenCalled();
    // Pressed again while the Back is on its way: once is enough.
    t.panel.close();
    t.panel.show('/u/linus/post/p3');
    await settle();
    expect(then).toHaveBeenCalledTimes(1);
    expect(t.win.at()).toBe('/');
    expect(t.panel.current()).toBe(null);
    expect(t.heard()).toBe(0);
    expect(t.loads).toEqual({ home: 1 });
    expect(t.shown).toEqual(['/u/ada/post/p1', '/u/grace/post/p2', null]);
  });

  it('a link followed after closing lands on the page, with the posts gone from the history', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.panel.close(() => void t.router.navigate({ href: '/u/ada/post/p9' }));
    await settle();
    expect(t.win.at()).toBe('/u/ada/post/p9');
    expect(t.router.state.location.href).toBe('/u/ada/post/p9');
    expect(t.win.history.length).toBe(2);
  });

  it('Forward onto an entry when the world cannot take a post is the router’s: the post page loads', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.win.history.back();
    await settle();
    t.setAvailable(false);
    t.win.history.forward();
    await settle();
    expect(t.panel.current()).toBe(null);
    expect(t.router.state.location.pathname).toBe('/u/ada/post/p1');
    expect(t.loads).toEqual({ home: 1, p1: 1 });
  });

  it('lets its handler go only while it is still the one set', async () => {
    const t = await boot('/');
    const other = vi.fn(() => false);
    const releaseOther = setWorldPostPopHandler(other);
    t.release();
    t.win.history.pushState(null, '', '/x');
    t.win.history.back();
    await settle();
    expect(other).toHaveBeenCalled();
    releaseOther();
  });
});

describe('the panel’s entries and its races', () => {
  it('carries only what an entry needs: its own key, the router’s next index and the mark', async () => {
    const t = await boot('/');
    // A foreign mark on the page’s entry (Explore’s, after its Back timed out) stays off the panel’s entries.
    const base = t.win.history.state as Record<string, unknown>;
    t.win.history.replaceState({ ...base, __rmhExplore: true, other: 1 }, '', '/');
    const index = (base.__TSR_index as number) ?? 0;
    t.panel.show('/u/ada/post/p1');
    t.panel.show('/u/grace/post/p2');
    const state = t.win.history.state as Record<string, unknown>;
    expect(Object.keys(state).sort()).toEqual(['__TSR_index', '__TSR_key', WORLD_POST_KEY, 'key'].sort());
    expect(state.__TSR_index).toBe(index + 2);
    expect(state.key).toBe(state.__TSR_key);
  });

  it('a Back that never lands runs what follows all the same, told the entry is still on screen', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    // The browser is slow to step back: the Back is swallowed here.
    const go = vi.spyOn(t.win.history, 'go').mockImplementation(() => {});
    vi.useFakeTimers();
    try {
      const then = vi.fn();
      t.panel.close(then);
      expect(then).not.toHaveBeenCalled();
      vi.advanceTimersByTime(BACK_TIMEOUT_MS + 1);
      expect(then).toHaveBeenCalledWith(true);
      expect(go).toHaveBeenCalledWith(-1);
    } finally {
      vi.useRealTimers();
      go.mockRestore();
    }
  });

  it('a Back that never lands, with nothing to follow, is taken again by the next close', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    const go = vi.spyOn(t.win.history, 'go').mockImplementation(() => {});
    vi.useFakeTimers();
    try {
      t.panel.close();
      vi.advanceTimersByTime(BACK_TIMEOUT_MS + 1);
      go.mockClear();
      t.panel.close();
      expect(go).toHaveBeenCalledWith(-1);
    } finally {
      vi.useRealTimers();
      go.mockRestore();
    }
  });

  it('lets go where it is when the router moves by another way (a toast’s link)', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.panel.reset();
    expect(t.panel.current()).toBe(null);
    expect(t.shown).toEqual(['/u/ada/post/p1', null]);
    // The router went on to another entry: nothing of the panel’s is left, and a step off it is the router’s.
    t.win.history.pushState(null, '', '/notifications');
    expect(t.panel.onPop()).toBe(false);
  });
});

describe('the tap’s trailing click', () => {
  it('is swallowed once, within the window, and only once', () => {
    const target = new EventTarget();
    let fire: (() => void) | null = null;
    swallowNextClick(target, 500, (fn) => ((fire = fn), () => (fire = null)));
    const heard = vi.fn();
    target.addEventListener('click', heard);
    const first = new Event('click', { cancelable: true });
    target.dispatchEvent(first);
    expect(first.defaultPrevented).toBe(true);
    expect(heard).not.toHaveBeenCalled();
    expect(fire).toBe(null);
    target.dispatchEvent(new Event('click', { cancelable: true }));
    expect(heard).toHaveBeenCalledTimes(1);
  });

  it('is let go once the window has passed with no click', () => {
    const target = new EventTarget();
    let fire: (() => void) | null = null;
    swallowNextClick(target, 500, (fn) => ((fire = fn), () => undefined));
    fire!();
    const click = new Event('click', { cancelable: true });
    target.dispatchEvent(click);
    expect(click.defaultPrevented).toBe(false);
  });
});

describe('a tile’s tap that opened a post', () => {
  const tapThen = (pointerType: string) => {
    const target = new EventTarget();
    const waits: number[] = [];
    const cancel = swallowTapClick(pointerType, target, (_fn, ms) => (waits.push(ms), () => undefined));
    const click = new Event('click', { cancelable: true });
    target.dispatchEvent(click);
    return { cancel, waits, swallowed: click.defaultPrevented };
  };
  it('swallows the click a touch’s or a pen’s tap sends after it, for the ghost click’s window', () => {
    for (const kind of ['touch', 'pen']) {
      const t = tapThen(kind);
      expect(t.swallowed).toBe(true);
      expect(t.waits).toEqual([GHOST_CLICK_MS]);
      expect(t.cancel).toBeTypeOf('function');
    }
  });
  it('leaves a mouse’s clicks alone: its click was the tap', () => {
    expect(tapThen('mouse')).toEqual({ cancel: null, waits: [], swallowed: false });
  });
  it('is wired in the overlay: a tile’s link that opened a post swallows the click after the tap, by its pointer', () => {
    const src = readFileSync(join(__dirname, '../WorldOverlay.tsx'), 'utf8');
    const onLink = /onLink: \(href, title, pointerType\) => \{([\s\S]*?)\n {8}\},/.exec(src)?.[1] ?? '';
    // A link that is not a post leaves first; any other is a post just opened, and its tap's click is swallowed.
    expect(onLink).toMatch(/if \(!openPost\(href, title\)\) return follow\(href\);\s*(?:\/\/[^\n]*\n\s*)*swallowTapClick\(pointerType, window, startTimer\);/);
    expect(src).not.toMatch(/swallowNextClick\(/);
  });
});

describe('postOf and panelHref', () => {
  it('names a post page’s address, and nothing else', () => {
    expect(postOf('/u/ada/post/p1')).toEqual({ userid: 'ada', postid: 'p1' });
    expect(postOf('/u/%40ada/post/p1/?ref=x#r')).toEqual({ userid: '@ada', postid: 'p1' });
    expect(postOf('/u/ada')).toBe(null);
    expect(postOf('/u/ada/post/p1/likes')).toBe(null);
    expect(postOf('/tag/news')).toBe(null);
    expect(postOf('https://elsewhere.test/u/ada/post/p1')).toBe(null);
  });

  it('follows a plain click on this origin, and leaves the rest to the browser', () => {
    const plain = { button: 0, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false };
    const a = (href: string, extra: object = {}) => ({ href, ...extra });
    expect(panelHref(a(`${ORIGIN}/u/ada/post/p1`), plain, ORIGIN)).toBe('/u/ada/post/p1');
    expect(panelHref(a(`${ORIGIN}/u/ada?tab=1#x`), plain, ORIGIN)).toBe('/u/ada?tab=1#x');
    expect(panelHref(a(`${ORIGIN}/u/ada`), { ...plain, metaKey: true }, ORIGIN)).toBe(null);
    expect(panelHref(a(`${ORIGIN}/u/ada`), { ...plain, button: 1 }, ORIGIN)).toBe(null);
    expect(panelHref(a(`${ORIGIN}/u/ada`, { target: '_blank' }), plain, ORIGIN)).toBe(null);
    expect(panelHref(a('https://elsewhere.test/'), plain, ORIGIN)).toBe(null);
    expect(panelHref(null, plain, ORIGIN)).toBe(null);
  });
});

describe('a post removed from the panel', () => {
  const post = { id: 'p1', user: { id: 'u-ada', handle: 'ada' } };
  const items = [
    { id: 'p1', user: { id: 'u-ada' } },
    { id: 'r9', actualId: 'p1', user: { id: 'u-grace' } },
    { id: 'p2', user: { id: 'u-ada' } },
    { id: 'p3', user: { id: 'u-grace' } },
  ];
  const tiles = [{ href: '/u/ada/post/p1' }, { href: '/u/ada/post/p2' }, { href: '/u/grace/post/p3' }, { href: '/tag/x' }, {}];

  it('deleted: the post and its reposts leave the feed, and its tile the world', () => {
    const gone = removedBy('delete', post);
    expect(items.filter((i) => !gone.item(i)).map((i) => i.id)).toEqual(['p2', 'p3']);
    expect(tiles.filter((b) => gone.tile(b)).map((b) => b.href)).toEqual(['/u/ada/post/p1']);
  });

  it('its author blocked or muted: every post and tile of theirs leaves', () => {
    for (const why of ['block', 'mute'] as const) {
      const gone = removedBy(why, post);
      expect(items.filter((i) => !gone.item(i)).map((i) => i.id)).toEqual(['r9', 'p3']);
      expect(tiles.filter((b) => gone.tile(b)).map((b) => b.href)).toEqual(['/u/ada/post/p1', '/u/ada/post/p2']);
    }
  });

  it('closes off every entry first, with no page navigated to and no stale entry left', async () => {
    const t = await boot('/');
    t.panel.show('/u/ada/post/p1');
    t.panel.show('/u/grace/post/p2');
    const then = vi.fn();
    t.panel.close(then);
    await settle();
    expect(then).toHaveBeenCalledWith(false);
    expect(t.win.at()).toBe('/');
    expect(t.heard()).toBe(0);
    // Back from the page is the page before it, never a post’s entry.
    expect(t.win.history.index).toBe(0);
  });

  it('the post page hands removal to the panel instead of going home', () => {
    const src = readFileSync(join(__dirname, '../../feed/PostDetail.tsx'), 'utf8');
    expect(src).toContain("onRemove={(why) => (onRemove ? onRemove(why, p) : void navigate({ to: '/' }))}");
    const panel = readFileSync(join(__dirname, '../WorldPost.tsx'), 'utf8');
    expect(panel).toMatch(/<PostDetail[\s\S]*onRemove=\{onRemove\}/);
  });
});

