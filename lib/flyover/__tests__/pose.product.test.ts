/// <reference types="node" />
/**
 * The raise sources and the typing hold (Sprint 16, feature 12): combination by max, the settle after 0.9 H of scroll,
 * the 300 ms hover dwell and its 350 ms rise, focus precedence and "another row raises", touch and pinch, and the
 * typing hold's focus row and release. Synthetic planes in node; the pixels are in `--case reading-lift`.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { RAISE_MS, RAISE_SETTLE } from '../constants';
import {
  combineRaise,
  createPose,
  easeOutCubic,
  EDITABLE_ROLES,
  FOCUS_REVEAL_MS,
  HOVER_DWELL_MS,
  isEditable,
  scrollSettle,
  TYPING_GRACE_MS,
} from '../pose';
import type { DocRect, Plane, PlaneKind, Viewport } from '../types';

const vp = (scrollY: number): Viewport => ({
  w: 1280,
  h: 800,
  dpr: 1,
  scrollY,
  coarse: false,
  rtl: false,
  phone: false,
});

let nextId = 1;
const plane = (y: number, kind: PlaneKind = 'row', h = 200): Plane => {
  const rect: DocRect = { x: 0, y, w: 600, h };
  return {
    id: nextId++,
    el: {} as HTMLElement,
    kind,
    rect,
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta: { interactive: false },
  };
};

/** A world of planes: each plane's element is a fake object, `planeOf` finds the plane owning it. */
function world(kinds: PlaneKind[] = ['row', 'row', 'row']) {
  const planes = kinds.map((k, i) => plane(i * 300, k));
  const els = planes.map((p, i) => ({ i, plane: p }) as unknown as Element);
  const owner = new Map<Element, Plane>(els.map((el, i) => [el, planes[i]!]));
  const pose = createPose({ planeOf: (el) => (el ? (owner.get(el) ?? null) : null) });
  return { planes, els, pose };
}

describe('the combination', () => {
  it('takes the largest source and clamps to 0..1', () => {
    expect(combineRaise(0, 0.4, 0.2)).toBe(0.4);
    expect(combineRaise()).toBe(0);
    expect(combineRaise(1.4, 0.2)).toBe(1);
    expect(combineRaise(-1)).toBe(0);
  });
  it('eases out: fast at first, 0 at 0 and 1 at 1', () => {
    expect(easeOutCubic(0)).toBe(0);
    expect(easeOutCubic(1)).toBe(1);
    expect(easeOutCubic(0.5)).toBeGreaterThan(0.5);
    expect(easeOutCubic(2)).toBe(1);
  });
});

describe('the settle with scroll distance', () => {
  it('is whole at rest, gone at RAISE_SETTLE of a viewport height, and linear between', () => {
    expect(scrollSettle(0, 800)).toBe(1);
    expect(scrollSettle(RAISE_SETTLE * 800, 800)).toBe(0);
    expect(scrollSettle(-RAISE_SETTLE * 800, 800)).toBe(0);
    expect(scrollSettle((RAISE_SETTLE * 800) / 2, 800)).toBeCloseTo(0.5, 6);
    expect(scrollSettle(5000, 800)).toBe(0);
  });
  it('settles a focused row once the reader scrolls 0.9 H away, and brings it back on the way back', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: false, visible: true }, 0);
    pose.step(0, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    // Past the reveal window, scrolling away settles it.
    const t = FOCUS_REVEAL_MS + 100;
    pose.step(t, vp(0), planes);
    pose.step(t + 16, vp(0.45 * 800), planes);
    expect(planes[1]!.pose.raise).toBeCloseTo(0.5, 2);
    pose.step(t + 32, vp(0.9 * 800), planes);
    expect(planes[1]!.pose.raise).toBe(0);
    pose.step(t + 48, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(1);
  });
});

describe('focus moving inside one row', () => {
  it('measures the settle from where the page is when focus arrives, so a key that scrolls it in keeps the row raised', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: false, visible: true }, 0);
    pose.step(0, vp(0), planes);
    // Tab moves to another control in the same row, and the browser scrolls it into view by 100 px.
    pose.focusIn(els[1]!, { editable: false, visible: true }, 50);
    pose.step(60, vp(100), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    const t = 50 + FOCUS_REVEAL_MS + 10;
    pose.step(t, vp(100), planes);
    pose.step(t + 16, vp(100 + 0.45 * 800), planes);
    expect(planes[1]!.pose.raise).toBeCloseTo(0.5, 2);
  });
});

describe('a scroll that reveals the focused control', () => {
  it('keeps the row raised while it lasts, and settles with scroll after it', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: false, visible: true }, 0);
    pose.step(0, vp(0), planes);
    // A smooth scroll in progress 100 ms and 300 ms later.
    pose.step(100, vp(300), planes);
    pose.step(300, vp(600), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    // The reader scrolls on afterwards: the settle counts from where the reveal ended.
    pose.step(FOCUS_REVEAL_MS + 100, vp(600), planes);
    pose.step(FOCUS_REVEAL_MS + 116, vp(600 + 0.45 * 800), planes);
    expect(planes[1]!.pose.raise).toBeCloseTo(0.5, 2);
  });
});

describe('the hover dwell', () => {
  it('raises nothing before 300 ms, then eases to 1 over RAISE_MS', () => {
    const { planes, els, pose } = world();
    pose.pointerOver(els[0]!, true, 1000);
    let s = pose.step(1000, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
    expect(s.wakeIn).toBe(HOVER_DWELL_MS);
    s = pose.step(1000 + HOVER_DWELL_MS - 1, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
    expect(s.wakeIn).toBe(1);
    const t0 = 1000 + HOVER_DWELL_MS;
    s = pose.step(t0, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
    expect(s.active).toBe(true);
    pose.step(t0 + RAISE_MS / 2, vp(0), planes);
    expect(planes[0]!.pose.raise).toBeCloseTo(easeOutCubic(0.5), 6);
    s = pose.step(t0 + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
    expect(s.active).toBe(false);
  });
  it('moving within the same row does not restart the dwell; moving to another row does', () => {
    const { planes, els, pose } = world();
    pose.pointerOver(els[0]!, true, 0);
    pose.pointerOver(els[0]!, true, 200);
    pose.step(HOVER_DWELL_MS, vp(0), planes);
    expect(pose.step(HOVER_DWELL_MS + 10, vp(0), planes).active).toBe(true);
    pose.pointerOver(els[1]!, true, 400);
    const s = pose.step(401, vp(0), planes);
    expect(s.wakeIn).toBe(HOVER_DWELL_MS - 1);
  });
  it('leaving before the dwell ends cancels it; leaving after settles back over RAISE_MS', () => {
    const { planes, els, pose } = world();
    pose.pointerOver(els[0]!, true, 0);
    pose.pointerOut();
    expect(pose.step(500, vp(0), planes).wakeIn).toBeNull();
    expect(planes[0]!.pose.raise).toBe(0);

    pose.pointerOver(els[0]!, true, 1000);
    pose.step(1000 + HOVER_DWELL_MS, vp(0), planes);
    pose.step(1000 + HOVER_DWELL_MS + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
    pose.pointerOut();
    const t = 2000;
    pose.step(t, vp(0), planes);
    pose.step(t + RAISE_MS / 2, vp(0), planes);
    expect(planes[0]!.pose.raise).toBeLessThan(1);
    expect(planes[0]!.pose.raise).toBeGreaterThan(0);
    pose.step(t + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
    expect(pose.busy()).toBe(false);
  });
  it('never raises on a coarse pointer, a pinch-zoomed page or a kind that is not a row', () => {
    const { planes, els, pose } = world(['row', 'title', 'row']);
    pose.pointerOver(els[0]!, false, 0);
    expect(pose.step(1000, vp(0), planes).wakeIn).toBeNull();
    expect(planes[0]!.pose.raise).toBe(0);
    pose.pointerOver(els[1]!, true, 0);
    expect(pose.step(1000, vp(0), planes).wakeIn).toBeNull();
    pose.setPinched(true);
    pose.pointerOver(els[2]!, true, 0);
    expect(pose.step(1000, vp(0), planes).wakeIn).toBeNull();
    expect(pose.pinched()).toBe(true);
    pose.setPinched(false);
    pose.pointerOver(els[2]!, true, 2000);
    expect(pose.step(2000, vp(0), planes).wakeIn).toBe(HOVER_DWELL_MS);
  });
});

describe('focus', () => {
  it('faces the reader at once, in the very next step', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[2]!, { editable: false, visible: true }, 0);
    const s = pose.step(1, vp(0), planes);
    expect(planes[2]!.pose.raise).toBe(1);
    expect(s.active).toBe(false);
  });
  it('is not a raise when focus is not visible (a click that only focused a control)', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[2]!, { editable: false, visible: false }, 0);
    pose.step(1, vp(0), planes);
    expect(planes[2]!.pose.raise).toBe(0);
  });
  it('the newest raise wins: a dwell that completes after focus takes over, and the focused row settles', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[0]!, { editable: false, visible: true }, 0);
    pose.pointerOver(els[1]!, true, 100);
    pose.step(100, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
    expect(planes[1]!.pose.raise).toBe(0);
    pose.step(100 + HOVER_DWELL_MS, vp(0), planes);
    pose.step(100 + HOVER_DWELL_MS + RAISE_MS, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    expect(planes[0]!.pose.raise).toBe(0);
  });
  it('focus arriving later beats an older hover on another row', () => {
    const { planes, els, pose } = world();
    pose.pointerOver(els[0]!, true, 0);
    pose.step(HOVER_DWELL_MS, vp(0), planes);
    pose.step(HOVER_DWELL_MS + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
    pose.focusIn(els[2]!, { editable: false, visible: true }, 1000);
    pose.step(1000, vp(0), planes);
    expect(planes[2]!.pose.raise).toBe(1);
    pose.step(1000 + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
  });
  it('focus and pointer leaving settles the row back over RAISE_MS', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[0]!, { editable: false, visible: true }, 0);
    pose.step(0, vp(0), planes);
    pose.focusOut(0);
    pose.step(10, vp(0), planes);
    pose.step(10 + RAISE_MS / 2, vp(0), planes);
    expect(planes[0]!.pose.raise).toBeGreaterThan(0);
    expect(planes[0]!.pose.raise).toBeLessThan(1);
    pose.step(10 + RAISE_MS, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(0);
  });
  it('pins the focused row so the window can be widened to it', () => {
    const { planes, els, pose } = world();
    expect(pose.pinnedPlane(planes)).toBeNull();
    pose.focusIn(els[2]!, { editable: false, visible: true }, 0);
    expect(pose.pinnedPlane(planes)).toBe(planes[2]);
    expect(pose.pinnedPlane([planes[0]!])).toBeNull();
  });
  it('drops the raise of a plane that left the surface', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[0]!, { editable: false, visible: true }, 0);
    pose.step(0, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
    pose.step(1, vp(0), planes.slice(1));
    expect(planes[0]!.pose.raise).toBe(0);
  });
});

describe('the typing hold', () => {
  it('raises the box to 1, eases the camera focus row onto its centre and does not settle with scroll', () => {
    const { planes, els, pose } = world();
    expect(pose.typing()).toBe(false);
    expect(pose.focusFor(700, 0)).toBeNull();
    pose.focusIn(els[1]!, { editable: true, visible: true }, 0);
    expect(pose.typing()).toBe(true);
    pose.step(0, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    const centre = planes[1]!.rect.y + planes[1]!.rect.h / 2;
    // The camera starts at the reading row and arrives over RAISE_MS.
    expect(pose.focusFor(700, 0)).toBeNull();
    const mid = pose.focusFor(700, RAISE_MS / 2)!;
    expect(mid).toBeLessThan(700);
    expect(mid).toBeGreaterThan(centre);
    expect(pose.focusFor(700, RAISE_MS)).toBeCloseTo(centre, 6);
    pose.step(16, vp(5 * 800), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    expect(pose.focusFor(5 * 800 + 400, 1000)).toBeCloseTo(centre, 6);
  });
  it('poses the row at the height it had when the hold began, with its top following the layout above', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: true, visible: true }, 0);
    pose.step(0, vp(0), planes);
    expect(pose.frozen()).toBeNull();
    const h0 = planes[1]!.rect.h;
    planes[1]!.rect = { ...planes[1]!.rect, h: 400 };
    pose.step(16, vp(0), planes);
    const f = pose.frozen()!;
    expect(f.plane).toBe(planes[1]);
    expect(f.rect.h).toBe(h0);
    expect(f.rect.y).toBe(planes[1]!.rect.y);
    // The camera's row is the box's top plus half its first height, not half its grown height.
    expect(pose.focusFor(700, 5000)).toBeCloseTo(planes[1]!.rect.y + h0 / 2, 6);
    planes[1]!.rect = { ...planes[1]!.rect, y: planes[1]!.rect.y + 30 };
    pose.step(32, vp(0), planes);
    expect(pose.frozen()!.rect.y).toBe(planes[1]!.rect.y);
  });
  it('releases after focusout: the camera eases back, the row settles, the hold is gone', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: true, visible: true }, 0);
    pose.step(0, vp(0), planes);
    pose.step(1000, vp(0), planes);
    pose.focusOut(1000);
    expect(pose.typing()).toBe(false);
    // Inside the grace nothing changes (a box swapped for another keeps its hold).
    pose.step(1100, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(1);
    expect(pose.focusFor(700, 1100)).not.toBeNull();
    // Past it the camera and the raise ease out over RAISE_MS.
    const t = 1000 + TYPING_GRACE_MS + 10;
    pose.step(t, vp(0), planes);
    const mid = pose.focusFor(700, t + RAISE_MS / 2)!;
    expect(mid).toBeGreaterThan(planes[1]!.rect.y + planes[1]!.rect.h / 2);
    expect(mid).toBeLessThan(700);
    pose.step(t + RAISE_MS + 5, vp(0), planes);
    expect(planes[1]!.pose.raise).toBe(0);
    expect(pose.focusFor(700, t + RAISE_MS + 5)).toBeNull();
    expect(pose.frozen()).toBeNull();
  });
  it('keeps the hold when the box is replaced at the same place, and starts anew for one somewhere else', () => {
    const old = plane(300, 'composer', 105);
    const swapped = plane(301, 'composer', 400);
    const elsewhere = plane(900, 'composer', 105);
    const a = {} as Element;
    const b = {} as Element;
    const c = {} as Element;
    const owner = new Map<Element, Plane>([
      [a, old],
      [b, swapped],
      [c, elsewhere],
    ]);
    const all = [old, swapped, elsewhere];
    const pose = createPose({ planeOf: (el) => (el ? (owner.get(el) ?? null) : null) });
    pose.focusIn(a, { editable: true, visible: true }, 0);
    pose.step(0, vp(0), all);
    pose.focusOut(500);
    pose.focusIn(b, { editable: true, visible: true }, 500);
    pose.step(510, vp(0), all);
    // The hold kept the first box's height: the replacement is posed at 105, with its top where it is.
    expect(pose.frozen()?.plane).toBe(swapped);
    expect(pose.frozen()?.rect.h).toBe(105);
    pose.focusOut(600);
    pose.focusIn(c, { editable: true, visible: true }, 600);
    pose.step(610, vp(0), all);
    // Somewhere else: a new hold on that box (its own height, so nothing is frozen).
    expect(pose.frozen()).toBeNull();
    expect(pose.focusFor(5000, 5000)).toBeCloseTo(900 + 105 / 2, 6);
  });
  it('is held for any editable, visible or not (a mouse click into the composer)', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[0]!, { editable: true, visible: false }, 0);
    pose.step(0, vp(0), planes);
    expect(planes[0]!.pose.raise).toBe(1);
  });
  it('can be held and released by hand', () => {
    const { planes, pose } = world();
    pose.holdFocusRow(planes[2]!, 0);
    expect(pose.focusFor(700, RAISE_MS)).toBeCloseTo(planes[2]!.rect.y + planes[2]!.rect.h / 2, 6);
    pose.releaseFocusRow(1000);
    expect(pose.focusFor(700, 1000 + RAISE_MS)).toBeNull();
  });
  it('reset puts every raise back and releases the hold', () => {
    const { planes, els, pose } = world();
    pose.focusIn(els[1]!, { editable: true, visible: true }, 0);
    pose.step(0, vp(0), planes);
    pose.reset();
    expect(planes[1]!.pose.raise).toBe(0);
    expect(pose.typing()).toBe(false);
    expect(pose.focusFor(700, 5000)).toBeNull();
    expect(pose.busy()).toBe(false);
  });
});

describe('the editable check', () => {
  const el = (tagName: string, extra: { isContentEditable?: boolean; role?: string } = {}) => ({
    tagName,
    isContentEditable: extra.isContentEditable ?? false,
    closest: (sel: string) => (extra.role && sel.includes(`[role="${extra.role}"]`) ? {} : null),
  });

  it('is typing in a field, a contenteditable and a custom editor, and nothing else', () => {
    for (const tag of ['INPUT', 'TEXTAREA', 'SELECT']) expect(isEditable(el(tag))).toBe(true);
    expect(isEditable(el('DIV', { isContentEditable: true }))).toBe(true);
    for (const role of ['textbox', 'searchbox', 'combobox']) expect(isEditable(el('SPAN', { role }))).toBe(true);
    expect(isEditable(el('A'))).toBe(false);
    expect(isEditable(el('BUTTON', { role: 'menu' }))).toBe(false);
    expect(isEditable(null)).toBe(false);
    expect(isEditable({})).toBe(false);
  });

  it("is the site's own rule (isTypingTarget in lib/shortcuts/registry.ts), repeated to keep it off the critical path", () => {
    const src = readFileSync(join(__dirname, '../../shortcuts/registry.ts'), 'utf8');
    const body = /export function isTypingTarget[\s\S]*?\n}/.exec(src)?.[0] ?? '';
    expect(body).toContain('target.isContentEditable');
    expect(body).toContain('/^(INPUT|TEXTAREA|SELECT)$/');
    expect(body.replace(/\s+/g, ' ')).toContain(`'${EDITABLE_ROLES}'`);
  });
});
