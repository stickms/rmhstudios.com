/**
 * The web's canvas, its SVG and its links must place every node at the same pixel (components/explore/web/draw.ts
 * `projection`, the SVG's `xMidYMid meet`, `.xi-node`'s `--k` in explore-index.css). This holds the canvas side: one
 * scale on both axes, the space spanning the box's width and centred from top to bottom.
 */
import { describe, expect, it } from 'vitest';
import { projection, wholeCamera } from '../web/draw';
import { TALL_H, WIDE_H } from '@/lib/explore-index';

const place = (w: number, h: number, layout: 'wide' | 'tall', x: number, y: number) => {
  const { k, ox, oy } = projection({ width: w, height: h, layout }, wholeCamera(layout));
  return [ox + x * k, oy + y * k];
};

describe('the web projection', () => {
  it('on a box of the space shape, is the links’ percentages', () => {
    expect(place(600, (600 * WIDE_H) / 1000, 'wide', 250, 400)).toEqual([150, (400 / WIDE_H) * ((600 * WIDE_H) / 1000)]);
    expect(place(344, 516, 'tall', 1000, TALL_H)).toEqual([344, 516]);
  });

  it('on a taller box, keeps one scale, spans the width and centres the space from top to bottom', () => {
    const [x0, y0] = place(400, 480, 'wide', 0, 0);
    const [x1, y1] = place(400, 480, 'wide', 1000, WIDE_H);
    expect([x0, x1]).toEqual([0, 400]);
    expect(y1 - y0).toBeCloseTo((400 / 1000) * WIDE_H);
    expect(y0).toBeCloseTo((480 - y1) as number);
  });
});
