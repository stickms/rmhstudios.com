// @vitest-environment node
/**
 * The world beside the shell's sidebar (components/world/layer.ts, docs/world.md "Beside the sidebar"): where the
 * layer starts, measured from the sidebar's boxes in either direction, and which clicks outside it follow the shell's
 * navigation out of the world.
 */
import { describe, expect, it } from 'vitest';
import { followsOut, worldStart, type NavClick } from '../layer';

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
