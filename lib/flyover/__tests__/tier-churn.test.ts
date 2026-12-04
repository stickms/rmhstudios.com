/**
 * Tier churn (25, FR-2): every registered family mounted, the live tier cycled 3 -> 0 -> 3, and what each family made is
 * gone when its tier is, and back when it returns. Node, listener and timer counts come back to what they were, so a
 * device that steps down and up through a long session does not accumulate anything.
 *
 * Every family of the registry is loaded through the engine on the synthetic DOM with its real id and `minTier`.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { REMEASURE_IDLE_MS } from '../constants';
import { FAMILIES } from '../families';
import { setPageOverride } from '../eligibility';
import { flyoverTier, setFlyoverTier, startFlyover } from '../engine';
import { flatGeometry } from '../geometry';
import type { DrawingFamily, FlyoverHandle } from '../types';
import { createWorld, type FakeElement, type World } from './fake-dom';

const LABELS: Record<string, string> = { 'engine-on': 'on', 'engine-off': 'off', 'engine-unavailable': 'unavailable' };

let open: FlyoverHandle | null = null;
afterEach(() => {
  open?.stop();
  open = null;
  setPageOverride(null);
});

function countNodes(root: FakeElement): number {
  let n = 1;
  for (const c of root.children) n += countNodes(c as FakeElement);
  return n;
}

/**
 * Frames until `done()` holds (the family modules are lazy imports, which take real time to load and longer under load),
 * then a quiet second of fake time, so a one-shot timer a late mount armed (the re-measure throttle, a live-region
 * announcement) has fired before anything is counted. Both snapshots are taken after the same wait, so they compare
 * like with like; the bound on what is counted is unchanged.
 */
async function settleUntil(w: World, done: () => boolean): Promise<void> {
  for (let i = 0; i < 2000 && !done(); i += 1) {
    await new Promise((resolve) => setTimeout(resolve, 5));
    w.advance(16);
    w.frame(0);
  }
  expect(done()).toBe(true);
  await settle(w, 4);
  w.advance(REMEASURE_IDLE_MS);
  w.frame(0);
  await settle(w, 4);
}

async function settle(w: World, frames: number): Promise<void> {
  for (let i = 0; i < frames; i += 1) {
    // The families are lazy imports: a real tick lets their modules load, then the engine mounts them.
    await new Promise((resolve) => setTimeout(resolve, i === 0 ? 400 : 5));
    w.advance(16);
    w.frame(0);
  }
}

describe('tier churn with every family mounted', () => {
  // Up to 2000 waits of 5 ms for the lazy modules under load; a quiet box needs well under a second.
  it('3 -> 0 -> 3 leaves the node and listener counts where they were', { timeout: 30_000 }, async () => {
    const w = createWorld();
    const { column } = w.shell();
    const rows = Array.from({ length: 5 }, (_, i) =>
      w.el('article', { class: 'spine-item' }, { x: 260, y: i * 300, w: 640, h: 280 }, [`row ${i}`]),
    );
    column.rect = { x: 260, y: 0, w: 640, h: 1500 };
    column.append(
      w.el('div', { 'data-flyover-surface': 'feed', class: 'spine' }, { x: 260, y: 0, w: 640, h: 1500 }, rows),
    );

    // Each registered family keeps its real id, `minTier` and `ambient` (read from its module); the footprint it leaves is
    // the generic one every family can: a plane, a hit region, a keep-out, a margin slot, an event listener and a request.
    // The real drawing needs a canvas and the DOM's text APIs (the browser case runs it); here the engine's accounting is
    // what is under test.
    const log = new Map<string, { mount: number; unmount: number; minTier: number }>();
    const loaders: Record<string, () => Promise<{ family: DrawingFamily }>> = {};
    const loaded = new Set<string>();
    for (const [id, load] of Object.entries(FAMILIES)) {
      log.set(id, { mount: 0, unmount: 0, minTier: 0 });
      loaders[id] = async () => {
        const real = (await load()).family;
        loaded.add(id);
        const rec = log.get(id) as { mount: number; unmount: number; minTier: number };
        rec.minTier = real.minTier;
        const offs: Array<() => void> = [];
        const family: DrawingFamily = {
          id,
          minTier: real.minTier,
          mount: (ctx) => {
            rec.mount += 1;
            ctx.plane({ layer: 'floor', kind: 'div', rect: { x: 0, y: 0, w: 100, h: 100 } });
            offs.push(ctx.hit.add({ id: `${id}-hit`, cursor: 'pointer', contains: () => false }));
            offs.push(ctx.keepOut.add(`${id}-k`, () => null));
            ctx.margins.reserve({ family: id, side: 'end', y: 0, h: 20, w: 100, minW: 40, priority: 50 });
            offs.push(ctx.on('theme', () => {}));
            offs.push(ctx.on('tier', () => {}));
            ctx.request('layout');
          },
          frame: () => false,
          unmount: () => {
            rec.unmount += 1;
            for (const off of offs.splice(0)) off();
          },
        };
        return { family };
      };
    }

    const handle = startFlyover({
      labels: LABELS,
      deps: {
        transitions: false,
        win: w.win,
        doc: w.doc as unknown as Document,
        probe: w.probe,
        geometry: flatGeometry,
        families: loaders,
        resolve: () => ({ on: true, reason: null }),
      },
    });
    if (!handle) throw new Error('startFlyover returned null');
    open = handle;

    // Every family module has arrived (its real minTier is known) and each one tier 3 allows is mounted.
    const allUp = (): boolean =>
      loaded.size === log.size && [...log.values()].every((r) => r.minTier > 3 || r.mount > r.unmount);
    await settleUntil(w, allUp);
    expect(flyoverTier()).toBe(3);
    const mountedAt3 = [...log.entries()].filter(([, r]) => r.mount > r.unmount).map(([id]) => id);
    expect(mountedAt3.length).toBeGreaterThan(0);
    const nodes3 = countNodes(w.doc.documentElement as unknown as FakeElement);
    const listeners3 = w.fakeWin.listenerCount();
    const docListeners3 = [...w.doc.listeners.values()].reduce((n, s) => n + s.size, 0);
    const timers3 = w.pendingTimers();

    // Down to the bent page: every family with a minTier above 0 is gone with everything it made.
    for (const tier of [2, 1, 0] as const) {
      expect(setFlyoverTier(tier)).toBe(true);
      await settle(w, 3);
    }
    expect(flyoverTier()).toBe(0);
    for (const [id, r] of log) {
      const mounted = r.mount > r.unmount;
      expect(mounted, `${id} (minTier ${r.minTier}) at tier 0`).toBe(r.minTier === 0);
    }
    const nodes0 = countNodes(w.doc.documentElement as unknown as FakeElement);
    expect(nodes0).toBeLessThan(nodes3);

    // And back up: the same families return and leave the same footprint.
    for (const tier of [1, 2, 3] as const) {
      expect(setFlyoverTier(tier)).toBe(true);
      await settle(w, 3);
    }
    await settleUntil(w, allUp);
    expect(flyoverTier()).toBe(3);
    const mountedBack = [...log.entries()].filter(([, r]) => r.mount > r.unmount).map(([id]) => id);
    expect(mountedBack.sort()).toEqual(mountedAt3.sort());
    expect(countNodes(w.doc.documentElement as unknown as FakeElement)).toBe(nodes3);
    expect(w.fakeWin.listenerCount()).toBe(listeners3);
    expect([...w.doc.listeners.values()].reduce((n, s) => n + s.size, 0)).toBe(docListeners3);
    expect(w.pendingTimers()).toBeLessThanOrEqual(timers3);

    // A second full cycle changes nothing: no accumulation.
    for (const tier of [0, 3] as const) {
      setFlyoverTier(tier);
      await settle(w, 3);
    }
    expect(countNodes(w.doc.documentElement as unknown as FakeElement)).toBe(nodes3);
    expect(w.fakeWin.listenerCount()).toBe(listeners3);

    handle.stop();
    open = null;
  });
});
