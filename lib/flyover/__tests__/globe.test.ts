/**
 * The globe in the flyover (Sprint 16, feature 09; FR-3): the engine pauses while the globe is open and resumes when it
 * closes (with the journey family mounted), the keep-out is exact (phone: box plus 24 px; desktop: the box; open: the
 * whole viewport), and the kick is raised when the camera's speed changes sharply and not otherwise.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { emitFlyover, onFlyover } from '../bridge';
import { setPageOverride } from '../eligibility';
import { startFlyover } from '../engine';
import { flatGeometry } from '../geometry';
import {
  DESKTOP_MIN_W,
  GLOBE_LANE,
  KICK_SHARE,
  box,
  globeKeepOut,
  installGlobe,
  isOpenDetail,
  kickFor,
  kickGlobe,
  type GlobeEnv,
} from '../globe';
import { createJourney } from '../families/journey';
import type { DrawingFamily, FamilyContext, FlyoverHandle } from '../types';
import { createWorld, type World } from './fake-dom';

const PHONE = { w: 390, h: 844 };
const DESKTOP = { w: 1280, h: 800 };
const DOCK = box(163, 718, 227, 782);

describe('the keep-out', () => {
  it('is the docked globe plus 24 px on a phone', () => {
    const k = globeKeepOut(DOCK, false, PHONE);
    expect(k).toMatchObject({
      left: 163 - GLOBE_LANE,
      top: 718 - GLOBE_LANE,
      right: 227 + GLOBE_LANE,
      bottom: 782 + GLOBE_LANE,
    });
    expect(k?.width).toBe(64 + 2 * GLOBE_LANE);
  });

  it("is the globe's own box on a desktop, in the sidebar's cell", () => {
    expect(PHONE.w).toBeLessThan(DESKTOP_MIN_W);
    expect(globeKeepOut(DOCK, false, DESKTOP)).toBe(DOCK);
  });

  it('is the whole viewport while the globe is open, and null when there is no globe', () => {
    expect(globeKeepOut(DOCK, true, PHONE)).toMatchObject({ left: 0, top: 0, right: 390, bottom: 844 });
    expect(globeKeepOut(null, false, PHONE)).toBeNull();
    expect(globeKeepOut(box(0, 0, 0, 0), false, PHONE)).toBeNull();
  });
});

describe('the kick', () => {
  it("is 0.25 H as the lift begins and as it arrives, and zero in between and at the set-down's start", () => {
    expect(kickFor(1, 0, 800)).toBe(KICK_SHARE * 800);
    expect(kickFor(1, 0.05, 800)).toBe(200);
    expect(kickFor(0.5, 1, 800)).toBe(200);
    expect(kickFor(1, 0.9, 800)).toBe(0);
    expect(kickFor(0.2, 0.3, 800)).toBe(0);
    expect(kickFor(1, 1, 800)).toBe(0);
    expect(kickFor(0.4, 0, 800)).toBe(0);
    expect(kickFor(Number.NaN, 0.5, 800)).toBe(0);
  });

  it('reaches the bridge as `globe-kick`, never as zero', () => {
    const seen: unknown[] = [];
    const off = onFlyover('globe-kick', (dy) => seen.push(dy));
    kickGlobe(120);
    kickGlobe(0);
    kickGlobe(Number.NaN);
    off();
    expect(seen).toEqual([120]);
  });
});

describe('isOpenDetail', () => {
  it('reads the bridge detail the shell raises (a boolean) and the object form', () => {
    expect(isOpenDetail(true)).toBe(true);
    expect(isOpenDetail({ open: true })).toBe(true);
    expect(isOpenDetail(false)).toBe(false);
    expect(isOpenDetail({ open: false })).toBe(false);
    expect(isOpenDetail(undefined)).toBe(false);
  });
});

function fakeContext() {
  const outs = new Map<string, () => DOMRect | null>();
  const ctx = {
    keepOut: {
      add: (id: string, rect: () => DOMRect | null) => {
        outs.set(id, rect);
        return () => outs.delete(id);
      },
    },
  } as unknown as FamilyContext;
  return { ctx, outs };
}

function envOf(viewport: { w: number; h: number }, dock: ReturnType<typeof box> | null = DOCK): GlobeEnv {
  return { dock: () => dock, viewport: () => viewport };
}

describe('installGlobe', () => {
  it('registers the lane, widens it to the viewport while open, and asks for a fresh picture when the state changes', () => {
    const { ctx, outs } = fakeContext();
    const invalidated = vi.fn();
    const off = onFlyover('invalidate', invalidated);
    const undo = installGlobe(ctx, envOf(PHONE));
    const lane = outs.get('globe-lane');
    expect(lane?.()).toMatchObject({ left: 139, right: 251 });
    emitFlyover('globe', true);
    expect(lane?.()).toMatchObject({ left: 0, top: 0, right: 390, bottom: 844 });
    // Opening asks for nothing (the engine is paused); closing asks for one fresh picture, however often it is said.
    expect(invalidated).not.toHaveBeenCalled();
    emitFlyover('globe', false);
    emitFlyover('globe', false);
    expect(lane?.()).toMatchObject({ left: 139 });
    expect(invalidated).toHaveBeenCalledTimes(1);
    undo();
    expect(outs.size).toBe(0);
    emitFlyover('globe', true);
    emitFlyover('globe', false);
    expect(invalidated).toHaveBeenCalledTimes(1);
    off();
  });

  it("kicks from the camera's progress: once at the lift's start, once at its end", () => {
    const { ctx } = fakeContext();
    const kicks: number[] = [];
    const off = onFlyover('globe-kick', (dy) => kicks.push(dy as number));
    const undo = installGlobe(ctx, envOf(DESKTOP));
    for (const p of [1, 0, 0.1, 0.3, 0.6, 0.9, 1, 1]) emitFlyover('transition', p);
    expect(kicks).toEqual([200, 200]);
    undo();
    emitFlyover('transition', 0.5);
    expect(kicks).toHaveLength(2);
    off();
  });
});

describe('with the engine', () => {
  let open: FlyoverHandle | null = null;
  afterEach(() => {
    open?.stop();
    open = null;
    setPageOverride(null);
  });

  function start(family: DrawingFamily): { w: World; handle: FlyoverHandle } {
    const w = createWorld();
    const { column } = w.shell();
    column.rect = { x: 260, y: 0, w: 640, h: 900 };
    const rows = Array.from({ length: 3 }, (_, i) =>
      w.el('article', { class: 'spine-item' }, { x: 260, y: i * 300, w: 640, h: 280 }, [`row ${i}`]),
    );
    column.append(w.el('div', { 'data-flyover-surface': 'feed' }, { x: 260, y: 0, w: 640, h: 900 }, rows));
    const handle = startFlyover({
      labels: {},
      deps: {
        transitions: false,
        win: w.win,
        doc: w.doc as unknown as Document,
        probe: w.probe,
        geometry: flatGeometry,
        families: { journey: () => Promise.resolve({ family }) },
        resolve: () => ({ on: true, reason: null }),
      },
    });
    if (!handle) throw new Error('no handle');
    open = handle;
    return { w, handle };
  }

  async function settle(w: World, frames = 3): Promise<void> {
    for (let i = 0; i < frames; i += 1) {
      await Promise.resolve();
      await Promise.resolve();
      w.advance(16);
      w.frame(0);
    }
  }

  it('pauses while the globe is open, requests no frame meanwhile, and resumes on close', async () => {
    const family = createJourney({ ...envOf(DESKTOP), sidebar: () => null });
    const { w, handle } = start(family);
    await settle(w);
    expect(handle.state()).toBe('active');
    emitFlyover('globe', true);
    expect(handle.state()).toBe('paused');
    expect(w.pendingFrames() + w.pendingTimers()).toBe(0);
    emitFlyover('globe', false);
    expect(handle.state()).toBe('active');
    expect(w.pendingFrames()).toBeGreaterThan(0);
  });

  it('removes everything it made when the flyover stops, and the globe event no longer reaches it', async () => {
    const family = createJourney({ ...envOf(DESKTOP), sidebar: () => null });
    const invalidated = vi.fn();
    const off = onFlyover('invalidate', invalidated);
    const { w, handle } = start(family);
    await settle(w);
    handle.stop();
    open = null;
    expect(w.doc.querySelector('[data-fly-layer]')).toBeNull();
    invalidated.mockClear();
    emitFlyover('globe', true);
    emitFlyover('globe', false);
    expect(invalidated).not.toHaveBeenCalled();
    off();
  });
});
