import { describe, expect, it } from 'vitest';
import { hexToHsv, hsvToHex, normalizeHex, readableInk } from '@/lib/hsv-color';

describe('hsv-color', () => {
  it('normalizes hex input', () => {
    expect(normalizeHex('#ABCDEF')).toBe('#abcdef');
    expect(normalizeHex('abc')).toBe('#aabbcc');
    expect(normalizeHex(' #f00 ')).toBe('#ff0000');
    expect(normalizeHex('#12345')).toBeNull();
    expect(normalizeHex('red')).toBeNull();
  });

  it('converts the primaries and greys', () => {
    expect(hexToHsv('#ff0000')).toEqual({ h: 0, s: 100, v: 100 });
    expect(hexToHsv('#00ff00').h).toBe(120);
    expect(hexToHsv('#0000ff').h).toBe(240);
    expect(hexToHsv('#000000')).toEqual({ h: 0, s: 0, v: 0 });
    expect(hexToHsv('#808080').s).toBe(0);
    expect(hsvToHex({ h: 120, s: 100, v: 100 })).toBe('#00ff00');
    expect(hsvToHex({ h: 0, s: 0, v: 100 })).toBe('#ffffff');
  });

  it('round-trips every colour on a coarse grid', () => {
    for (let r = 0; r <= 255; r += 51)
      for (let g = 0; g <= 255; g += 51)
        for (let b = 0; b <= 255; b += 51) {
          const hex = `#${[r, g, b].map((x) => x.toString(16).padStart(2, '0')).join('')}`;
          expect(hsvToHex(hexToHsv(hex))).toBe(hex);
        }
  });

  it('picks the ink that reads on a colour', () => {
    expect(readableInk('#ffffff')).toBe('#000000');
    expect(readableInk('#ffff00')).toBe('#000000');
    expect(readableInk('#000000')).toBe('#ffffff');
    expect(readableInk('#1d4ed8')).toBe('#ffffff');
  });
});
