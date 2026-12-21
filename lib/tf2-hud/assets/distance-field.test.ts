import { describe, expect, it } from 'vitest';
import { bakeDistanceField, distanceFieldOf, type Pixels } from './distance-field';

const flat = (width: number, height: number, px: (x: number, y: number) => number[]): Pixels => {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data.set(px(x, y), (y * width + x) * 4);
  return { width, height, data };
};
const params = (o: Record<string, string>) => new Map(Object.entries({ $distancealpha: '1', ...o }));

describe('distance field materials', () => {
  // The distance rises from left to right: outside, edge at half way, inside.
  const mask = flat(64, 4, (x) => [255, 255, 255, (x / 63) * 255]);
  const base = flat(4, 2, () => [200, 40, 40, 255]);
  const at = (p: Pixels, u: number) => {
    const i = (Math.floor(p.height / 2) * p.width + Math.floor(u * (p.width - 1))) * 4;
    return [...p.data.slice(i, i + 4)];
  };

  it('is only for materials that ask for it, and reads the mask from the detail texture', () => {
    expect(distanceFieldOf(new Map([['$translucent', '1']]))).toBeNull();
    expect(distanceFieldOf(params({ $distancealphafromdetail: '1', $detail: 'hud\\clock_area_mask' }))?.mask).toBe(
      'hud/clock_area_mask',
    );
  });

  it('cuts the base texture to the shape', () => {
    const out = bakeDistanceField(base, mask, distanceFieldOf(params({}))!);
    expect(at(out, 0.2)[3]).toBe(0);
    expect(at(out, 0.8)).toEqual([200, 40, 40, 255]);
  });

  it('draws the outline inside the edge and the shadow outside it', () => {
    const out = bakeDistanceField(
      base,
      mask,
      distanceFieldOf(
        params({
          $outline: '1',
          $outlinecolor: '[1 1 1]',
          $outlinestart0: '0.45',
          $outlinestart1: '0.5',
          $outlineend0: '0.6',
          $outlineend1: '0.65',
          $glow: '1',
          $glowcolor: '[0 0 0]',
          $glowalpha: '0.5',
          $glowstart: '0.2',
          $glowend: '0.5',
        }),
      )!,
    );
    expect(at(out, 0.55)).toEqual([255, 255, 255, 255]);
    expect(at(out, 0.9)).toEqual([200, 40, 40, 255]);
    const [r, , , a] = at(out, 0.45);
    expect(r).toBe(0);
    expect(a).toBeGreaterThan(60);
    expect(at(out, 0.05)[3]).toBe(0);
  });
});
