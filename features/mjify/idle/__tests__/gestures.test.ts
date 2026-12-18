// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { documentScroll, layoutKey, scrollGesture } from '../gestures';

const body = {};
const html = { clientWidth: 390, clientHeight: 844 };
const doc = { body, documentElement: html } as unknown as Document;
const button = {};

const ev = (type: string, extra: Record<string, unknown> = {}) => ({ type, ...extra }) as unknown as Event;

describe('idle gestures', () => {
  it('counts a wheel, a finger and a pen as the start of a scroll, a mouse not', () => {
    expect(scrollGesture(ev('wheel'), doc)).toBe(true);
    expect(scrollGesture(ev('touchstart'), doc)).toBe(true);
    expect(scrollGesture(ev('touchmove'), doc)).toBe(true);
    expect(scrollGesture(ev('pointerdown', { pointerType: 'touch' }), doc)).toBe(true);
    expect(scrollGesture(ev('pointermove', { pointerType: 'pen' }), doc)).toBe(true);
    expect(scrollGesture(ev('pointerdown', { pointerType: 'mouse' }), doc)).toBe(false);
    expect(scrollGesture(ev('pointermove', { pointerType: 'mouse' }), doc)).toBe(false);
  });

  it('a tap still returns the page', () => {
    expect(scrollGesture(ev('pointerup', { pointerType: 'touch' }), doc)).toBe(false);
    expect(scrollGesture(ev('focusin'), doc)).toBe(false);
  });

  it('counts scroll keys only when they reach the page', () => {
    for (const key of ['ArrowDown', 'PageDown', ' ', 'End']) {
      expect(scrollGesture(ev('keydown', { key, target: body }), doc)).toBe(true);
    }
    expect(scrollGesture(ev('keydown', { key: ' ', target: button }), doc)).toBe(false);
    expect(scrollGesture(ev('keydown', { key: 'ArrowDown', target: body, ctrlKey: true }), doc)).toBe(false);
    expect(scrollGesture(ev('keydown', { key: 'a', target: body }), doc)).toBe(false);
  });

  it('only a scroll of the document itself moshes', () => {
    expect(documentScroll(ev('scroll', { target: doc }), doc)).toBe(true);
    expect(documentScroll(ev('scroll', { target: body }), doc)).toBe(false);
    expect(documentScroll(ev('scroll', { target: button }), doc)).toBe(false);
  });

  it('keys the layout viewport and pixel ratio, which a toolbar or a pinch zoom leaves alone', () => {
    expect(layoutKey(doc, 3)).toBe('390x844@3');
    expect(layoutKey(doc, 2)).not.toBe(layoutKey(doc, 3));
  });
});
