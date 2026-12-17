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
  // The chrome's own palette (nav strip, scrapbook menu, stamped footer): every text pair it sets at 4.5:1 or better,
  // and every control edge it draws (a lumpy patch against the strip or the ground) at 3:1 or better.
  it('hold the chrome palette pairs', () => {
    const c = (n: string) => token(`c-${n}`);
    for (const field of ['acid', 'lemon', 'cyan', 'candy', 'tang', 'lilac', 'hot']) {
      expect(ratio(c('ground'), c(field)), `aubergine on ${field}`).toBeGreaterThanOrEqual(4.5);
    }
    expect(ratio(c('white'), c('cobalt')), 'white on cobalt').toBeGreaterThanOrEqual(4.5);
    for (const ink of ['lemon', 'acid', 'cyan', 'candy']) expect(ratio(c(ink), c('ground')), `${ink} on aubergine`).toBeGreaterThanOrEqual(4.5);
    // the nav's patches against the acid strip, and the focus rings
    expect(ratio(c('cobalt'), c('acid')), 'reserve patch edge').toBeGreaterThanOrEqual(3);
    expect(ratio(c('ground'), c('acid')), 'menu patch edge, focus on the strip').toBeGreaterThanOrEqual(3);
    expect(ratio(c('lemon'), c('ground')), 'focus on aubergine').toBeGreaterThanOrEqual(3);
    expect(ratio(c('lemon'), c('cobalt')), 'focus on cobalt').toBeGreaterThanOrEqual(3);
  });
  // The maximalist redesign (owner, 2026-12-17; docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md)
  // retired the one-room scheme's two page rules: "keep the candle out of UI" and "no page ground, no per-page face".
  // Every page now has its own clashing palette and its own display faces. What replaces the face rule: each page's
  // faces are vendored, open-licensed (OFL, or Apache 2.0 for Syncopate and Smokum) and linked only by that page's route, so one page never downloads another's.
  it('gives each page its own vendored, open-licensed display faces, linked only by its route', () => {
    const pages: Record<string, string> = {
      index: 'index.tsx', menu: 'menu/index.tsx', course: 'menu/$course.tsx', house: 'house.tsx', kitchen: 'kitchen.tsx',
      rooms: 'rooms.tsx', cellar: 'cellar.tsx', visit: 'visit.tsx', reservations: 'reservations.tsx', private: 'private-dining.tsx',
    };
    for (const [key] of Object.entries(pages)) {
      const sheet = readFileSync(`app/fonts/rr-${key}.css`, 'utf8');
      for (const m of sheet.matchAll(/url\('vendor\/(@fontsource[^/]*\/[^/]+)\//g)) {
        expect(readFileSync(`app/fonts/vendor/${m[1]}/LICENSE`, 'utf8'), `${key}: ${m[1]}`).toMatch(/SIL OPEN FONT LICENSE|Apache License/i);
      }
    }
    for (const [key, route] of Object.entries(pages)) {
      for (const [other, otherRoute] of Object.entries(pages)) {
        if (other === key) continue;
        expect(readFileSync(`app/routes/rebar-rutabaga/${otherRoute}`, 'utf8'), `${otherRoute} links rr-${key}.css`).not.toContain(`rr-${key}.css?url`);
      }
      void route;
    }
  });
});
