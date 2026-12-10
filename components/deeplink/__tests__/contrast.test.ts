/**
 * The clinic scheme's contrast table, executable: every text pair of the Deeplink pages at 4.5:1 or better (focus rings
 * and figure lines at 3:1), the series colours on their grounds, the plate numerals and the retired faces. The values
 * in `palette.ts` are checked against the tokens in `deeplink.css`, so the two cannot drift.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CORE, SERIES, plateNumeral } from '../palette';

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};
const css = readFileSync(new URL('../deeplink.css', import.meta.url), 'utf8');
const token = (name: string) => new RegExp(`${name}:\\s*(#[0-9a-fA-F]{6})`).exec(css)?.[1]?.toLowerCase();

describe('the tokens in deeplink.css and the table in palette.ts', () => {
  it.each([
    ['--dlc-bg', CORE.ground],
    ['--dl-lapis-0', CORE.field],
    ['--dl-lapis-2', CORE.panel],
    ['--dl-lapis-3', CORE.hover],
    ['--dl-vellum', CORE.leaf],
    ['--dl-ink', CORE.ink],
    ['--dl-text', CORE.ink],
    ['--dl-gilt-hi', CORE.ink],
    ['--dl-ink-soft', CORE.soft],
    ['--dl-text-soft', CORE.soft],
    ['--dl-gilt', CORE.accent],
    ['--dlc-acc-ink', CORE.accent],
    ['--dlc-acc', CORE.accentMark],
    ['--dl-carmine', CORE.carmine],
    ['--dl-enamel', CORE.graphite],
  ] as const)('binds %s to %s', (name, value) => {
    expect(token(name)).toBe(value);
  });
});

describe('text on the ground, a leaf, a panel and a hover', () => {
  it.each([
    ['ink', CORE.ink],
    ['soft ink', CORE.soft],
    ['accent', CORE.accent],
    ['carmine', CORE.carmine],
  ] as const)('%s reads on every ground the pages set', (_n, fg) => {
    for (const bg of [CORE.ground, CORE.leaf, CORE.field, CORE.panel, CORE.hover]) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });
  it('prints white on the accent and on the ink (the pill, the pressed toggle, a step number)', () => {
    expect(ratio(CORE.leaf, CORE.accent)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(CORE.leaf, CORE.ink)).toBeGreaterThanOrEqual(4.5);
  });
  it('reads oxblood on a leaf', () => {
    expect(ratio(CORE.oxblood, CORE.leaf)).toBeGreaterThanOrEqual(4.5);
  });
  it('keeps the focus ring above 3:1 on the ground, a leaf and a panel, and white above 3:1 on graphite', () => {
    for (const bg of [CORE.ground, CORE.leaf, CORE.panel]) expect(ratio(CORE.ink, bg)).toBeGreaterThanOrEqual(3);
    expect(ratio('#ffffff', CORE.graphite)).toBeGreaterThanOrEqual(3);
  });
});

describe('the graphite readouts', () => {
  it('reads their ink, soft ink and accent on graphite', () => {
    for (const fg of [CORE.graphiteInk, CORE.graphiteSoft, CORE.graphiteAccent]) expect(ratio(fg, CORE.graphite), fg).toBeGreaterThanOrEqual(4.5);
  });
});

describe('the series', () => {
  it('keeps every series line at 3:1 on its ground', () => {
    for (const [g, s] of Object.entries(SERIES)) {
      for (const k of ['s1', 's2', 's3'] as const) expect(ratio(s[k], s.ground), `${g} ${k}`).toBeGreaterThanOrEqual(3);
    }
  });
  it('keeps the series labels (soft ink) readable on their grounds', () => {
    for (const [g, s] of Object.entries(SERIES)) expect(ratio(s.ref, s.ground), g).toBeGreaterThanOrEqual(4.5);
  });
});

describe('numerals', () => {
  it('sets Roman for most readers and the reader’s own digits for Arabic', () => {
    expect([1, 4, 8, 9].map((n) => plateNumeral(n))).toEqual(['I', 'IV', 'VIII', 'IX']);
    expect(plateNumeral(3, 'ar')).toBe('٣');
  });
});

describe('the type', () => {
  it('names no face but Geist, Geist Mono and the math face in any page sheet', () => {
    const dir = new URL('../styles/', import.meta.url);
    for (const f of readdirSync(dir)) {
      if (!f.endsWith('.css')) continue;
      const sheet = readFileSync(new URL(f, dir), 'utf8');
      for (const face of ['Garamond', 'IM Fell', 'JetBrains', 'DM Serif', 'Cardo', 'Old Standard', 'Bellefair', 'Brygada']) {
        expect(sheet.replace(/\/\*[\s\S]*?\*\//g, ''), `${f} ${face}`).not.toContain(face);
      }
    }
  });
  it('keeps the focus rule above the global one (a deeper selector than a:focus-visible)', () => {
    expect(css).toMatch(/\.dl-root :is\(a, button, input, select, textarea, summary[^)]*\):focus-visible/);
  });
  it('loads no page-only font file from the routes', () => {
    for (const r of ['capabilities/index', 'capabilities/$id', 'co-scientist', 'instrument', 'methods', 'ethics', 'open-problems', 'index', 'overview']) {
      const src = readFileSync(new URL(`../../../app/routes/deeplink/${r}.tsx`, import.meta.url), 'utf8');
      expect(src, r).not.toContain('app/fonts/deeplink-');
    }
  });
});
