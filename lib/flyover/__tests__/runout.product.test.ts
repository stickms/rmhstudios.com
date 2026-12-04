/**
 * The run-out (Sprint 16, 19, FR-2, FR-3): the spacer's height for the usual viewports, the easing's time constant, when
 * the spacer opens and lets go, the platform's geometry, the clamp on teardown, the hook feature 22 mounts through, and
 * the family's lifecycle against a synthetic page.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RUNOUT_TAU } from '../constants';
import { family } from '../families/runout';
import {
  createSpacer,
  DIM_Y,
  easeToward,
  fill,
  GROW_AHEAD,
  KEEP_AHEAD,
  labelWidth,
  overscrollPx,
  PAD_BOTTOM,
  PAD_DEPTH_VH,
  PAD_TOP,
  platformGeometry,
  runout,
  runoutHeight,
  runoutWanted,
  SNAP_PX,
  WING_SHARE,
  WING_TRIMS,
  trimWing,
  wingShare,
} from '../runout';
import { createWorld, type FakeElement, type World } from './fake-dom';
import { fakeContext, frame, type Made } from './marks-fake';

// ── The height ──────────────────────────────────────────────────────────────────────────────────────────────────────

describe('the spacer height, 0.7 H − min(250, 0.34 H)', () => {
  it('is 310, 340.8 and 380 px for viewports 800, 844 and 900 tall', () => {
    expect(runoutHeight(800)).toBeCloseTo(310, 6);
    expect(runoutHeight(844)).toBeCloseTo(340.8, 6);
    expect(runoutHeight(900)).toBeCloseTo(380, 6);
  });

  it('uses 0.34 H on a short window, the 250 px cap on a tall one, and nothing for no window', () => {
    expect(runoutHeight(400)).toBeCloseTo(0.7 * 400 - 0.34 * 400, 6);
    expect(runoutHeight(1200)).toBeCloseTo(840 - 250, 6);
    expect(runoutHeight(0)).toBe(0);
    expect(runoutHeight(Number.NaN)).toBe(0);
  });
});

// ── The easing ──────────────────────────────────────────────────────────────────────────────────────────────────────

describe('the ease, with a time constant of 0.8 / 6.93 s', () => {
  it('covers 1 − 1/e of the distance in one time constant', () => {
    expect(RUNOUT_TAU).toBeCloseTo(0.8 / 6.93, 10);
    expect(easeToward(0, 310, RUNOUT_TAU)).toBeCloseTo(310 * (1 - Math.exp(-1)), 6);
  });

  it('does not depend on the frame rate: two half steps are one whole step', () => {
    const whole = easeToward(0, 310, 1 / 30);
    const halves = easeToward(easeToward(0, 310, 1 / 60), 310, 1 / 60);
    expect(halves).toBeCloseTo(whole, 6);
  });

  it('never overshoots, snaps the last half pixel and stands still without time', () => {
    let h = 0;
    let steps = 0;
    while (h !== 310 && steps < 1000) {
      const next = easeToward(h, 310, 1 / 60);
      expect(next).toBeGreaterThan(h);
      expect(next).toBeLessThanOrEqual(310);
      h = next;
      steps += 1;
    }
    expect(h).toBe(310);
    // About 0.9 s at 60 Hz: five and a bit time constants to get within half a pixel of 310.
    expect(steps).toBeLessThan(70);
    expect(easeToward(100, 310, 0)).toBe(100);
    expect(easeToward(309.7, 310, 1 / 60)).toBe(310);
    expect(SNAP_PX).toBe(0.5);
    // And back down to nothing.
    let down = 310;
    for (let i = 0; i < 200 && down !== 0; i += 1) down = easeToward(down, 0, 1 / 60);
    expect(down).toBe(0);
  });
});

// ── When it opens ───────────────────────────────────────────────────────────────────────────────────────────────────

describe('when the spacer opens and lets go', () => {
  const base = { ended: true, endTop: 5000, h: 800, open: false };
  it('stays shut while the list has not ended or the end is not measured', () => {
    expect(runoutWanted({ ...base, ended: false, scrollY: 4500 })).toBe(false);
    expect(runoutWanted({ ...base, endTop: Number.NaN, scrollY: 4500 })).toBe(false);
    expect(runoutWanted({ ...base, scrollY: 4500, h: 0 })).toBe(false);
  });

  it('opens when the end is within a viewport below the window, with a margin to let go', () => {
    // The window's bottom is scrollY + H; the end is `gap` below it.
    expect(GROW_AHEAD).toBe(1);
    expect(KEEP_AHEAD).toBe(1.5);
    const at = (gap: number, open: boolean): boolean => runoutWanted({ ...base, scrollY: 5000 - 800 - gap, open });
    expect(at(800, false)).toBe(true);
    expect(at(801, false)).toBe(false);
    expect(at(1000, true)).toBe(true);
    expect(at(1200, true)).toBe(true);
    expect(at(1201, true)).toBe(false);
    // At the end, past it, anywhere in the run-out: open.
    expect(runoutWanted({ ...base, scrollY: 4200 })).toBe(true);
    expect(runoutWanted({ ...base, scrollY: 4400 })).toBe(true);
  });

  it('measures the over-scroll as the window reaches into the spacer', () => {
    expect(overscrollPx(4000, 800, 5000, 310)).toBe(0);
    expect(overscrollPx(4300, 800, 5000, 310)).toBe(100);
    expect(overscrollPx(4600, 800, 5000, 310)).toBe(310);
    expect(overscrollPx(4600, 800, Number.NaN, 310)).toBe(0);
  });
});

// ── The platform ────────────────────────────────────────────────────────────────────────────────────────────────────

describe('the platform', () => {
  it('measures the strip: a dimension line across its width, a pad, two wings that reach its edges', () => {
    const p = platformGeometry({ top: 5000, left: 320, right: 960, h: 800 });
    expect(p.rect).toEqual({ x: 320, y: 5000, w: 640, h: 310 });
    expect(p.dim).toEqual({ y: 5000 + DIM_Y, x0: 320, x1: 960 });
    // The pad is as deep as the run-out has room for (here less than half the viewport), and everything is inside it.
    expect(p.pad.y).toBe(5000 + PAD_TOP);
    expect(p.pad.h).toBe(310 - PAD_TOP - PAD_BOTTOM);
    expect(p.pad.x).toBe(320 + 640 * WING_SHARE);
    expect(p.pad.x + p.pad.w).toBeCloseTo(960 - 640 * WING_SHARE, 6);
    expect(p.pad.y + p.pad.h).toBeLessThanOrEqual(p.rect.y + p.rect.h);
    expect(p.wings[0].x).toBe(320);
    expect(p.wings[1].x + p.wings[1].w).toBeCloseTo(960, 6);
    for (const wing of p.wings) expect([wing.y, wing.h]).toEqual([p.pad.y, p.pad.h]);
  });

  it('is never deeper than half the viewport, and has no pad when there is no room', () => {
    expect(PAD_DEPTH_VH).toBe(0.5);
    const tall = platformGeometry({ top: 0, left: 0, right: 640, h: 3000 });
    expect(tall.pad.h).toBe(1500);
    const none = platformGeometry({ top: 0, left: 0, right: 640, h: 100 });
    expect(none.pad.h).toBe(0);
  });

  it("fills the label's template and leaves a variable it was not given", () => {
    expect(fill('page W = {{w}} px', { w: '640' })).toBe('page W = 640 px');
    expect(fill('page W = {{ w }} px', { w: '٦٤٠' })).toBe('page W = ٦٤٠ px');
    expect(fill('{{w}} x {{h}}', { w: '1' })).toBe('1 x {{h}}');
    expect(labelWidth('page W = 640 px')).toBeGreaterThan(100);
  });
});

// ── The spacer in a page ────────────────────────────────────────────────────────────────────────────────────────────

describe('the wings', () => {
  const wing = { x: 320, y: 2056, w: 128, h: 150 };
  it('keeps the side against the pad and brings the outer edge in', () => {
    expect(trimWing(wing, 'left', 1)).toEqual(wing);
    expect(trimWing(wing, 'left', 0.25)).toEqual({ x: 320 + 96, y: 2056, w: 32, h: 150 });
    expect(trimWing({ ...wing, x: 832 }, 'right', 0.5)).toEqual({ x: 832, y: 2056, w: 64, h: 150 });
    expect(trimWing(wing, 'right', 2).w).toBe(128);
  });
  it('takes the widest share chrome lets through, and none when even the narrowest meets it', () => {
    expect(WING_TRIMS[0]).toBe(1);
    expect(wingShare(() => false)).toBe(1);
    expect(wingShare((s) => s > 0.5)).toBe(0.5);
    expect(wingShare(() => true)).toBe(0);
  });
});

describe('the spacer', () => {
  function shell(): { world: World; tail: FakeElement; column: FakeElement } {
    const world = createWorld();
    const { tail, column } = world.shell();
    tail.removeAttribute('hidden');
    tail.rect = { x: 0, y: 2000, w: 1280, h: 0 };
    return { world, tail, column };
  }

  it('is made in the tail on first use, written in px, and removed with nothing left behind', () => {
    const { world, tail } = shell();
    const before = tail.outerHTML;
    const sp = createSpacer(world.doc as never, 'End of the list');
    expect(sp.el).toBeNull();
    sp.set(0);
    expect(tail.outerHTML).toBe(before);
    sp.set(120.456);
    expect(tail.children).toHaveLength(1);
    const el = tail.children[0] as FakeElement;
    expect(el.className).toBe('fly-runout');
    expect(el.getAttribute('aria-hidden')).toBe('true');
    expect(el.getAttribute('data-fly-name')).toBe('End of the list');
    expect(el.style.getPropertyValue('height')).toBe('120.46px');
    sp.set(200);
    expect(tail.children).toHaveLength(1);
    expect(el.style.getPropertyValue('height')).toBe('200px');
    expect(sp.remove()).toBe(true);
    expect(tail.outerHTML).toBe(before);
    expect(sp.remove()).toBe(false);
    expect(sp.height).toBe(0);
    // Setting to nothing removes it too.
    sp.set(50);
    sp.set(0);
    expect(tail.outerHTML).toBe(before);
  });

  it("reads where the page ends (the tail's top) and whether the list has ended", () => {
    const { world, column } = shell();
    const sp = createSpacer(world.doc as never, 'x');
    sp.sample(300);
    expect(sp.top).toBe(2300);
    expect(sp.ended).toBe(false);
    column.setAttribute('data-fly-end', '');
    sp.sample(300);
    expect(sp.ended).toBe(true);
  });
});

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

describe('the family on a synthetic page', () => {
  let world: World;
  let tail: FakeElement;
  let column: FakeElement;
  let made: Made;
  let ctx: ReturnType<typeof fakeContext>['ctx'];
  let scrolls: Array<{ top: number; behavior?: string }>;
  const win = (): Record<string, unknown> => world.fakeWin as unknown as Record<string, unknown>;

  beforeEach(() => {
    world = createWorld();
    ({ tail, column } = world.shell());
    tail.removeAttribute('hidden');
    tail.rect = { x: 0, y: 2000, w: 1280, h: 0 };
    column.setAttribute('data-fly-end', '');
    scrolls = [];
    win()['scrollTo'] = (o: { top: number; behavior?: string }) => {
      scrolls.push(o);
      win()['scrollY'] = o.top;
    };
    win()['matchMedia'] = () => ({ matches: true });
    world.fakeWin.scrollY = 0;
    (world.doc.documentElement as unknown as { scrollHeight: number }).scrollHeight = 2310;
    vi.stubGlobal('window', world.fakeWin);
    vi.stubGlobal('document', world.doc);
    const f = fakeContext({ labels: { 'runout-page-width': 'page W = {{w}} px', 'runout-end': 'End of the list' } });
    ctx = f.ctx;
    made = f.made;
  });
  afterEach(() => {
    family.unmount();
    vi.unstubAllGlobals();
  });

  const vp = (scrollY: number) => ({ w: 1280, h: 800, dpr: 1, scrollY, coarse: false, rtl: false, phone: false });
  /** Run frames until the spacer settles; returns how many frames asked for another. */
  function settle(scrollY: number, max = 200): number {
    let asked = 0;
    for (let i = 0; i < max; i += 1) {
      world.fakeWin.scrollY = scrollY;
      const keep = family.frame(
        frame({ vp: vp(scrollY), dt: 1 / 60, strip: { left: 320, right: 960, top: 100, bottom: 2000 } }),
      );
      if (!keep) break;
      asked += 1;
    }
    return asked;
  }
  const spacerEl = (): FakeElement | undefined => tail.children.find((c) => c.className === 'fly-runout');
  const start = (scrollY = 0): void => {
    family.mount(ctx);
    family.layout?.(frame({ vp: vp(scrollY), strip: { left: 320, right: 960, top: 100, bottom: 2000 } }));
  };

  it("shares 'glide' with active() (the glide may run: 15's smooth click-to-scroll) and to(y)", () => {
    const shared = new Map<string, unknown>();
    (ctx as unknown as { share: (k: string, v: unknown) => void }).share = (k, v) => void shared.set(k, v);
    family.mount(ctx);
    const share = shared.get('glide') as { active(): boolean; to(y: number): boolean };
    // Active flyover, fine pointer, nothing gliding yet: 15 may glide its click-to-scroll.
    expect(share.active()).toBe(true);
    expect(share.to(1200)).toBe(true);
    family.unmount();
    expect(share.active()).toBe(false);
    expect(share.to(1200)).toBe(false);
  });

  it('draws a wing as wide as it can without meeting chrome, instead of leaving both out (P-7)', () => {
    // A tall sidebar whose edge is the strip's start edge (as at 1280 px), reaching 40 px into the start wing.
    world.doc.body.append(world.el('aside', { class: 'site-sidebar' }, { x: 0, y: 0, w: 360, h: 4000 }));
    start(1300);
    settle(1300);
    const wings = made.planes.find((p) => p.svg.className.includes('fly-ro-wings'));
    expect(wings).toBeDefined();
    const polys = (wings?.svg.children ?? []).filter((c) => c.tagName.toLowerCase() === 'polygon');
    expect(polys).toHaveLength(2);
    const xs = (i: number): number[] =>
      (polys[i]?.getAttribute('points') ?? '').split(' ').map((pt) => Number(pt.split(',')[0]));
    // The start wing (128 px at full width) is cut to the widest share that clears the sidebar (0.5: 64 px)...
    const wing = 640 * WING_SHARE;
    expect(Math.min(...xs(0))).toBeCloseTo(wing - 0.5 * wing + 0.5, 6);
    // ...the end wing, clear of everything, reaches the strip's edge.
    expect(Math.max(...xs(1))).toBeCloseTo(640 - 0.5, 6);
  });

  it('keeps the document as it is until the end of an ended list comes into the window', () => {
    start(0);
    settle(0);
    expect(spacerEl()).toBeUndefined();
    expect(made.planes).toHaveLength(0);
  });

  it('eases the spacer in, draws the platform with the page width, and settles with no frame asked', () => {
    start(1300);
    const asked = settle(1300);
    expect(asked).toBeGreaterThan(5);
    const el = spacerEl();
    expect(el?.style.getPropertyValue('height')).toBe('310px');
    // The dimension line, the wings, the pad, the pad's top face, the hud and the bead.
    const classes = made.planes.map((p) => p.svg.className);
    expect(classes.some((c) => c.includes('fly-ro-dim'))).toBe(true);
    expect(classes.some((c) => c.includes('fly-ro-wings'))).toBe(true);
    expect(made.planes.some((p) => p.spec.layer === 'hud')).toBe(true);
    expect(made.planes.some((p) => p.spec.layer === 'over')).toBe(true);
    const dim = made.planes.find((p) => p.svg.className.includes('fly-ro-dim'));
    expect(dim?.svg.textContent).toBe('page W = 640 px');
    expect(dim?.rect).toMatchObject({ x: 320, w: 640 });
    // The pad stands on the sheet, inside the run-out, below the page's end.
    const pad = made.planes.find((p) => p.svg.className.includes('fly-ro-pad'));
    expect(pad?.rect.y).toBeGreaterThanOrEqual(2000);
    expect(pad ? pad.rect.y + pad.rect.h : 0).toBeLessThanOrEqual(2310);
    // Settled: one more frame asks for nothing (rest).
    expect(
      family.frame(frame({ vp: vp(1300), dt: 1 / 60, strip: { left: 320, right: 960, top: 100, bottom: 2000 } })),
    ).toBe(false);
  });

  it('writes the spacer only in the tail, and the page is as it was after teardown', () => {
    const before = tail.outerHTML;
    start(1300);
    settle(1300);
    expect(tail.children.length).toBeGreaterThan(0);
    family.unmount();
    expect(tail.outerHTML).toBe(before);
    expect(made.planes.every((p) => p.removed)).toBe(true);
  });

  it('lets go when the reader leaves, and removes the platform', () => {
    start(1300);
    settle(1300);
    expect(spacerEl()).toBeDefined();
    // The page grows (more content) and the end is far away again.
    tail.rect = { x: 0, y: 9000, w: 1280, h: 0 };
    family.layout?.(frame({ vp: vp(1300), strip: { left: 320, right: 960, top: 100, bottom: 9000 } }));
    settle(1300);
    expect(spacerEl()).toBeUndefined();
    expect(made.planes.every((p) => p.removed)).toBe(true);
  });

  it('does not open for a list that has not ended', () => {
    column.removeAttribute('data-fly-end');
    start(1300);
    settle(1300);
    expect(spacerEl()).toBeUndefined();
  });

  it('clamps the scroll to the new maximum on teardown', () => {
    start(1300);
    settle(1300);
    // The reader is deep in the run-out; the document without it is 2000 tall in a 800 window.
    (world.doc.documentElement as unknown as { scrollHeight: number }).scrollHeight = 2000;
    world.fakeWin.scrollY = 1450;
    family.unmount();
    expect(scrolls).toEqual([{ top: 1200, left: 0, behavior: 'instant' }]);
  });

  it('does not touch the scroll on teardown when it never opened, or when the reader is inside the document', () => {
    start(0);
    settle(0);
    family.unmount();
    expect(scrolls).toEqual([]);
    start(1300);
    settle(1300);
    (world.doc.documentElement as unknown as { scrollHeight: number }).scrollHeight = 2000;
    world.fakeWin.scrollY = 900;
    family.unmount();
    expect(scrolls).toEqual([]);
  });

  it("hands the pad to feature 22's hook while the platform is up and takes it back when it goes", () => {
    const mounted: string[] = [];
    const off = runout.onPad((pad) => {
      mounted.push(`up:${pad.hud.rect.w}`);
      return () => mounted.push('down');
    });
    start(1300);
    expect(runout.platformRect()).toBeNull();
    settle(1300);
    expect(mounted).toEqual(['up:' + String(640 - 2 * 640 * WING_SHARE)]);
    const rect = runout.platformRect();
    expect(rect).toMatchObject({ x: 320, w: 640 });
    tail.rect = { x: 0, y: 9000, w: 1280, h: 0 };
    family.layout?.(frame({ vp: vp(1300), strip: { left: 320, right: 960, top: 100, bottom: 9000 } }));
    settle(1300);
    expect(mounted.at(-1)).toBe('down');
    expect(runout.platformRect()).toBeNull();
    off();
    // A hook registered while the pad is up is mounted at once, and unregistering takes it down.
    // (The fake's boxes are document-relative, so the layout pass reads them with the window at the top.)
    world.fakeWin.scrollY = 0;
    tail.rect = { x: 0, y: 2000, w: 1280, h: 0 };
    family.layout?.(frame({ vp: vp(1300), strip: { left: 320, right: 960, top: 100, bottom: 2000 } }));
    settle(1300);
    const late: string[] = [];
    const offLate = runout.onPad(() => {
      late.push('up');
      return () => late.push('down');
    });
    expect(late).toEqual(['up']);
    offLate();
    expect(late).toEqual(['up', 'down']);
  });
});
