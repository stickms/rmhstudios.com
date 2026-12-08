// @vitest-environment node
/**
 * The world beside the shell's sidebar (components/world/layer.ts, docs/world.md "Beside the sidebar"): where the
 * layer starts, measured from the sidebar's boxes in either direction, and which clicks outside it follow the shell's
 * navigation out of the world.
 */
import { describe, expect, it } from 'vitest';
import { followsOut, keyInWorld, keyScroll, wheelDown, worldClear, worldStart, type NavClick, type ScrollKey, type ScrollWheel } from '../layer';

const box = (left: number, width: number) => ({ left, right: left + width, width });

describe('worldStart', () => {
  it('starts at the sidebar’s inline-end edge, wherever the centred frame put it', () => {
    expect(worldStart([box(0, 172)], false, 1280)).toBe(172);
    // A window wider than the frame's cap: the frame is centred, so the sidebar comes in by --ed-inset.
    expect(worldStart([box(120, 172), box(120, 172)], false, 1920)).toBe(292);
  });
  it('mirrors in RTL, where the sidebar is on the right', () => {
    expect(worldStart([box(1108, 172)], true, 1280)).toBe(172);
  });
  it('takes the farther edge of the sidebar and the globe’s box, and ignores a box that is not shown', () => {
    expect(worldStart([box(0, 172), box(0, 180), box(0, 0)], false, 1280)).toBe(180);
    expect(worldStart([], false, 1280)).toBe(0);
  });
  it('never gives up more than half the window', () => {
    expect(worldStart([box(0, 900)], false, 1280)).toBe(640);
  });
});

/** A fake element: matches the selectors it is given, and `closest` answers from them. */
function el(matches: Record<string, boolean>, attrs: Record<string, string> = {}) {
  const self = {
    closest: (sel: string) => (sel.split(',').some((s) => matches[s.trim()]) ? self : null),
    getAttribute: (name: string) => attrs[name] ?? null,
  };
  return self as unknown as Element;
}
const click = (target: Element | null, extra: Partial<NavClick> = {}): NavClick => ({
  target,
  button: 0,
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  defaultPrevented: false,
  ...extra,
});

describe('followsOut', () => {
  const link = el({ '.site-sidebar': true, 'a[href]': true });
  it('follows a plain click on a link in the sidebar, and the globe', () => {
    expect(followsOut(click(link))).toBe(true);
    expect(followsOut(click(el({ '.globe-nav': true, '.globe-nav__globe': true })))).toBe(true);
    expect(followsOut(click(el({ '.ed-bar': true, 'a[href]': true })))).toBe(true);
  });
  it('leaves the world open for a click that opens a new tab or window', () => {
    expect(followsOut(click(link, { metaKey: true }))).toBe(false);
    expect(followsOut(click(link, { ctrlKey: true }))).toBe(false);
    expect(followsOut(click(link, { button: 1 }))).toBe(false);
    expect(followsOut(click(el({ '.site-sidebar': true, 'a[href]': true }, { target: '_blank' })))).toBe(false);
  });
  it('ignores anything that is not a link, and anything outside the shell’s navigation', () => {
    expect(followsOut(click(el({ '.site-sidebar': true })))).toBe(false);
    expect(followsOut(click(el({ 'a[href]': true })))).toBe(false);
    expect(followsOut(click(null))).toBe(false);
  });
});

describe('what bends an armed page (keyScroll, wheelDown)', () => {
  const key = (k: string, over: Partial<ScrollKey> = {}): ScrollKey => ({
    key: k,
    shiftKey: false,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    defaultPrevented: false,
    target: null,
    ...over,
  });
  /** A fake element that matches what `matches` says. */
  const el = (matches: (sel: string) => boolean) => ({ closest: (sel: string) => (matches(sel) ? {} : null) }) as unknown as EventTarget;

  it('the keys that scroll the page down', () => {
    expect(keyScroll(key('ArrowDown'), 800, 500)).toBe(40);
    expect(keyScroll(key('PageDown'), 800, 500)).toBe(700);
    expect(keyScroll(key(' '), 800, 500)).toBe(700);
    expect(keyScroll(key('End'), 800, 500)).toBe(500);
  });
  it('never up, never with a modifier, never Escape or ~', () => {
    for (const k of ['ArrowUp', 'PageUp', 'Home', 'Escape', '~', 'j']) expect(keyScroll(key(k), 800, 500)).toBe(0);
    expect(keyScroll(key(' ', { shiftKey: true }), 800, 500)).toBe(0);
    expect(keyScroll(key('ArrowDown', { ctrlKey: true }), 800, 500)).toBe(0);
    expect(keyScroll(key('PageDown', { altKey: true }), 800, 500)).toBe(0);
    expect(keyScroll(key('ArrowDown', { defaultPrevented: true }), 800, 500)).toBe(0);
  });
  it('never in a field or a control that owns the key; Space on a button presses it', () => {
    const field = el((s) => s.includes('input'));
    expect(keyScroll(key('ArrowDown', { target: field }), 800, 500)).toBe(0);
    const button = el((s) => s.startsWith('button'));
    expect(keyScroll(key(' ', { target: button }), 800, 500)).toBe(0);
    expect(keyScroll(key('PageDown', { target: button }), 800, 500)).toBe(700);
  });
  it('a wheel or trackpad turn down, in px; not up, sideways or a pinch', () => {
    const w = (deltaY: number, over: Partial<ScrollWheel> = {}): ScrollWheel => ({ deltaX: 0, deltaY, deltaMode: 0, ctrlKey: false, defaultPrevented: false, ...over });
    expect(wheelDown(w(100), 800)).toBe(100);
    expect(wheelDown(w(3, { deltaMode: 1 }), 800)).toBe(120);
    expect(wheelDown(w(1, { deltaMode: 2 }), 800)).toBe(800);
    expect(wheelDown(w(-100), 800)).toBe(0);
    expect(wheelDown(w(10, { deltaX: 30 }), 800)).toBe(0);
    expect(wheelDown(w(10, { ctrlKey: true }), 800)).toBe(0);
  });
});

describe('keyInWorld: which keys the shown world moves with', () => {
  /** A fake document, the world's layer and elements in and beside it. */
  const doc = { body: null as unknown, documentElement: null as unknown };
  const node = (matches: (sel: string) => boolean, inLayer: boolean) =>
    ({ ownerDocument: doc, inLayer, closest: (sel: string) => (sel.split(',').some((x) => matches(x.trim())) ? {} : null) }) as unknown as Element & { inLayer: boolean };
  const body = node(() => false, false);
  const root = node(() => false, false);
  doc.body = body;
  doc.documentElement = root;
  const layer = { contains: (x: unknown) => !!(x as { inLayer?: boolean }).inLayer } as unknown as Element;
  const back = node((s) => s === 'button', true);
  const canvas = node(() => false, true);
  const sidebarLink = node((s) => s === 'a[href]', false);
  const field = node((s) => s === 'input', false);
  const menuItem = node((s) => s === '[role="menu"]', false);
  const press = (target: unknown, defaultPrevented = false) => ({ target: target as EventTarget, defaultPrevented });

  it('moves with a key on the layer (Back, the canvas) or on the page’s body and root', () => {
    for (const t of [back, canvas, body, root]) expect(keyInWorld(press(t), layer)).toBe(true);
  });
  it('leaves a key that was already handled: the armed page’s first key, which took the page over with it', () => {
    expect(keyInWorld(press(body, true), layer)).toBe(false);
    expect(keyInWorld(press(back, true), layer)).toBe(false);
  });
  it('leaves the sidebar, the editions bar, a field and a menu beside the world alone', () => {
    for (const t of [sidebarLink, field, menuItem]) expect(keyInWorld(press(t), layer)).toBe(false);
    expect(keyInWorld(press(null), layer)).toBe(false);
  });
  it('leaves a control in the layer that owns its keys', () => {
    expect(keyInWorld(press(node((s) => s === '[role="slider"]', true)), layer)).toBe(false);
  });
});

describe('worldClear (iOS: the editions bar over the layer)', () => {
  // The layer sits at document y `--world-top` plus `base`; on screen its top is that less the window's scroll.
  const base = 0;
  const rectTop = (worldTop: number, scrollY: number) => base + worldTop - scrollY;
  it('clears the bar by its overlap at the scroll the layer is moved to', () => {
    expect(worldClear(rectTop(0, 0), 0, 0, 50)).toBe(50);
    expect(worldClear(rectTop(0, 0), 0, 0, NaN)).toBe(0);
  });
  it('stays put across a load-more jump: the page scrolled thousands of px since the last sync', () => {
    const was = 120;
    for (const y of [120, 3120, 9000, 0]) expect(worldClear(rectTop(was, y), was, y, 50)).toBe(50);
  });
  it('is right on mount when the window is already scrolled', () => {
    expect(worldClear(rectTop(0, 2400), 0, 2400, 44)).toBe(44);
  });
});
