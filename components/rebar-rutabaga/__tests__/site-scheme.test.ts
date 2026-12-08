import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/** WCAG 2.x contrast of two #rrggbb colours. */
const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

const css = readFileSync('components/rebar-rutabaga/rebar-rutabaga.css', 'utf8');
const token = (name: string) => new RegExp(`--rr-${name}:\\s*(#[0-9a-fA-F]{6})`).exec(css)?.[1] ?? '';

describe('the Rebar & Rutabaga site scheme tokens', () => {
  const [steel, plate, card] = [token('steel'), token('plate'), token('card')];
  it('declare the scheme once', () => {
    expect(steel).toBe('#161220');
    expect(plate).toBe('#221c2c');
    expect(card).toBe('#eeebf2');
    expect(token('candle')).toBe('#f2a24a');
  });
  it('hold the ratios the scheme states on steel and plate', () => {
    for (const bg of [steel, plate]) {
      expect(ratio(token('ink'), bg), `ink on ${bg}`).toBeGreaterThanOrEqual(13);
      expect(ratio(token('muted'), bg), `muted on ${bg}`).toBeGreaterThanOrEqual(6);
      expect(ratio(token('violet'), bg), `violet on ${bg}`).toBeGreaterThanOrEqual(8);
      expect(ratio(token('edge'), bg), `control edge on ${bg}`).toBeGreaterThanOrEqual(3);
    }
    expect(ratio(steel, token('ink')), 'steel on the ink CTA').toBeGreaterThanOrEqual(14);
    expect(ratio(steel, token('violet')), 'steel on violet').toBeGreaterThanOrEqual(8);
  });
  it('hold the ratios on the card', () => {
    expect(ratio(token('card-ink'), card)).toBeGreaterThanOrEqual(15);
    expect(ratio(token('card-muted'), card)).toBeGreaterThanOrEqual(6);
    expect(ratio(token('card-violet'), card)).toBeGreaterThanOrEqual(7.9);
    expect(ratio(token('card-rule'), card)).toBeGreaterThanOrEqual(3);
  });
  it('deepen to the cellar violet-black with ink to spare', () => {
    expect(ratio(token('ink'), '#0e0c12')).toBeGreaterThanOrEqual(15);
    expect(ratio(token('muted'), '#0e0c12')).toBeGreaterThanOrEqual(7);
  });
  it('keep the candle out of UI: no page sheet paints text, a border or a button fill with it', () => {
    for (const f of ['index', 'menu', 'kitchen', 'cellar', 'course', 'house', 'rooms', 'private', 'reservations', 'visit']) {
      const sheet = readFileSync(`components/rebar-rutabaga/pages/rr-${f}.css`, 'utf8');
      for (const m of sheet.matchAll(/([a-z-]+):[^;{}]*var\(--rr-candle\)/g)) {
        expect(['background', 'fill', 'stroke'], `${f}: ${m[0]}`).toContain(m[1]);
      }
    }
  });
  it('keeps every page on the scheme: no page ground, no per-page face, no page-wide light ground', () => {
    const retired = /Gabarito|Josefin|Baskervville|Bitter|Barlow|Kode Mono|Bricolage|Anonymous Pro|Gilda|Noto Serif Display/;
    for (const f of ['house', 'rooms', 'private', 'reservations', 'visit']) {
      const sheet = readFileSync(`components/rebar-rutabaga/pages/rr-${f}.css`, 'utf8');
      // the rooms sheet is the one exception: Prussian inside the drawing's frame only
      if (f !== 'rooms') expect(sheet, `${f}: its own ground`).not.toMatch(/--p-bg:\s*#/);
      expect(sheet, `${f}: a retired face`).not.toMatch(retired);
    }
  });
});
