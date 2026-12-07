import { describe, expect, it } from 'vitest';
import { COURSES, MAX_DIAMETER_MM, MIN_DIAMETER_MM } from '@/lib/rebar-rutabaga/menu';
import { COURSE_IDS } from '@/lib/rebar-rutabaga/course-ids';
import { COURSE_THEME } from '@/lib/rebar-rutabaga/theme';
import { PAGE_GROUNDS } from '@/lib/rebar-rutabaga/pages';
import { caviarHeap, foam, hashId, mercuryLevel, mulberry32, scaleBarMm, specimenShape, stipple, titleSize, weightAxis } from '@/lib/rebar-rutabaga/specimen';
import { MODES, layoutPlate, nearDiameter } from '../Plate';

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

describe('the nine course palettes', () => {
  it('hold ink 7:1, accent 4.5:1 and muted 4.5:1 on their ground', () => {
    for (const id of COURSE_IDS) {
      const t = COURSE_THEME[id];
      expect(ratio(t.ink, t.bg), `${id} ink`).toBeGreaterThanOrEqual(7);
      expect(ratio(t.accent, t.bg), `${id} accent`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(t.muted, t.bg), `${id} muted`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('are nine different stage tints, each a dark that stays beside the steel', () => {
    expect(new Set(COURSE_IDS.map((id) => COURSE_THEME[id].bg)).size).toBe(9);
    for (const id of COURSE_IDS) {
      const bg = COURSE_THEME[id].bg;
      // the stage is the one tinted surface: dark enough that the steel datasheet beside it stays the room
      expect(lum(bg), id).toBeLessThan(0.02);
      expect(ratio('#161220', bg), `${id} against steel`).toBeLessThan(1.4);
    }
  });
  it('gives every page its menu glyph, once, and a path under the site', () => {
    expect(new Set(PAGE_GROUNDS.map((p) => p.key)).size).toBe(PAGE_GROUNDS.length);
    expect(new Set(PAGE_GROUNDS.map((p) => p.glyph)).size).toBe(PAGE_GROUNDS.length);
    for (const p of PAGE_GROUNDS) expect(p.path.startsWith('/rebar-rutabaga')).toBe(true);
  });
});

describe('the specimen', () => {
  it('is the same on every visit, and different for every course', () => {
    const a = specimenShape('rye-espuma', 'espuma');
    expect(specimenShape('rye-espuma', 'espuma')).toEqual(a);
    expect(hashId('gravel')).not.toBe(hashId('rye-espuma'));
    expect(mulberry32(7)()).toBe(mulberry32(7)());
  });
  it('draws a bounded number of nodes per technique', () => {
    const rng = mulberry32(1);
    expect(foam(rng).length).toBeGreaterThan(120);
    expect(foam(mulberry32(1)).length).toBeLessThanOrEqual(260);
    expect(stipple(mulberry32(1))).toHaveLength(900);
    expect(caviarHeap(mulberry32(1)).length).toBeGreaterThan(250);
    expect(caviarHeap(mulberry32(1)).length).toBeLessThanOrEqual(300);
    for (const c of COURSES) {
      const s = specimenShape(c.id, c.technique);
      expect(s.discs.length + s.dots.length + s.needles.length).toBeLessThanOrEqual(900);
    }
  });
  it('keeps foam bubbles inside the sphere and apart', () => {
    const d = foam(mulberry32(hashId('rye-espuma')));
    for (const [x, y, r] of d) expect(Math.hypot(x, y) + r).toBeLessThanOrEqual(0.94);
  });
  it('lets the axes carry the data', () => {
    expect(titleSize(MIN_DIAMETER_MM)).toBe(48);
    expect(titleSize(MAX_DIAMETER_MM)).toBe(96);
    expect(weightAxis(-18)).toBe(400);
    expect(weightAxis(22)).toBe(510);
    expect(weightAxis(62)).toBe(710);
    expect(weightAxis(200)).toBe(900);
    expect(mercuryLevel(-20)).toBe(0);
    expect(mercuryLevel(70)).toBe(1);
    expect(scaleBarMm(6.5)).toBe(10);
    expect(scaleBarMm(31)).toBe(2);
  });
});

describe('the calibration plate', () => {
  it('stands every disc on the ruler in order and diameter sorts, and never overlaps there', () => {
    for (const mode of ['order', 'diameter'] as const) {
      const placed = layoutPlate(mode);
      expect(placed).toHaveLength(9);
      const sorted = [...placed].sort((a, b) => a.x - b.x);
      for (let i = 1; i < sorted.length; i++) expect(sorted[i]!.x - sorted[i]!.r).toBeGreaterThan(sorted[i - 1]!.x + sorted[i - 1]!.r);
      for (const p of placed) expect(p.y + p.r).toBeCloseTo(340);
    }
  });
  it('draws at 3.78 px a millimetre and raises hotter courses higher', () => {
    const t = layoutPlate('temp');
    const by = Object.fromEntries(t.map((p) => [p.id, p]));
    expect(by['rutabaga-400']!.r * 2).toBeCloseTo(38 * 3.78);
    expect(by['marrow-pearls']!.y).toBeLessThan(by['cloudberry-frozen']!.y);
    expect(MODES).toEqual(['order', 'diameter', 'temp']);
  });
  it('names the courses within a millimetre of the vernier', () => {
    expect(nearDiameter(27).map((c) => c.id)).toEqual(['rye-espuma', 'cloudberry-frozen']);
    expect(nearDiameter(15)).toEqual([]);
  });
});
