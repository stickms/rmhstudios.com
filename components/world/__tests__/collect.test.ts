// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { flatScrollTop, type Anchor } from '../collect';

/**
 * Closing the world, or following a link out of it, scrolls the flat page to the camera's place: the inverse of
 * `collectPage`'s `view` (`scrollY + innerHeight / 2 - colTop`), found again through the block's element.
 */
const el = (name: string) => ({ name }) as unknown as Element;
const a = el('a');
const b = el('b');
const c = el('c');
const anchors: Anchor[] = [
  { y: 0, h: 300, el: a },
  { y: 300, h: 400, el: b },
  { y: 700, h: 200, el: c },
];
const H = 800;

describe('flatScrollTop', () => {
  it('with the page where it was read, is the inverse of view', () => {
    const colTop = 120;
    const topOf = (e: Element) => colTop + anchors.find((x) => x.el === e)!.y;
    for (const row of [400, 500, 850]) {
      const scrollY = flatScrollTop(row, anchors, colTop, H, topOf);
      expect(scrollY + H / 2 - colTop).toBe(row);
    }
  });
  it('follows the block under the camera when the page moved since it was read', () => {
    // A picture above loaded: everything from b down moved 90px.
    const tops = new Map<Element, number>([[a, 120], [b, 510], [c, 910]]);
    expect(flatScrollTop(450, anchors, 120, H, (e) => tops.get(e) ?? null)).toBe(510 + 150 - H / 2);
  });
  it('takes the nearest block above when the camera is between blocks or past the last', () => {
    const tops = new Map<Element, number>([[a, 0], [b, 300], [c, 700]]);
    expect(flatScrollTop(1200, anchors, 0, H, (e) => tops.get(e) ?? null)).toBe(700 + 500 - H / 2);
  });
  it('skips a block whose element left the page, and falls back to the column without any', () => {
    const tops = new Map<Element, number>([[a, 1000]]);
    expect(flatScrollTop(450, anchors, 1000, H, (e) => tops.get(e) ?? null)).toBe(1000 + 450 - H / 2);
    expect(flatScrollTop(450, [], 1000, H, () => null)).toBe(1000 + 450 - H / 2);
  });
  it('never scrolls above the page', () => expect(flatScrollTop(100, [], 0, H, () => null)).toBe(0));
});
