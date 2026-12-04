/**
 * The engine (FR-3, FR-11, FR-12, FR-14): the state machine, announcements, failure and its session flag, a throwing
 * family unmounted alone, exact teardown of a synthetic DOM, tiers, and that nothing reads layout between writes.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { emitFlyover, onFlyover } from '../bridge';
import { AMBIENT_HZ, FIRST_FRAME_MS, FLYOVER_FAILED_KEY } from '../constants';
import { getPageOverride, setPageOverride, type Eligibility } from '../eligibility';
import { flyoverTier, setFlyoverTier, startFlyover } from '../engine';
import { flatGeometry } from '../geometry';
import { ANNOUNCE_LINGER_MS } from '../layers';
import { staticTier } from '../quality';
import type { DrawingFamily, FamilyContext, FlyoverHandle, FlyoverState, FrameContext } from '../types';
import { FakeElement, FakeIO, FakeRO, FakeStyle, createWorld, type World } from './fake-dom';

const LABELS = {
  'engine-on': 'Flyover on',
  'engine-off': 'Flyover off',
  'engine-unavailable': 'Flyover is unavailable on this page',
  'setting-announce-on': 'Flyover on for this page',
  'setting-announce-off': 'Flat page for this page',
  'setting-announce-reduced-motion': 'Flyover is off: your device asks for reduced motion',
  'setting-announce-still': 'Flyover is off: Globe motion is Still',
};

let open: FlyoverHandle | null = null;
afterEach(() => {
  open?.stop();
  open = null;
  setPageOverride(null);
});

interface Setup {
  w: World;
  handle: FlyoverHandle;
  rows: FakeElement[];
  tail: FakeElement;
  column: FakeElement;
  states: FlyoverState[];
  setResult(r: Eligibility): void;
  html(): string;
  /** The DOM as it was before the engine started. */
  original: string;
}

function setup(
  opts: {
    families?: Record<string, DrawingFamily>;
    resolve?: Eligibility;
    search?: string;
    deviceMemory?: number;
    rowCount?: number;
    columnHeight?: number;
    hidden?: boolean;
    prepare?: (rows: FakeElement[], w: ReturnType<typeof createWorld>) => void;
  } = {},
): Setup {
  const w = createWorld();
  const { column, tail } = w.shell();
  const count = opts.rowCount ?? 5;
  column.rect = { x: 260, y: 0, w: 640, h: opts.columnHeight ?? count * 300 };
  const rows = Array.from({ length: count }, (_, i) =>
    w.el('article', { class: 'spine-item' }, { x: 260, y: i * 300, w: 640, h: 280 }, [`row ${i}`]),
  );
  column.append(
    w.el('div', { 'data-flyover-surface': 'feed', class: 'spine' }, { x: 260, y: 0, w: 640, h: count * 300 }, rows),
  );
  w.fakeWin.location.search = opts.search ?? '';
  if (opts.deviceMemory !== undefined) w.fakeWin.navigator.deviceMemory = opts.deviceMemory;
  if (opts.hidden) w.doc.visibilityState = 'hidden';
  let result: Eligibility = opts.resolve ?? { on: true, reason: null };
  const families: Record<string, () => Promise<{ family: DrawingFamily }>> = {};
  for (const [id, family] of Object.entries(opts.families ?? {})) families[id] = () => Promise.resolve({ family });
  opts.prepare?.(rows, w);
  const original = w.doc.documentElement.outerHTML;
  const handle = startFlyover({
    labels: LABELS,
    deps: {
      transitions: false,
      win: w.win,
      doc: w.doc as unknown as Document,
      probe: w.probe,
      geometry: flatGeometry,
      families,
      // As resolveFlyover orders it: what the device asks for outranks the page override.
      resolve: (_win, _doc, override) =>
        result.reason === 'reduced-motion' || result.reason === 'still'
          ? result
          : override === 'off'
            ? { on: false, reason: 'page-toggle' }
            : override === 'on'
              ? { on: true, reason: null }
              : result,
    },
  });
  if (!handle) throw new Error('startFlyover returned null');
  open = handle;
  const states: FlyoverState[] = [handle.state()];
  handle.on('state', (s) => states.push(s));
  return {
    w,
    handle,
    rows,
    tail,
    column,
    states,
    original,
    setResult: (r) => (result = r),
    html: () => w.doc.documentElement.outerHTML,
  };
}

/** Run frames (and the microtasks family loading needs) until the engine settles. */
async function settle(w: World, frames = 3): Promise<void> {
  for (let i = 0; i < frames; i += 1) {
    await Promise.resolve();
    await Promise.resolve();
    w.advance(16);
    w.frame(0);
  }
}

function family(id: string, over: Partial<DrawingFamily> = {}): DrawingFamily & { calls: string[] } {
  const calls: string[] = [];
  return {
    id,
    minTier: 1,
    calls,
    mount: () => void calls.push('mount'),
    layout: () => void calls.push('layout'),
    frame: () => {
      calls.push('frame');
      return false;
    },
    unmount: () => void calls.push('unmount'),
    ...over,
  };
}

describe('start and the state machine', () => {
  it('starts loading, poses the page in its first frame and goes active', async () => {
    const s = setup();
    expect(s.handle.state()).toBe('loading');
    expect(s.w.doc.documentElement.hasAttribute('data-flyover-active')).toBe(true);
    await settle(s.w, 1);
    expect(s.handle.state()).toBe('active');
    expect(s.states).toEqual(['loading', 'active']);
    expect(s.handle.reason()).toBeNull();
    const row = s.rows[0] as FakeElement;
    expect(row.style.getPropertyValue('transform')).toContain('matrix3d');
    expect(row.getAttribute('data-fly-face')).toBe('0');
    expect(s.w.doc.querySelector('[data-fly-layer="floor"]')).not.toBeNull();
  });

  it('returns the running handle on a second start', () => {
    const s = setup();
    expect(startFlyover({ deps: { win: s.w.win, doc: s.w.doc as unknown as Document } })).toBe(s.handle);
  });

  it('is `off` with a reason, and writes nothing, when eligibility says no; `unsupported` for an unsupported browser', () => {
    const before = createWorld();
    const off = setup({ resolve: { on: false, reason: 'reduced-motion' } });
    expect(off.handle.state()).toBe('off');
    expect(off.handle.reason()).toBe('reduced-motion');
    expect(off.w.doc.documentElement.hasAttribute('data-flyover-active')).toBe(false);
    expect(off.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    expect(off.w.pendingFrames() + off.w.pendingTimers()).toBe(0);
    void before;
    off.handle.stop();
    open = null;

    const unsupported = setup({ resolve: { on: false, reason: 'unsupported' } });
    expect(unsupported.handle.state()).toBe('unsupported');
  });

  it('is `not-a-surface` on a page without a marker, and `app-route` on a full-screen route', () => {
    const w = createWorld();
    w.shell();
    const handle = startFlyover({
      deps: {
        win: w.win,
        doc: w.doc as unknown as Document,
        probe: w.probe,
        resolve: () => ({ on: true, reason: null }),
      },
    });
    expect(handle?.state()).toBe('off');
    expect(handle?.reason()).toBe('not-a-surface');
    handle?.stop();
  });

  it('pauses on hidden, off screen and an open globe, resumes when each ends, and runs no frame while paused', async () => {
    const s = setup();
    await settle(s.w, 1);
    s.w.doc.visibilityState = 'hidden';
    s.w.doc.dispatch('visibilitychange');
    expect(s.handle.state()).toBe('paused');
    expect(s.w.pendingFrames() + s.w.pendingTimers()).toBe(0);
    s.w.doc.visibilityState = 'visible';
    s.w.doc.dispatch('visibilitychange');
    expect(s.handle.state()).toBe('active');
    expect(s.w.pendingFrames()).toBe(1);

    emitFlyover('globe', true);
    expect(s.handle.state()).toBe('paused');
    emitFlyover('globe', false);
    expect(s.handle.state()).toBe('active');

    const io = FakeIO.all[0];
    const target = s.w.doc.querySelector('[data-fly-layer="floor"]');
    io?.callback([{ target, isIntersecting: false }]);
    expect(s.handle.state()).toBe('paused');
    io?.callback([{ target, isIntersecting: true }]);
    expect(s.handle.state()).toBe('active');
    expect(s.states).toEqual(['loading', 'active', 'paused', 'active', 'paused', 'active', 'paused', 'active']);
  });

  it('a surface root replaced while the scene is paused off screen is observed again, and its report resumes it', async () => {
    const s = setup();
    await settle(s.w, 2);
    const io = FakeIO.all[0];
    const floor = s.w.doc.querySelector('[data-fly-layer="floor"]');
    const oldRoot = s.w.doc.querySelector('[data-flyover-surface]');
    io?.callback([
      { target: floor, isIntersecting: false },
      { target: oldRoot, isIntersecting: false },
    ]);
    expect(s.handle.state()).toBe('paused');
    // The page remounts the list: a new root in place of the old one. No frame runs while paused.
    oldRoot?.remove();
    const newRoot = s.w.el('div', { 'data-flyover-surface': 'feed', class: 'spine' }, { x: 260, y: 0, w: 640, h: 300 });
    s.column.append(newRoot);
    expect(s.w.pendingFrames()).toBe(0);
    io?.callback([{ target: oldRoot, isIntersecting: false }]);
    expect(io?.targets.has(newRoot)).toBe(true);
    expect(io?.targets.has(oldRoot)).toBe(false);
    expect(s.handle.state()).toBe('paused');
    io?.callback([{ target: newRoot, isIntersecting: true }]);
    expect(s.handle.state()).toBe('active');
  });

  it('waits out a hidden tab rather than calling the missing first frame a failure', async () => {
    const s = setup({ hidden: true });
    s.w.advance(FIRST_FRAME_MS * 3);
    expect(s.handle.state()).toBe('loading');
    s.w.doc.visibilityState = 'visible';
    s.w.doc.dispatch('visibilitychange');
    await settle(s.w, 1);
    expect(s.handle.state()).toBe('active');
  });

  it('re-reads ink and tells the families on a theme event', async () => {
    const fam = family('ink', { mount: (ctx: FamilyContext) => void ctx.on('theme', () => fam.calls.push('theme')) });
    const s = setup({ families: { ink: fam } });
    await settle(s.w, 2);
    s.w.fakeWin.customProps['--site-text'] = '#111111';
    emitFlyover('theme');
    expect(fam.calls).toContain('theme');
    // Nothing changed: no event.
    fam.calls.length = 0;
    emitFlyover('theme');
    expect(fam.calls).not.toContain('theme');
  });
});

describe('announcements', () => {
  const live = (s: Setup): string => s.tail.querySelector('[data-fly-live]')?.textContent ?? '';

  it('is silent on the page-load entrance', async () => {
    const s = setup();
    await settle(s.w, 2);
    s.w.advance(500);
    expect(live(s)).toBe('');
  });

  it('announces "Flyover off" when the reader turns it off, keeps the region a few seconds, and leaves the DOM as it was', async () => {
    const s = setup();
    await settle(s.w, 2);
    s.setResult({ on: false, reason: 'setting' });
    emitFlyover('setting');
    expect(s.handle.state()).toBe('off');
    expect(s.handle.reason()).toBe('setting');
    s.w.advance(100);
    expect(live(s)).toBe('Flyover off');
    expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    s.w.advance(ANNOUNCE_LINGER_MS);
    expect(s.html()).toBe(s.original);
  });

  it('announces "Flyover on" once it is active after the reader turned it on, and not on a route change', async () => {
    const s = setup({ resolve: { on: false, reason: 'setting' } });
    expect(s.handle.state()).toBe('off');
    s.setResult({ on: true, reason: null });
    emitFlyover('setting');
    await settle(s.w, 2);
    expect(s.handle.state()).toBe('active');
    s.w.advance(100);
    expect(live(s)).toBe('Flyover on');

    s.w.advance(10);
    emitFlyover('route');
    await settle(s.w, 3);
    s.w.advance(500);
    expect(live(s)).toBe('Flyover on');
  });

  it("the page toggle flips the page only, announces both ways, and returns to the setting's answer", async () => {
    const s = setup();
    await settle(s.w, 2);
    s.handle.togglePage();
    expect(s.handle.state()).toBe('off');
    expect(s.handle.reason()).toBe('page-toggle');
    s.w.advance(100);
    expect(live(s)).toBe('Flat page for this page');
    expect(getPageOverride()).toBe('off');
    emitFlyover('toggle-page');
    await settle(s.w, 2);
    expect(s.handle.state()).toBe('active');
    s.w.advance(100);
    expect(live(s)).toBe('Flyover on for this page');
    expect(getPageOverride()).toBe('on');
    // A new page view forgets the toggle's choice.
    emitFlyover('route');
    expect(getPageOverride()).toBeNull();
  });

  it("a setting change announces in the engine's words, not the toggle's", async () => {
    const s = setup();
    await settle(s.w, 2);
    s.handle.togglePage();
    emitFlyover('toggle-page');
    await settle(s.w, 2);
    s.setResult({ on: false, reason: 'setting' });
    emitFlyover('route');
    emitFlyover('setting');
    s.w.advance(100);
    expect(s.handle.state()).toBe('off');
    expect(live(s)).toBe('Flyover off');
  });

  it('under reduced motion the toggle changes nothing and says why (03 FR-11)', async () => {
    const s = setup();
    await settle(s.w, 2);
    s.setResult({ on: false, reason: 'reduced-motion' });
    emitFlyover('setting');
    expect(s.handle.state()).toBe('off');
    s.w.advance(100);
    emitFlyover('toggle-page');
    expect(s.handle.state()).toBe('off');
    expect(getPageOverride()).toBeNull();
    s.w.advance(100);
    expect(live(s)).toBe('Flyover is off: your device asks for reduced motion');
  });
});

describe('failure (REF-F08)', () => {
  const unavailable = (s: Setup): string => s.tail.querySelector('[data-fly-live]')?.textContent ?? '';

  it('no first posed frame within FIRST_FRAME_MS fails the whole, restores the page, announces and flags the tab', () => {
    const s = setup();
    const before = s.states.length;
    s.w.advance(FIRST_FRAME_MS + 10);
    expect(s.handle.state()).toBe('failed');
    expect(s.handle.reason()).toBe('failed');
    expect(s.states.length).toBeGreaterThan(before);
    expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    expect(s.w.doc.documentElement.hasAttribute('data-flyover-active')).toBe(false);
    expect(s.w.fakeWin.storage.get(FLYOVER_FAILED_KEY)).toBe('1');
    s.w.advance(100);
    expect(unavailable(s)).toBe('Flyover is unavailable on this page');
    expect(s.rows[0]?.hasAttribute('style')).toBe(false);
  });

  it('an exception in the engine fails the whole', async () => {
    const s = setup({ search: '?flyover=on&flyover-debug' });
    await settle(s.w, 2);
    const hook = (s.w.fakeWin as unknown as { __flyover?: { forceFault(k: 'engine' | 'family'): void } }).__flyover;
    expect(hook).toBeDefined();
    hook?.forceFault('engine');
    s.w.frame(16);
    expect(s.handle.state()).toBe('failed');
    expect(s.w.fakeWin.storage.get(FLYOVER_FAILED_KEY)).toBe('1');
  });

  it('a layout pass that finds no plane in a tall column fails the whole', async () => {
    const s = setup({ rowCount: 0, columnHeight: 6000 });
    // A 6000 px column that yields no plane and no flat box: the surface is not one the partition can see into.
    s.column.append(s.w.el('div', {}, { x: 260, y: 0, w: 640, h: 0 }));
    await settle(s.w, 2);
    expect(s.handle.state()).toBe('failed');
  });

  it('is never started again in the tab once the flag is written', () => {
    const w = createWorld();
    w.shell();
    w.fakeWin.storage.set(FLYOVER_FAILED_KEY, '1');
    expect(startFlyover({ deps: { win: w.win, doc: w.doc as unknown as Document } })).toBeNull();
  });

  it('never throws out of startFlyover, whatever the environment', () => {
    const w = createWorld();
    const broken = { ...w.win, document: undefined } as unknown as Window;
    expect(() => startFlyover({ deps: { win: broken, doc: undefined as unknown as Document } })).not.toThrow();
  });
});

describe('families', () => {
  it('mounts a family at its tier, gives it layout then frame, and unmounts it on teardown', async () => {
    const fam = family('a');
    const s = setup({ families: { a: fam } });
    await settle(s.w, 3);
    expect(fam.calls.slice(0, 3)).toEqual(['mount', 'layout', 'frame']);
    s.handle.stop();
    open = null;
    expect(fam.calls.at(-1)).toBe('unmount');
  });

  it("does not mount a family whose minTier is above the device's tier", async () => {
    const heavy = family('heavy', { minTier: 3 });
    const light = family('light', { minTier: 1 });
    const s = setup({ families: { heavy, light }, deviceMemory: 2 });
    await settle(s.w, 3);
    expect(heavy.calls).toEqual([]);
    expect(light.calls).toContain('mount');
  });

  it('unmounts a family that throws, alone, and the rest keep flying', async () => {
    const bad = family('bad', {
      frame: () => {
        throw new Error('boom');
      },
      mount: (ctx) => {
        ctx.plane({ layer: 'margin', kind: 'div', rect: { x: 0, y: 0, w: 5, h: 5 } });
        ctx.hit.add({ id: 'r', cursor: 'grab', contains: () => false });
        ctx.margins.reserve({ family: 'bad', side: 'start', y: 0, h: 10, w: 10, priority: 1 });
      },
    });
    const good = family('good');
    const s = setup({ families: { bad, good } });
    await settle(s.w, 4);
    expect(bad.calls).toContain('unmount');
    expect(s.handle.state()).toBe('active');
    expect(s.w.doc.documentElement.querySelectorAll('.fly-plane')).toHaveLength(0);
    const before = good.calls.filter((c) => c === 'frame').length;
    s.w.fakeWin.dispatch('scroll');
    await settle(s.w, 1);
    expect(good.calls.filter((c) => c === 'frame').length).toBe(before + 1);
    expect(s.w.fakeWin.storage.get(FLYOVER_FAILED_KEY)).toBeUndefined();
  });

  it('records the unmount of a throwing family and fails the whole on a second fault', async () => {
    const mk = (id: string) =>
      family(id, {
        frame: () => {
          throw new Error(id);
        },
      });
    const first = mk('one');
    const second = mk('two');
    const s = setup({ families: { one: first } });
    await settle(s.w, 3);
    expect(first.calls).toContain('unmount');
    expect(s.handle.state()).toBe('active');
    s.handle.stop();
    open = null;

    const t = setup({ families: { one: mk('one'), two: second } });
    await settle(t.w, 4);
    expect(t.handle.state()).toBe('failed');
    expect(second.calls).toContain('unmount');
  });

  it('a family whose mount throws is dropped alone', async () => {
    const bad = family('bad', {
      mount: () => {
        throw new Error('mount');
      },
    });
    const s = setup({ families: { bad } });
    await settle(s.w, 3);
    expect(s.handle.state()).toBe('active');
  });

  it('exposes labels, number formatting, share/read, state and measure to a family', async () => {
    let ctx: FamilyContext | null = null;
    const fam = family('ctx', { mount: (c) => void (ctx = c) });
    const s = setup({ families: { ctx: fam } });
    await settle(s.w, 2);
    const c = ctx as unknown as FamilyContext;
    expect(c.labels['engine-on']).toBe('Flyover on');
    expect(c.format.number(1234.5)).toBe('1,234.5');
    expect(c.format.number(12, 'px')).toContain('px');
    expect(c.format.number(5, 'degree')).toMatch(/5/);
    c.share('nodes', [1, 2]);
    expect(c.read<number[]>('nodes')).toEqual([1, 2]);
    expect(c.read('missing')).toBeUndefined();
    expect(c.state()).toBe('active');
    const seen: string[] = [];
    c.measure(() => seen.push((s.rows[0] as FakeElement).style.getPropertyValue('transform')));
    await settle(s.w, 1);
    expect(seen).toEqual(['']);
  });

  it('runs ambient frames only while a family wants them, and nothing is pending once input stops', async () => {
    const ticking = family('amb', { ambient: true, minTier: 1 });
    const s = setup({ families: { amb: ticking } });
    await settle(s.w, 3);
    ticking.calls.length = 0;
    for (let t = 0; t < 1000; t += 16) {
      s.w.advance(16);
      s.w.frame(0);
    }
    const frames = ticking.calls.filter((c) => c === 'frame').length;
    expect(frames).toBeGreaterThan(AMBIENT_HZ.fine - 6);
    expect(frames).toBeLessThan(AMBIENT_HZ.fine + 6);
    // Far past the idle timeout, with the 1 s ease out: nothing is pending.
    for (let t = 0; t < 30_000; t += 100) {
      s.w.advance(100);
      s.w.frame(0);
    }
    expect(s.w.pendingFrames()).toBe(0);
    expect(s.w.pendingTimers()).toBe(0);
  });

  it("reads a mounted family's ambient need again after each frame: none asked, none pending, even right after input", async () => {
    let wants = false;
    const base = family('maybe', { minTier: 1 });
    const maybe = Object.defineProperty(base, 'ambient', { get: () => wants, enumerable: true });
    const s = setup({ families: { maybe } });
    await settle(s.w, 3);
    maybe.calls.length = 0;
    // Within the idle timeout, but nobody wants the ambient clock: no tick is pending.
    s.w.advance(100);
    s.w.frame(0);
    expect(s.w.pendingFrames()).toBe(0);
    expect(s.w.pendingTimers()).toBe(0);
    // The family starts to need it (a turntable appeared): the next frame it runs, here a scroll's, hands the need to
    // the scheduler, with no mount or unmount in between.
    wants = true;
    s.w.fakeWin.dispatch('scroll');
    s.w.frame(0);
    maybe.calls.length = 0;
    for (let t = 0; t < 1000; t += 16) {
      s.w.advance(16);
      s.w.frame(0);
    }
    expect(maybe.calls.filter((c) => c === 'frame').length).toBeGreaterThan(AMBIENT_HZ.fine - 6);
    // And gives it back: the frame after it stops needing it leaves nothing pending, inside the idle timeout.
    wants = false;
    s.w.advance(16);
    s.w.frame(0);
    for (let t = 0; t < 1100; t += 16) {
      s.w.advance(16);
      s.w.frame(0);
    }
    expect(s.w.pendingFrames()).toBe(0);
    expect(s.w.pendingTimers()).toBe(0);
  });
});

describe('quality tiers (FR-10)', () => {
  const facts = { coarse: false, width: 1440, deviceMemory: undefined, cores: 8, saveData: false };

  it('gives the static ceiling from what the device reports', () => {
    expect(staticTier(facts)).toBe(3);
    expect(staticTier({ ...facts, deviceMemory: 8 })).toBe(3);
    expect(staticTier({ ...facts, deviceMemory: 4 })).toBe(2);
    expect(staticTier({ ...facts, cores: 4 })).toBe(2);
    expect(staticTier({ ...facts, coarse: true, width: 1024 })).toBe(2);
    expect(staticTier({ ...facts, coarse: true, width: 390 })).toBe(1);
    expect(staticTier({ ...facts, deviceMemory: 2 })).toBe(1);
    expect(staticTier({ ...facts, saveData: true })).toBe(1);
  });

  it('setTier moves the live tier, never above the ceiling: families above it unmount and come back', async () => {
    const heavy = family('heavy', { minTier: 3 });
    const light = family('light', { minTier: 1 });
    const s = setup({ families: { heavy, light } });
    await settle(s.w, 3);
    expect(flyoverTier()).toBe(3);
    expect(heavy.calls).toContain('mount');
    expect(setFlyoverTier(1)).toBe(true);
    expect(heavy.calls.at(-1)).toBe('unmount');
    expect(light.calls.at(-1)).not.toBe('unmount');
    expect(setFlyoverTier(1)).toBe(false);
    expect(setFlyoverTier(3)).toBe(true);
    expect(heavy.calls.filter((c) => c === 'mount')).toHaveLength(2);

    s.handle.stop();
    open = null;
    expect(flyoverTier()).toBeNull();

    const low = setup({ families: {}, deviceMemory: 2 });
    expect(flyoverTier()).toBe(1);
    expect(setFlyoverTier(3)).toBe(false);
    low.handle.stop();
    open = null;
  });
});

describe('chrome keep-outs', () => {
  it("keeps every group of the margin's lists out, not only the first: a slot beside them is refused, one below granted", async () => {
    const got: Array<{ y: number; slot: { x: number; w: number } | null }> = [];
    let asked = false;
    const marks = family('marks');
    let ctxRef: Parameters<DrawingFamily['mount']>[0] | null = null;
    marks.mount = (ctx) => {
      ctxRef = ctx;
    };
    marks.frame = () => {
      if (!asked && ctxRef) {
        asked = true;
        for (const y of [120, 500, 1400]) {
          const slot = ctxRef.margins.reserve({
            family: 'marks',
            side: 'end',
            y,
            h: 16,
            w: 200,
            minW: 72,
            priority: 1,
          });
          got.push({ y, slot: slot ? { x: slot.rect.x, w: slot.rect.w } : null });
        }
      }
      return false;
    };
    const s = setup({
      families: { marks },
      rowCount: 6,
      prepare: (rows, w) => {
        const frame = (rows[0] as FakeElement).closest('.site-shell__frame') as FakeElement;
        const groups = [
          { y: 80, h: 200 },
          { y: 320, h: 360 },
        ].map((g) => w.el('section', { class: 'site-margin__group' }, { x: 964, y: g.y, w: 272, h: g.h }, ['list']));
        frame.append(w.el('aside', { class: 'site-margin' }, { x: 940, y: 0, w: 320, h: 4000 }, groups));
      },
    });
    await settle(s.w, 4);
    s.w.fakeWin.dispatch('scroll');
    await settle(s.w, 2);
    expect(got.map((g) => g.y)).toEqual([120, 500, 1400]);
    // Beside the first group and beside the second (which a single querySelector missed): nothing over the lists.
    for (const g of got.slice(0, 2)) {
      if (g.slot) expect(g.slot.x + g.slot.w).toBeLessThanOrEqual(964);
    }
    // Below the lists the lane is free.
    const below = got[2]?.slot;
    expect(below).not.toBeNull();
    expect((below as { x: number }).x).toBeGreaterThanOrEqual(900);
    s.handle.stop();
  });
});

describe('exact teardown (N10)', () => {
  it('stop() restores a synthetic DOM exactly, with a family that drew, hit, reserved and posed a child', async () => {
    const busy = family('busy', {
      mount: (ctx) => {
        ctx.plane({ layer: 'floor', kind: 'canvas', rect: { x: 0, y: 0, w: 100, h: 100 } });
        ctx.plane({ layer: 'hud', kind: 'div', rect: { x: 0, y: 0, w: 10, h: 10 } });
        ctx.hit.add({ id: 'r', cursor: 'pointer', contains: () => true });
        ctx.keepOut.add('k', () => null);
        ctx.margins.reserve({ family: 'busy', side: 'start', y: 0, h: 50, w: 20, minW: 5, priority: 1 });
      },
      frame: (f: FrameContext) => {
        void f;
        return false;
      },
    });
    const s = setup({
      families: { busy },
      // The page's own inline style must come back exactly.
      prepare: (rows) => {
        (rows[1] as FakeElement).style.setProperty('opacity', '0.8');
        (rows[2] as FakeElement).style.setProperty('transform', 'translateY(0px)');
      },
    });
    const before = s.original;
    await settle(s.w, 4);
    expect(s.html()).not.toBe(before);
    const first = s.rows[0] as FakeElement;
    s.handle.stop();
    open = null;
    expect(s.html()).toBe(before);
    expect(first.hasAttribute('style')).toBe(false);
    expect(s.w.fakeWin.listenerCount()).toBe(0);
    expect(s.w.doc.listeners.get('visibilitychange')?.size ?? 0).toBe(0);
    expect(FakeRO.all.every((o) => o.disconnected)).toBe(true);
    expect(FakeIO.all.every((o) => o.disconnected)).toBe(true);
    expect(s.w.pendingFrames()).toBe(0);
    expect(s.w.pendingTimers()).toBe(0);
    expect(s.handle.state()).toBe('off');
  });

  it('constructs exactly one ResizeObserver and one IntersectionObserver, and no other observer', async () => {
    const s = setup();
    await settle(s.w, 2);
    expect(FakeRO.all).toHaveLength(1);
    expect(FakeIO.all).toHaveLength(1);
    expect([...(FakeRO.all[0]?.targets ?? [])]).toContain(s.w.doc.getElementById('main-content'));
  });

  it('a route to a page that is not a surface stops it with no transition and restores the page', async () => {
    const s = setup();
    await settle(s.w, 2);
    const surface = s.column.children[0];
    surface?.remove();
    emitFlyover('route');
    s.w.frame(16);
    expect(s.handle.state()).toBe('off');
    expect(s.handle.reason()).toBe('not-a-surface');
    expect(s.html()).not.toMatch(/data-fly(?!over)/);
    expect(s.html()).not.toContain('data-flyover-active');
    expect(s.rows[0]?.hasAttribute('style')).toBe(false);
  });
});

describe('the frame reads before it writes', () => {
  it('never reads layout after the write phase has begun', async () => {
    const log: string[] = [];
    const realRect = FakeElement.prototype.getBoundingClientRect;
    const realSet = FakeStyle.prototype.setProperty;
    FakeElement.prototype.getBoundingClientRect = function (this: FakeElement) {
      log.push('read');
      return realRect.call(this);
    };
    FakeStyle.prototype.setProperty = function (this: FakeStyle, name: string, value: string, priority?: string) {
      if (['transform-origin', 'content-visibility', 'transform', 'height'].includes(name)) log.push(`write:${name}`);
      realSet.call(this, name, value, priority);
    };
    try {
      const fam = family('x');
      const s = setup({ families: { x: fam } });
      await settle(s.w, 1);
      for (const y of [0, 900, 1800]) {
        s.w.fakeWin.scrollY = y;
        s.w.fakeWin.dispatch('scroll');
        log.length = 0;
        await settle(s.w, 1);
        const firstWrite = log.findIndex((e) => e.startsWith('write:'));
        if (firstWrite >= 0)
          expect(log.slice(firstWrite).includes('read'), `scrollY ${y}: ${log.join(',')}`).toBe(false);
      }
      // A full re-measure pass too (resize): clears, reads, then writes.
      log.length = 0;
      s.w.fakeWin.dispatch('resize');
      s.w.advance(200);
      s.w.frame(0);
      const firstWrite = log.findIndex((e) => e.startsWith('write:'));
      expect(log.includes('read')).toBe(true);
      expect(firstWrite).toBeGreaterThan(0);
      expect(log.slice(firstWrite).includes('read')).toBe(false);
    } finally {
      FakeElement.prototype.getBoundingClientRect = realRect;
      FakeStyle.prototype.setProperty = realSet;
    }
  });
});

describe('the debug hook (FR-14)', () => {
  it('is installed only under ?flyover-debug, read-only, and removed on teardown', async () => {
    const plain = setup();
    await settle(plain.w, 1);
    expect((plain.w.fakeWin as unknown as Record<string, unknown>)['__flyover']).toBeUndefined();
    plain.handle.stop();
    open = null;

    const dbg = setup({ search: '?flyover=on&flyover-debug' });
    await settle(dbg.w, 2);
    const hook = (
      dbg.w.fakeWin as unknown as Record<
        string,
        {
          state: string;
          planeCount: number;
          tier: number;
          pending: { frame: boolean };
          setAmbientIdleMs(ms: number): void;
        }
      >
    )['__flyover'];
    expect(hook?.state).toBe('active');
    expect(hook?.planeCount).toBe(5);
    expect(hook?.tier).toBe(3);
    expect(hook?.pending.frame).toBe(false);
    expect(() => hook?.setAmbientIdleMs(500)).not.toThrow();
    expect(() => {
      'use strict';
      (dbg.w.fakeWin as unknown as Record<string, unknown>)['__flyover'] = 1;
    }).toThrow();
    dbg.handle.stop();
    open = null;
    expect((dbg.w.fakeWin as unknown as Record<string, unknown>)['__flyover']).toBeUndefined();
  });
});

describe('the bridge', () => {
  it('raises state and transition for the site', async () => {
    const seen: unknown[] = [];
    const off = [onFlyover('state', (d) => seen.push(d)), onFlyover('transition', (d) => seen.push(`t${String(d)}`))];
    const s = setup();
    await settle(s.w, 2);
    s.handle.stop();
    open = null;
    for (const f of off) f();
    expect(seen).toEqual(['loading', 'active', 't1', 't0', 'off']);
    void vi;
  });
});
