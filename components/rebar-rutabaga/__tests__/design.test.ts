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
  // The maximalist redesign (2026-12-17): each course page is its own loud world. Every text pair still holds, and the
  // page's ground fights the stage it grew from.
  const hue = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255) as [number, number, number];
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    if (max === min) return { h: 0, s: 0 };
    const d = max - min;
    const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return { h: h * 60, s: d / max };
  };
  it('hold every text pair: stage ink 7:1, stage muted 4.5:1, field ink 7:1, strip ink 4.5:1, the sphere 3:1', () => {
    for (const id of COURSE_IDS) {
      const t = COURSE_THEME[id];
      expect(ratio(t.ink, t.bg), `${id} ink`).toBeGreaterThanOrEqual(7);
      expect(ratio(t.muted, t.bg), `${id} muted`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(t.accent, t.bg), `${id} sphere`).toBeGreaterThanOrEqual(3);
      expect(ratio(t.fieldInk, t.field), `${id} field`).toBeGreaterThanOrEqual(7);
      expect(ratio(t.field2Ink, t.field2), `${id} strip`).toBeGreaterThanOrEqual(4.5);
      // a lumpy button is field ink on the field: its boundary holds 3:1 too
      expect(ratio(t.fieldInk, t.field), `${id} button`).toBeGreaterThanOrEqual(3);
    }
  });
  it('are nine different worlds, each ground clashing with its stage and loud enough to fight', () => {
    expect(new Set(COURSE_IDS.map((id) => COURSE_THEME[id].bg)).size).toBe(9);
    expect(new Set(COURSE_IDS.map((id) => COURSE_THEME[id].ground)).size).toBe(9);
    for (const id of COURSE_IDS) {
      const t = COURSE_THEME[id];
      const g = hue(t.ground);
      expect(g.s, `${id} ground saturation`).toBeGreaterThan(0.6);
      // the stage stays dark enough for its light ink, the ground stays bright beside it
      expect(lum(t.bg), id).toBeLessThan(0.1);
      // at least five saturated hues on the page: the ground, the strips and the three matter colours
      const loud = [t.ground, t.field2, ...t.hot].filter((c) => hue(c).s > 0.55);
      expect(loud.length, `${id} loud colours`).toBeGreaterThanOrEqual(5);
      if (hue(t.bg).s > 0.3) {
        const d = Math.abs(((hue(t.bg).h - g.h + 540) % 360) - 180);
        expect(d, `${id} ground against stage hue`).toBeGreaterThanOrEqual(60);
      }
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
