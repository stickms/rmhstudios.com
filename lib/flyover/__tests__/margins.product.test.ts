/**
 * Margin lanes (FR-7; plan §Margins, V-17): reservations never overlap, priority wins, keep-outs are respected, RTL
 * mirrors, the phone has its edge band, and a lane reaches past the document's width where the sheet does.
 */
import { describe, expect, it } from 'vitest';
import { flatGeometry } from '../geometry';
import { EDGE_BAND, createMargins } from '../margins';
import type { Camera, Geometry, MarginRequest, Projection, Strip, Viewport } from '../types';

const desktop: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };
const phone: Viewport = { w: 390, h: 844, dpr: 2, scrollY: 0, coarse: true, rtl: false, phone: true };
const strip: Strip = { left: 260, right: 900, top: 0, bottom: 6000 };
const phoneStrip: Strip = { left: 18, right: 372, top: 0, bottom: 6000 };
const cam = (vp: Viewport): Camera => flatGeometry.camera(vp, 1);

const req = (over: Partial<MarginRequest> = {}): MarginRequest => ({
  family: 'test',
  side: 'start',
  y: 100,
  h: 100,
  w: 120,
  priority: 1,
  ...over,
});

const rect = (l: number, t: number, w: number, h: number) =>
  ({ left: l, top: t, right: l + w, bottom: t + h, width: w, height: h }) as DOMRect;

function make(vp: Viewport = desktop, st: Strip = strip, geometry: Geometry = flatGeometry) {
  const m = createMargins({ geometry: () => geometry });
  m.refresh(vp, st, cam(vp));
  return m;
}

/** A synthetic perspective: away from the reading row the sheet is seen foreshortened, so the viewport spans more of it. */
const receding: Geometry = {
  ...flatGeometry,
  project(x: number, y: number, _lift: number, _cam: Camera, vp: Viewport): Projection {
    const focus = vp.scrollY + vp.h * 0.45;
    const d = Math.abs(y - focus) / vp.h;
    const s = 1 / (1 + 0.6 * d);
    const cx = vp.w / 2;
    return { x: cx + (x - cx) * s, y: y - vp.scrollY, depth: d, scale: s, visible: true };
  },
};

describe('lanes', () => {
  it('on desktop a start lane runs from the viewport edge to the strip, hugging the strip', () => {
    const m = make();
    const slot = m.reserve('a', req({ w: 100 }));
    expect(slot?.rect).toEqual({ x: 160, y: 100, w: 100, h: 100 });
    expect(slot?.side).toBe('start');
    const end = m.reserve('a', req({ side: 'end', y: 500, w: 100 }));
    expect(end?.rect.x).toBe(900);
    expect((end?.rect.x ?? 0) + (end?.rect.w ?? 0)).toBe(1000);
  });

  it('grants the room that is there (down to minW) and null when there is none', () => {
    const m = make();
    expect(m.reserve('a', req({ w: 600, minW: 100 }))?.rect.w).toBe(260);
    expect(m.reserve('a', req({ w: 600, y: 300 }))).toBeNull();
    expect(m.reserve('a', req({ w: 100, minW: 300, y: 500 }))).toBeNull();
  });

  it('mirrors start and end in right-to-left', () => {
    const m = make({ ...desktop, rtl: true });
    const start = m.reserve('a', req({ side: 'start', w: 100 }));
    expect(start?.rect.x).toBe(900);
    const end = m.reserve('a', req({ side: 'end', w: 100, y: 500 }));
    expect(end?.rect.x).toBe(160);
  });

  it('either picks the side with more room', () => {
    const m = make(desktop, { ...strip, left: 100, right: 700 });
    const slot = m.reserve('a', req({ side: 'either', w: 150 }));
    expect(slot?.side).toBe('end');
  });
});

describe('phone', () => {
  it("has an 18 px gutter plus an edge band that overlaps the strip's outer 24 px", () => {
    const m = make(phone, phoneStrip);
    const slot = m.reserve('a', req({ w: 100, minW: 30 }));
    expect(EDGE_BAND).toBe(24);
    // Flat: the lane is [0, 18 + 24]; the slot fills it and reaches 24 px over the strip's edge.
    expect(slot?.rect).toEqual({ x: 0, y: 100, w: 42, h: 100 });
    const right = m.reserve('a', req({ side: 'end', w: 100, minW: 30, y: 400 }));
    expect(right?.rect.x).toBe(372 - 24);
    expect(right?.rect.w).toBe(42);
    expect(m.reserve('a', req({ w: 100, y: 700 }))).toBeNull();
  });

  it('is wider than 150 px three viewport heights above the reading row, where the sheet runs on past the document (V-17)', () => {
    const focus = 0.45 * phone.h;
    const m = make({ ...phone, scrollY: 3000 }, phoneStrip, receding);
    const y = 3000 + focus - 3 * phone.h;
    const slot = m.reserve('solids', { family: 'solids', side: 'start', y, h: 120, w: 500, minW: 150, priority: 1 });
    expect(slot).not.toBeNull();
    expect(slot?.rect.w).toBeGreaterThan(150);
    // Its rect lies outside the document's width: only the posed result is painted.
    expect(slot?.rect.x).toBeLessThan(0);
    // The edges themselves: far field wide, the reading row near the viewport edge.
    const far = m.laneEdges(y);
    const near = m.laneEdges(3000 + focus);
    expect(far.left).toBeLessThan(near.left - 100);
    expect(far.right).toBeGreaterThan(phone.w + 100);
    expect(near.left).toBeLessThanOrEqual(0);
  });
});

describe('reservations', () => {
  it('never overlap on the same side and rows', () => {
    const m = make();
    const a = m.reserve('a', req({ w: 100 }));
    const b = m.reserve('b', req({ w: 100, y: 150 }));
    expect(a && b).toBeTruthy();
    if (!a || !b) return;
    const overlap =
      a.rect.x < b.rect.x + b.rect.w &&
      b.rect.x < a.rect.x + a.rect.w &&
      a.rect.y < b.rect.y + b.rect.h &&
      b.rect.y < a.rect.y + a.rect.h;
    expect(overlap).toBe(false);
    // What is left of the lane goes to the next request; nothing overlaps.
    const c = m.reserve('c', req({ w: 100, minW: 40, y: 120 }));
    expect(c?.rect).toEqual({ x: 0, y: 120, w: 60, h: 100 });
    expect(m.reserve('d', req({ w: 100, minW: 40, y: 120 }))).toBeNull();
  });

  it('lets higher priority win: the lower reservation loses its place when they compete for the room', () => {
    const m = make(desktop, { ...strip, left: 200 });
    const low = m.reserve('low', req({ w: 150, priority: 1 }));
    expect(low?.rect.w).toBe(150);
    const high = m.reserve('high', req({ w: 150, priority: 9, y: 120 }));
    expect(high?.rect.w).toBe(150);
    // 200 px of lane: only one 150 px slot fits. The high one has it.
    expect(low?.granted).toBe(false);
    expect(low?.rect.w).toBe(0);
    expect(m.count()).toBe(1);
  });

  it('releases a slot so the room is free again, and by owner', () => {
    const m = make();
    const a = m.reserve('a', req({ w: 250 }));
    expect(m.reserve('b', req({ w: 250, y: 120 }))).toBeNull();
    a?.release();
    expect(m.reserve('b', req({ w: 250, y: 120 }))).not.toBeNull();
    m.releaseOwner('b');
    expect(m.count()).toBe(0);
  });
});

describe('floating marks', () => {
  /** A mark standing `z` above the sheet lands further from the centre of the screen: x is magnified by 1 + z / 400. */
  const floating: Geometry = {
    ...flatGeometry,
    project(x: number, y: number, z: number, _cam: Camera, vp: Viewport): Projection {
      const cx = vp.w / 2;
      return { x: cx + (x - cx) * (1 + z / 400), y: y - vp.scrollY, depth: 0, scale: 1, visible: true };
    },
  };

  it('a lane at the height a mark floats at ends where that mark leaves the screen, not where the sheet does', () => {
    const m = createMargins({ geometry: () => floating });
    m.refresh(desktop, strip, cam(desktop));
    // On the sheet the right lane runs to the viewport's edge (1280).
    expect((m.reserve('a', req({ side: 'end', w: 900, minW: 50, y: 100 }))?.rect.w ?? 0) + 900).toBe(1280);
    // 100 px up, x = 1280 is seen at 640 + 640 * 1.25 = 1440: the screen's edge is the sheet's 640 + 640 / 1.25 = 1152.
    const high = m.reserve('b', req({ side: 'end', w: 900, minW: 50, y: 1000, z: 100 }));
    expect((high?.rect.x ?? 0) + (high?.rect.w ?? 0)).toBe(1152);
  });
});

describe('keep-outs', () => {
  it('a tall column excludes its x-range at every row', () => {
    const m = createMargins({ geometry: () => flatGeometry });
    m.addKeepOut('engine', 'sidebar', () => rect(0, 0, 220, 800));
    m.refresh(desktop, strip, cam(desktop));
    const slot = m.reserve('a', req({ w: 400, minW: 20, y: 3000 }));
    // The lane is [0, 260]; the sidebar takes [0, 220]: 40 px remain.
    expect(slot?.rect).toEqual({ x: 220, y: 3000, w: 40, h: 100 });
    expect(m.reserve('a', req({ w: 100, y: 3000 }))).toBeNull();
  });

  it('a tall column is cut from the sheet where it is seen: away from the reading row the lane beside the strip is wider than the screen gap', () => {
    const m = createMargins({ geometry: () => receding });
    m.addKeepOut('engine', 'sidebar', () => rect(0, 0, 220, 800));
    m.refresh(desktop, strip, cam(desktop));
    // At the reading row (y 360, scale 1) the sidebar covers the sheet's [0, 220]: 40 px remain beside the strip.
    expect(m.reserve('a', req({ w: 400, minW: 20, y: 320, h: 80 }))?.rect.w).toBe(40);
    // Three viewports below it the sheet is seen at a third: the sidebar covers [-1271, -613] of it and the lane is far wider.
    const far = m.reserve('a', req({ w: 400, minW: 20, y: 3000 }));
    expect(far?.rect.w).toBe(400);
    expect((far?.rect.x ?? 0) + (far?.rect.w ?? 0)).toBe(260);
  });

  it('seats a request in the room nearest the strip that holds it, not in the widest room beyond a column of chrome', () => {
    const m = createMargins({ geometry: () => flatGeometry });
    m.addKeepOut('engine', 'lists', () => rect(940, 0, 160, 800));
    m.refresh(desktop, strip, cam(desktop));
    // The right lane is cut into [900, 940] and [1100, 1280]: a 30 px mark sits against the strip, not out at 1100.
    expect(m.reserve('a', req({ side: 'end', w: 30, minW: 30, y: 3000 }))?.rect.x).toBe(900);
    // One that does not fit against the strip goes where it does.
    expect(m.reserve('a', req({ side: 'end', w: 100, minW: 60, y: 3000 }))?.rect.x).toBe(1100);
  });

  it('a short one (a docked globe) excludes only the rows it covered when it was sampled', () => {
    const m = createMargins({ geometry: () => flatGeometry });
    m.addKeepOut('engine', 'globe', () => rect(0, 700, 120, 100));
    m.refresh(desktop, strip, cam(desktop));
    expect(m.reserve('a', req({ w: 250, y: 100 }))?.rect.w).toBe(250);
    expect(m.reserve('a', req({ w: 250, minW: 250, y: 720 }))).toBeNull();
    expect(m.reserve('a', req({ w: 100, minW: 100, y: 720 }))?.rect.x).toBe(120 + 40);
  });

  it('is sampled only by refresh (a family asking never reads the page) and can be removed', () => {
    let reads = 0;
    const m = createMargins({ geometry: () => flatGeometry });
    const off = m.addKeepOut('x', 'a', () => {
      reads += 1;
      return rect(0, 0, 100, 800);
    });
    m.refresh(desktop, strip, cam(desktop));
    expect(reads).toBe(1);
    m.reserve('a', req());
    m.reserve('a', req({ y: 500 }));
    expect(reads).toBe(1);
    off();
    m.refresh(desktop, strip, cam(desktop));
    expect(reads).toBe(1);
  });

  it('survives a provider that returns null or an empty rect', () => {
    const m = createMargins({ geometry: () => flatGeometry });
    m.addKeepOut('x', 'null', () => null);
    m.addKeepOut('x', 'empty', () => rect(0, 0, 0, 0));
    m.refresh(desktop, strip, cam(desktop));
    expect(m.reserve('a', req({ w: 100 }))).not.toBeNull();
  });
});

describe('order', () => {
  it('gives equal priorities the same places whatever order the families asked in (a tier round-trip remounts them)', () => {
    const asks: Array<[string, MarginRequest]> = [
      ['graphs', req({ family: 'graphs', priority: 60, w: 200, minW: 120 })],
      ['scroll-hint', req({ family: 'scroll-hint', priority: 60, w: 200, minW: 120 })],
      ['cubes', req({ family: 'cubes', priority: 10, w: 120, minW: 60 })],
    ];
    const layout = (list: Array<[string, MarginRequest]>) => {
      const m = make();
      const slots = new Map(list.map(([owner, r]) => [owner, m.reserve(owner, r)]));
      m.refresh(desktop, strip, cam(desktop));
      return Object.fromEntries(
        // A slot that lost its place to a later, higher-ranked request is held but not granted: the same as none.
        [...slots].map(([owner, slot]) => [owner, slot?.granted ? { ...slot.rect, side: slot.side } : null]),
      );
    };
    const first = layout(asks);
    expect(layout([...asks].reverse())).toEqual(first);
    expect(layout([asks[2], asks[0], asks[1]] as Array<[string, MarginRequest]>)).toEqual(first);
  });
});
