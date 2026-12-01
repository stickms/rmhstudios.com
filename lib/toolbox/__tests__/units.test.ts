import { describe, expect, it } from 'vitest';
import { UNITS, UNIT_CATEGORIES, convertUnit, unitName } from '@/lib/toolbox/units';

describe('convertUnit', () => {
  it('converts across systems', () => {
    expect(convertUnit('length', 1, 'mi', 'km')).toBe(1.609344);
    expect(convertUnit('mass', 1, 'lb', 'g')).toBe(453.59237);
    expect(convertUnit('volume', 1, 'cup', 'ml')).toBe(236.5882365);
    expect(convertUnit('speed', 100, 'kmh', 'mph')).toBeCloseTo(62.1371192, 6);
    expect(convertUnit('area', 1, 'ac', 'm2')).toBe(4046.8564224);
    expect(convertUnit('time', 2, 'h', 'min')).toBe(120);
  });

  it('distinguishes decimal and binary data units', () => {
    expect(convertUnit('data', 1, 'KB', 'B')).toBe(1000);
    expect(convertUnit('data', 1, 'KiB', 'B')).toBe(1024);
    expect(convertUnit('data', 1, 'MiB', 'KiB')).toBe(1024);
    expect(convertUnit('data', 8, 'bit', 'B')).toBe(1);
  });

  it('converts temperatures through kelvin, including the offsets', () => {
    expect(convertUnit('temperature', 100, 'c', 'f')).toBe(212);
    expect(convertUnit('temperature', -40, 'c', 'f')).toBe(-40);
    expect(convertUnit('temperature', 0, 'c', 'k')).toBe(273.15);
    expect(convertUnit('temperature', 32, 'f', 'c')).toBe(0);
  });

  it('round-trips every pair in every category', () => {
    for (const category of UNIT_CATEGORIES) {
      for (const a of UNITS[category]) {
        for (const b of UNITS[category]) {
          const there = convertUnit(category, 12.5, a.id, b.id);
          const back = convertUnit(category, there, b.id, a.id);
          expect(back, `${a.id} -> ${b.id}`).toBeCloseTo(12.5, 6);
        }
      }
    }
  });

  it('has unique unit ids within a category and rejects strangers', () => {
    for (const category of UNIT_CATEGORIES) {
      const ids = UNITS[category].map((u) => u.id);
      expect(new Set(ids).size).toBe(ids.length);
    }
    expect(convertUnit('length', 1, 'kg', 'm')).toBeNaN();
  });

  it('names units in the reader language when Intl knows them', () => {
    expect(unitName('en', UNITS.length[3] as never)).toBe('kilometer');
    expect(unitName('en', UNITS.length[8] as never)).toBe('nmi');
  });
});
