import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { orbitTransitionTypes, setOrbitTurn } from '@/lib/orbit-transition';
import { installOrbitDeparture, installOrbitTurn } from '@/lib/orbit-turn';

type Info = { fromLocation?: { pathname: string }; toLocation: { pathname: string }; pathChanged: boolean };

function fakeRouter() {
  const subs = new Map<string, ((info: Info) => void)[]>();
  return {
    subscribe(event: string, fn: (info: Info) => void) {
      subs.set(event, [...(subs.get(event) ?? []), fn]);
      return () =>
        subs.set(
          event,
          (subs.get(event) ?? []).filter((f) => f !== fn),
        );
    },
    emit(event: string, info: Info) {
      (subs.get(event) ?? []).forEach((fn) => fn(info));
    },
  };
}

const move = (from: string, to: string): Info => ({
  fromLocation: { pathname: from },
  toLocation: { pathname: to },
  pathChanged: from !== to,
});

/** A child of <main> that records the animations started on it and whether each is still running. */
function fakeChild() {
  const runs: { to: Keyframe; duration: number; cancelled: boolean }[] = [];
  return {
    runs,
    running: () => runs.filter((r) => !r.cancelled),
    animate(to: Keyframe, opts: { duration: number }) {
      const run = { to, duration: opts.duration, cancelled: false };
      runs.push(run);
      return { cancel: () => void (run.cancelled = true) };
    },
  };
}

function fakeDocument() {
  const attrs = new Map<string, string>();
  const inline = new Map<string, string>();
  const html = {
    getAttribute: (k: string) => attrs.get(k) ?? null,
    setAttribute: (k: string, v: string) => void attrs.set(k, v),
    removeAttribute: (k: string) => void attrs.delete(k),
    hasAttribute: (k: string) => attrs.has(k),
    style: {
      getPropertyValue: (k: string) => inline.get(k) ?? '',
      setProperty: (k: string, v: string) => inline.set(k, v),
    },
  };
  const links = ['/', '/news', '/store'].map((href) => ({ getAttribute: () => href }));
  const child = fakeChild();
  const main = { children: [child] };
  return {
    child,
    documentElement: html,
    startViewTransition: () => ({}),
    querySelector: (sel: string) => (sel === '.site-shell' ? {} : sel === '.site-shell .site-main' ? main : null),
    querySelectorAll: () => links,
    getElementById: () => null,
  };
}

describe('the orbit departure', () => {
  let doc: ReturnType<typeof fakeDocument>;
  beforeEach(() => {
    doc = fakeDocument();
    vi.stubGlobal('document', doc);
    vi.stubGlobal('window', { matchMedia: () => ({ matches: false }) });
    vi.stubGlobal('CSS', { supports: (query: string) => query !== '-moz-appearance' });
    vi.stubGlobal('Element', { prototype: { animate: () => ({}) } });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('swings the column away at the click and stops the swing at the commit', () => {
    const router = fakeRouter();
    const off = installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.child.running()).toHaveLength(1);
    expect(doc.child.running()[0]?.to.transform).toContain('translateX(-10px)');
    expect(doc.child.running()[0]?.duration).toBeCloseTo(132);
    router.emit('onLoad', move('/news', '/store'));
    expect(doc.child.running()).toHaveLength(0);
    router.emit('onBeforeNavigate', move('/store', '/'));
    expect(doc.child.running()[0]?.to.transform).toContain('translateX(10px)');
    off();
    expect(doc.child.running()).toHaveLength(0);
  });

  it('mirrors the swing in Arabic and runs at the fixed tempo', () => {
    const router = fakeRouter();
    installOrbitDeparture(router);
    doc.documentElement.setAttribute('dir', 'rtl');
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.child.running()[0]?.to.transform).toContain('translateX(10px)');
    // 220ms times the fixed tempo (lib/tempo.ts), whatever the reader's pace.
    expect(doc.child.running()[0]?.duration).toBeCloseTo(132);
  });

  it('starts one swing at a time: a second click replaces the first', () => {
    const router = fakeRouter();
    installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/store'));
    router.emit('onBeforeNavigate', move('/news', '/'));
    expect(doc.child.running()).toHaveLength(1);
    expect(doc.child.runs).toHaveLength(2);
  });

  it('does nothing under Still, or for a move that is not between places', () => {
    const router = fakeRouter();
    installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/news'));
    expect(doc.child.runs).toHaveLength(0);
    doc.documentElement.setAttribute('data-jelly-motion', 'still');
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.child.runs).toHaveLength(0);
  });

  it('takes the turn from the router: snapshots first, then the commit, then the new page swings in', async () => {
    const log: string[] = [];
    const types = new Set<string>();
    vi.stubGlobal('ViewTransitionTypeSet', { prototype: { delete() {} } });
    Object.assign(doc, {
      startViewTransition: (opts: { types: string[] }) => {
        opts.types.forEach((t) => types.add(t));
        log.push(`start ${opts.types.join(' ')}`);
        return { ready: Promise.resolve(), types };
      },
      getAnimations: () => [],
    });
    const router = Object.assign(fakeRouter(), {
      // The router's own: `types` says false, so it runs the update at once (router-core startViewTransition).
      startViewTransition: (fn: () => Promise<void>) => {
        const t = orbitTransitionTypes(move('/news', '/store'));
        log.push(`router types ${String(t)}`);
        return fn();
      },
    });
    installOrbitTurn(router);
    await router.startViewTransition(async () => {
      log.push(`commit, waiting=${types.has('orbit-wait')}`);
    });
    expect(log).toEqual(['router types false', 'start orbit-next orbit-wait', 'commit, waiting=true']);
    expect(types.has('orbit-wait')).toBe(false);
    expect(types.has('orbit-next')).toBe(true);
    setOrbitTurn(null);
  });

  it('leaves the column still when the next page plays its own entrance: it goes under the dusk instead', () => {
    const router = fakeRouter();
    installOrbitDeparture(router, (to) => to.pathname === '/store');
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.child.runs).toHaveLength(0);
    router.emit('onBeforeNavigate', move('/news', '/'));
    expect(doc.child.running()).toHaveLength(1);
  });

  it('hands a page with its own entrance to the dusk from anywhere, once the turn has loaded, never under Still', () => {
    expect(orbitTransitionTypes(move('/news', '/settings'), true)).toBe(false);
    const handed = vi.fn(() => true);
    setOrbitTurn(handed);
    expect(orbitTransitionTypes(move('/settings', '/store'), true)).toBe(false);
    expect(handed).toHaveBeenLastCalledWith(['orbit-own']);
    expect(orbitTransitionTypes(move('/news', '/store'), true)).toBe(false);
    expect(handed).toHaveBeenLastCalledWith(['orbit-next', 'orbit-own']);
    handed.mockClear();
    doc.documentElement.setAttribute('data-jelly-motion', 'still');
    orbitTransitionTypes(move('/news', '/store'), true);
    expect(handed).not.toHaveBeenCalled();
    setOrbitTurn(null);
  });

  it('only fades the column in Firefox, which repaints a tall one for each frame of a transform', () => {
    vi.stubGlobal('CSS', { supports: () => true });
    const router = fakeRouter();
    installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.child.running()[0]?.to).toEqual({ opacity: 0.7 });
  });

  describe('in Firefox', () => {
    /** The column's place in the window, the snapshots' animations, and what is written on `::view-transition`. */
    function firefox() {
      vi.stubGlobal('CSS', { supports: () => true });
      vi.stubGlobal('ViewTransitionTypeSet', { prototype: { delete() {} } });
      const listeners = new Set<() => void>();
      vi.stubGlobal('window', {
        matchMedia: () => ({ matches: false }),
        addEventListener: (_: string, fn: () => void) => listeners.add(fn),
        removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
      });
      let nextFrame = () => {};
      vi.stubGlobal('requestAnimationFrame', (fn: () => void) => (nextFrame = fn));
      const resize = { fire: () => {}, watching: false };
      vi.stubGlobal(
        'ResizeObserver',
        class {
          constructor(fn: () => void) {
            resize.fire = fn;
          }
          observe() {
            resize.watching = true;
          }
          disconnect() {
            resize.watching = false;
          }
        },
      );
      const column = { left: 240, top: -900 };
      const incoming = {
        playState: 'running',
        ready: Promise.resolve(),
        effect: { pseudoElement: '::view-transition-new(orbit-page)' },
        pause: () => void (incoming.playState = 'paused'),
        play: () => void (incoming.playState = 'running'),
      };
      const placed = { frames: {} as Record<string, string>, cancelled: false };
      let finish = () => {};
      const started: string[][] = [];
      Object.assign(doc, {
        querySelector: () => ({ children: [], getBoundingClientRect: () => ({ ...column }) }),
        getAnimations: () => [incoming],
        startViewTransition: (opts: { types: string[] }) => {
          started.push(opts.types);
          return {
            ready: Promise.resolve(),
            finished: new Promise<void>((r) => (finish = r)),
            types: new Set(opts.types),
          };
        },
      });
      Object.assign(doc.documentElement, {
        animate: (frames: Record<string, string>) => {
          placed.frames = frames;
          return {
            effect: { setKeyframes: (next: Record<string, string>) => void (placed.frames = next) },
            cancel: () => void (placed.cancelled = true),
          };
        },
      });
      const router = Object.assign(fakeRouter(), {
        startViewTransition: (fn: () => Promise<void>) => {
          orbitTransitionTypes(move('/news', '/store'));
          return fn();
        },
      });
      installOrbitTurn(router);
      return {
        router,
        column,
        incoming,
        placed,
        started,
        listeners,
        resize,
        nextFrame: () => nextFrame(),
        finish: () => finish(),
      };
    }
    afterEach(() => setOrbitTurn(null));

    it('turns in the window, and holds the new page by pausing it rather than by a type', async () => {
      const f = firefox();
      await f.router.startViewTransition(async () => {
        expect(f.incoming.playState).toBe('paused');
        expect(f.placed.frames).toMatchObject({
          '--orbit-x': '240px',
          '--orbit-old-y': '-900px',
          '--orbit-new-y': '-900px',
        });
        f.column.top = 16;
      });
      expect(f.started).toEqual([['orbit-next', 'orbit-window']]);
      expect(f.incoming.playState).toBe('running');
      expect(f.placed.frames).toMatchObject({
        '--orbit-x': '240px',
        '--orbit-old-y': '-900px',
        '--orbit-new-y': '16px',
      });
    });

    it('follows a scroll while it turns, and lets go of everything when it ends', async () => {
      const f = firefox();
      await f.router.startViewTransition(async () => {});
      f.column.top = -40;
      f.listeners.forEach((fn) => fn());
      expect(f.placed.frames['--orbit-new-y']).toBe('-40px');
      expect(f.placed.frames['--orbit-old-y']).toBe('-900px');
      // A page that changes height is measured again: Gecko does that a frame later, for a box whose own size moved.
      const width = f.placed.frames['--orbit-new-w'];
      f.resize.fire();
      expect(f.placed.frames['--orbit-new-w']).toBe(width);
      f.nextFrame();
      expect(f.placed.frames['--orbit-new-w']).not.toBe(width);
      f.finish();
      await Promise.resolve();
      expect(f.listeners.size).toBe(0);
      expect(f.resize.watching).toBe(false);
      expect(f.placed.cancelled).toBe(true);
    });

    it('does not replay a new page whose transition a later navigation has taken over', async () => {
      const f = firefox();
      await f.router.startViewTransition(async () => void (f.incoming.playState = 'idle'));
      expect(f.incoming.playState).toBe('idle');
    });
  });

  it('leaves the turn to the router where a running transition cannot change its types', () => {
    const router = Object.assign(fakeRouter(), { startViewTransition: (fn: () => Promise<void>) => fn() });
    installOrbitTurn(router);
    expect(orbitTransitionTypes(move('/news', '/store'))).toEqual(['orbit-next']);
  });
});
