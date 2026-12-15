import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { orbitTransitionTypes, setOrbitTurn } from '@/lib/orbit-transition';
import { installOrbitDeparture, installOrbitTurn } from '@/lib/orbit-turn';

type Info = { fromLocation?: { pathname: string }; toLocation: { pathname: string }; pathChanged: boolean };

function fakeRouter() {
  const subs = new Map<string, ((info: Info) => void)[]>();
  return {
    subscribe(event: string, fn: (info: Info) => void) {
      subs.set(event, [...(subs.get(event) ?? []), fn]);
      return () => subs.set(event, (subs.get(event) ?? []).filter((f) => f !== fn));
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
    style: { getPropertyValue: (k: string) => inline.get(k) ?? '', setProperty: (k: string, v: string) => inline.set(k, v) },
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
    vi.stubGlobal('CSS', { supports: () => true });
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

  it('leaves the turn to the router where a running transition cannot change its types', () => {
    const router = Object.assign(fakeRouter(), { startViewTransition: (fn: () => Promise<void>) => fn() });
    installOrbitTurn(router);
    expect(orbitTransitionTypes(move('/news', '/store'))).toEqual(['orbit-next']);
  });
});
