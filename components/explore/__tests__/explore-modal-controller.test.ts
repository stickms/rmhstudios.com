/**
 * The `~` modal's history entry (components/explore/explore-modal-controller.ts), against a browser history kept in
 * memory: first alone, with a stand-in router, for the presses that race a Back or a navigation; then under a real
 * TanStack router on the same history, to pin that opening, closing and arriving with `?explore` never move the
 * router's location or run a loader again.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createBrowserHistory, createRootRoute, createRoute, createRouter } from '@tanstack/react-router';
import {
  BACK_TIMEOUT_MS,
  createExploreModalController,
  type ExploreModalControllerDeps,
} from '../explore-modal-controller';
import { EXPLORE_STATE_KEY, isExploreEntry } from '@/lib/explore-modal';
import {
  installExplorePopGuard,
  resetExplorePopGuard,
  setExplorePopHandler,
  takePendingExploreOpen,
} from '@/lib/explore-pop-guard';

const ORIGIN = 'https://rmh.test';

/**
 * A browser's session history: entries, the current one, and `popstate` after a step, a task later as browsers do.
 * Its methods live on the prototype, like `History`'s, so the router's patches to the instance leave them reachable.
 */
class FakeHistory {
  entries: { state: unknown; url: URL }[];
  index = 0;
  constructor(
    private win: FakeWindow,
    href: string,
    state: unknown,
  ) {
    this.entries = [{ state, url: new URL(href, ORIGIN) }];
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
  /** A call without an address keeps the current one, as the browser does. */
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
  constructor(href: string, state: unknown = null) {
    super();
    this.history = new FakeHistory(this, href, state);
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
  /** The address in the bar, as `here()` reads it. */
  at() {
    return `${this.location.pathname}${this.location.search}${this.location.hash}`;
  }
}

/** Let queued steps (`popstate`, the router's loads) run. */
async function settle() {
  for (let i = 0; i < 8; i += 1) await new Promise((resolve) => setTimeout(resolve, 0));
}

function sameAddress(a: string, b: string) {
  const x = new URL(a, ORIGIN);
  const y = new URL(b, ORIGIN);
  return x.pathname === y.pathname && x.search === y.search && x.hash === y.hash;
}

/** The controller's history, through the prototype as the host goes through `History.prototype`. */
function historyOf(win: FakeWindow): ExploreModalControllerDeps['history'] {
  return {
    state: () => win.history.state,
    href: () => win.at(),
    push: (state, to) => FakeHistory.prototype.pushState.call(win.history, state, '', to),
    replace: (state, to) => FakeHistory.prototype.replaceState.call(win.history, state, '', to),
    back: () => win.history.back(),
  };
}

beforeEach(() => {
  resetExplorePopGuard();
  vi.stubGlobal('History', FakeHistory);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  resetExplorePopGuard();
});

describe('the modal and its entry, with a stand-in router', () => {
  function setup(href = '/u/maya', over: Partial<ExploreModalControllerDeps> = {}) {
    const win = new FakeWindow(href, { __TSR_key: 'maya', __TSR_index: 0 });
    let showing = href;
    let pending = false;
    const navigations: { href: string; replace: boolean }[] = [];
    const changes: boolean[] = [];
    const controller = createExploreModalController({
      history: historyOf(win),
      router: {
        showing: () => showing,
        pending: () => pending,
        navigate: (to, { replace }) => {
          navigations.push({ href: to, replace });
          if (replace) win.history.replaceState({ __TSR_key: to }, '', to);
          else win.history.pushState({ __TSR_key: to }, '', to);
          showing = to;
        },
      },
      available: () => true,
      sameAddress,
      onChange: (open) => changes.push(open),
      setTimer: (fn, ms) => {
        const id = setTimeout(fn, ms);
        return () => clearTimeout(id);
      },
      takePending: () => false,
      ...over,
    });
    installExplorePopGuard(win as never);
    setExplorePopHandler(controller.onPop);
    let routerHeard = 0;
    win.addEventListener('popstate', () => (routerHeard += 1));
    return {
      win,
      controller,
      navigations,
      changes,
      routerHeard: () => routerHeard,
      setPending: (next: boolean) => (pending = next),
      setShowing: (next: string) => (showing = next),
    };
  }

  it('opens on its own entry, and closing steps back off it without the router hearing', async () => {
    const t = setup();
    t.controller.request('toggle');
    expect(t.controller.isOpen()).toBe(true);
    expect(t.win.at()).toBe('/u/maya?explore');
    expect(isExploreEntry(t.win.history.state)).toBe(true);
    expect((t.win.history.state as Record<string, unknown>).__TSR_key).toBe('maya');
    t.controller.request('toggle');
    expect(t.controller.isOpen()).toBe(false);
    await settle();
    expect(t.win.at()).toBe('/u/maya');
    expect(t.win.history.length).toBe(2);
    expect(t.routerHeard()).toBe(0);
    // Forward onto the entry opens it again, and the router does not hear that either.
    t.win.history.forward();
    await settle();
    expect(t.controller.isOpen()).toBe(true);
    expect(t.routerHeard()).toBe(0);
  });

  it('ignores ~ while the Back that closes it is on its way, then opens on the next press', async () => {
    const t = setup();
    t.controller.request('toggle');
    t.controller.request('toggle');
    t.controller.request('toggle');
    expect(t.controller.isOpen()).toBe(false);
    await settle();
    expect(t.controller.isOpen()).toBe(false);
    expect(t.changes).toEqual([true, false]);
    expect(t.win.at()).toBe('/u/maya');
    t.controller.request('toggle');
    expect(t.controller.isOpen()).toBe(true);
    expect(t.win.history.length).toBe(2);
  });

  it('does nothing while the router is between pages, and drops its entry left on top of a page it is not over', () => {
    const t = setup();
    t.setPending(true);
    t.controller.request('open');
    expect(t.controller.isOpen()).toBe(false);
    expect(t.win.history.length).toBe(1);
    t.setPending(false);
    // An entry of the modal's that the page arrived under (a press from before this fix, a stale tab).
    t.win.history.pushState({ __TSR_key: 'lee', [EXPLORE_STATE_KEY]: true }, '', '/u/lee?explore');
    t.setShowing('/u/lee');
    t.controller.routeSettled(true);
    expect(t.win.at()).toBe('/u/lee');
    expect(isExploreEntry(t.win.history.state)).toBe(false);
    expect((t.win.history.state as Record<string, unknown>).__TSR_key).toBe('lee');
  });

  it('an opening the guard asked for while the router was still loading waits for the page to land', () => {
    let pending = true;
    const t = setup('/u/maya', {
      takePending: (() => {
        let once = true;
        return () => {
          const was = once;
          once = false;
          return was;
        };
      })(),
      router: { showing: () => '/u/maya', pending: () => pending, navigate: () => {} },
    });
    t.controller.routeSettled(false);
    expect(t.controller.isOpen()).toBe(false);
    expect(t.win.history.length).toBe(1);
    pending = false;
    t.controller.routeSettled(false);
    expect(t.controller.isOpen()).toBe(true);
    expect(t.win.at()).toBe('/u/maya?explore');
    // Asked once, opened once.
    t.controller.request('close');
    t.controller.routeSettled(false);
    expect(t.controller.isOpen()).toBe(false);
  });

  it('follows a link once the Back has landed, so the history holds the page and then the link', async () => {
    const t = setup();
    t.controller.request('open');
    t.controller.follow('/explore?q=photo');
    expect(t.navigations).toEqual([]);
    await settle();
    expect(t.navigations).toEqual([{ href: '/explore?q=photo', replace: false }]);
    expect(t.win.history.entries.map((e) => e.url.pathname + e.url.search)).toEqual(['/u/maya', '/explore?q=photo']);
  });

  it('when the Back never lands, replaces its own entry with the link rather than stacking on it', () => {
    vi.useFakeTimers();
    const win = new FakeWindow('/u/maya', {});
    const navigations: { href: string; replace: boolean }[] = [];
    const controller = createExploreModalController({
      // A browser that drops the Back.
      history: { ...historyOf(win), back: () => {} },
      router: {
        showing: () => '/u/maya',
        pending: () => false,
        navigate: (to, { replace }) => {
          navigations.push({ href: to, replace });
          if (replace) win.history.replaceState({}, '', to);
          else win.history.pushState({}, '', to);
        },
      },
      available: () => true,
      sameAddress,
      onChange: () => {},
      setTimer: (fn, ms) => {
        const id = setTimeout(fn, ms);
        return () => clearTimeout(id);
      },
      takePending: () => false,
    });
    controller.request('open');
    controller.follow('/u/lee');
    vi.advanceTimersByTime(BACK_TIMEOUT_MS - 1);
    expect(navigations).toEqual([]);
    vi.advanceTimersByTime(1);
    expect(navigations).toEqual([{ href: '/u/lee', replace: true }]);
    expect(win.history.entries.map((e) => e.url.pathname + e.url.search)).toEqual(['/u/maya', '/u/lee']);
  });

  it('when the Back never lands on a plain close, the next close steps back off the same entry', () => {
    vi.useFakeTimers();
    const win = new FakeWindow('/u/maya', {});
    let backs = 0;
    const controller = createExploreModalController({
      history: { ...historyOf(win), back: () => (backs += 1) },
      router: { showing: () => '/u/maya', pending: () => false, navigate: () => {} },
      available: () => true,
      sameAddress,
      onChange: () => {},
      setTimer: (fn, ms) => {
        const id = setTimeout(fn, ms);
        return () => clearTimeout(id);
      },
      takePending: () => false,
    });
    controller.request('open');
    controller.request('close');
    vi.advanceTimersByTime(BACK_TIMEOUT_MS);
    controller.request('open');
    expect(win.history.length).toBe(2);
    controller.request('close');
    expect(backs).toBe(2);
  });
});

describe('under a real router: the page underneath is never loaded again', () => {
  async function boot(href: string, state: unknown = null) {
    const win = new FakeWindow(href, state);
    vi.stubGlobal('window', win);
    // As app/router.tsx: the guard first, then the router's history.
    installExplorePopGuard(win as never);
    const loads: Record<string, number> = {};
    const root = createRootRoute();
    const user = createRoute({
      getParentRoute: () => root,
      path: '/u/$name',
      // As `/news` and the ladder's lists: the whole search is the loader's input.
      loaderDeps: ({ search }) => search,
      loader: ({ params }) => {
        loads[params.name] = (loads[params.name] ?? 0) + 1;
      },
    });
    const router = createRouter({
      routeTree: root.addChildren([user]),
      history: createBrowserHistory({ window: win as never }),
      isServer: false,
    });
    // React's <Transitioner> does this in the app.
    router.history.subscribe(() => void router.load());
    await router.load();
    const controller = createExploreModalController({
      history: historyOf(win),
      router: {
        showing: () => router.history.location.href,
        pending: () => router.state.status === 'pending',
        navigate: (to, { replace }) => void router.navigate({ href: to, replace }),
      },
      available: () => true,
      sameAddress,
      onChange: () => {},
      setTimer: (fn, ms) => {
        const id = setTimeout(fn, ms);
        return () => clearTimeout(id);
      },
    });
    setExplorePopHandler(controller.onPop);
    const key = () => router.state.location.state.__TSR_key;
    return { win, router, controller, loads, key };
  }

  it('opens and closes over the page with its location, its key and its loader untouched', async () => {
    const t = await boot('/u/maya?tab=posts');
    const key = t.key();
    t.controller.request('open');
    await settle();
    expect(t.win.at()).toBe('/u/maya?tab=posts&explore');
    expect(t.router.state.location.href).toBe('/u/maya?tab=posts');
    t.controller.request('close');
    await settle();
    expect(t.win.at()).toBe('/u/maya?tab=posts');
    expect(t.router.state.location.href).toBe('/u/maya?tab=posts');
    expect(t.key()).toBe(key);
    expect(t.loads).toEqual({ maya: 1 });
  });

  it('arriving with ?explore: the router reads the page alone, loads it once, and the modal opens over it', async () => {
    const t = await boot('/u/maya?tab=posts&explore');
    expect(t.router.state.location.href).toBe('/u/maya?tab=posts');
    const key = t.key();
    t.controller.routeSettled(false);
    await settle();
    expect(t.controller.isOpen()).toBe(true);
    expect(t.win.at()).toBe('/u/maya?tab=posts&explore');
    t.controller.request('close');
    await settle();
    expect(t.controller.isOpen()).toBe(false);
    expect(t.router.state.location.href).toBe('/u/maya?tab=posts');
    expect(t.key()).toBe(key);
    expect(t.loads).toEqual({ maya: 1 });
    expect(takePendingExploreOpen()).toBe(false);
  });

  it('Back onto its entry left under another page: one load for the page, none for the modal, and it opens', async () => {
    const t = await boot('/u/maya');
    t.controller.request('open');
    // The router moves on while the modal is open (a navigation it did not start); its entry stays under the new page.
    await t.router.navigate({ to: '/u/$name', params: { name: 'lee' } });
    await settle();
    t.controller.routeSettled(true);
    expect(t.controller.isOpen()).toBe(false);
    expect(t.loads).toEqual({ maya: 1, lee: 1 });
    t.win.history.back();
    await settle();
    expect(t.router.state.location.href).toBe('/u/maya');
    t.controller.routeSettled(true);
    await settle();
    expect(t.controller.isOpen()).toBe(true);
    expect(t.win.at()).toBe('/u/maya?explore');
    expect(t.router.state.location.href).toBe('/u/maya');
    // The page's own Back to it: one load, as for any page. Opening and closing over it: none.
    expect(t.loads).toEqual({ maya: 2, lee: 1 });
    t.controller.request('close');
    await settle();
    expect(t.win.at()).toBe('/u/maya');
    expect(t.router.state.location.href).toBe('/u/maya');
    expect(t.loads).toEqual({ maya: 2, lee: 1 });
  });
});
