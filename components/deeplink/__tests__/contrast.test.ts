/**
 * The lapis scheme's contrast table, executable: every text pair of the first chunk's pages at 4.5:1 or better (large
 * text, foil numerals and non-text marks at 3:1), and the pigment table against the grounds it is allowed on. Also the
 * plate numerals and the retired faces. The ratios are the ones written beside the tokens in deeplink.css.
 */
import { readFileSync, readdirSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CORE, PIGMENTS, SERIES, plateNumeral } from '../palette';

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};
/** The brightest point of the lapis ground's second bloom, where text is also measured. */
const BLOOM = '#182c74';

describe('text on lapis', () => {
  it.each([
    ['text', CORE.text],
    ['text-soft', CORE.textSoft],
    ['gilt', CORE.gilt],
    ['gilt-hi', CORE.giltHi],
  ] as const)('%s reads on lapis-1, lapis-0 and the bloom', (_n, fg) => {
    for (const bg of [CORE.lapis1, CORE.lapis0, BLOOM]) expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });
  it('reads gilt and text-soft on the marbled band (lapis-2)', () => {
    expect(ratio(CORE.gilt, CORE.lapis2)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(CORE.textSoft, CORE.lapis2)).toBeGreaterThanOrEqual(4.5);
  });
  it('keeps the foil numerals and the hero above 3:1 at their darkest texel (large text)', () => {
    expect(ratio(CORE.foilDarkest, CORE.lapis1)).toBeGreaterThanOrEqual(3);
    expect(ratio(CORE.foilDarkest, BLOOM)).toBeGreaterThanOrEqual(3);
  });
  it('prints the gilt button label (lapis-0) on gilt', () => {
    expect(ratio(CORE.lapis0, CORE.gilt)).toBeGreaterThanOrEqual(4.5);
  });
});

describe('text on vellum', () => {
  it.each([
    ['ink', CORE.ink],
    ['ink-soft', CORE.inkSoft],
    ['gilt-ink', CORE.giltInk],
    ['carmine', CORE.carmine],
  ] as const)('%s reads on vellum and the tooth', (_n, fg) => {
    for (const bg of [CORE.vellum, CORE.vellumTooth]) expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });
  it('reads the glossary rose madder and the capitals of the gilt initial', () => {
    expect(ratio(PIGMENTS.roseMadder.vellum, CORE.vellum)).toBeGreaterThanOrEqual(4.5);
    expect(ratio(CORE.gilt, '#0b1640')).toBeGreaterThanOrEqual(4.5);
  });
});

describe('the pigment table', () => {
  it('reads every lapis variant on lapis-1, lapis-0 and the bloom', () => {
    for (const [id, p] of Object.entries(PIGMENTS)) {
      for (const bg of [CORE.lapis1, CORE.lapis0, BLOOM]) expect(ratio(p.lapis, bg), `${id} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('reads every vellum variant on vellum', () => {
    for (const [id, p] of Object.entries(PIGMENTS)) expect(ratio(p.vellum, CORE.vellum), id).toBeGreaterThanOrEqual(4.5);
  });
  it('keeps every series line at 3:1 on its ground', () => {
    const grounds = { vellum: CORE.vellum, buff: CORE.buff, lapis: CORE.lapis1, enamel: CORE.enamel } as const;
    for (const [g, s] of Object.entries(SERIES)) {
      for (const k of ['s1', 's2', 's3'] as const) expect(ratio(s[k], grounds[g as keyof typeof grounds]), `${g} ${k}`).toBeGreaterThanOrEqual(3);
    }
  });
});

describe('numerals', () => {
  it('sets Roman for most readers and the reader’s own digits for Arabic', () => {
    expect([1, 4, 8, 9].map((n) => plateNumeral(n))).toEqual(['I', 'IV', 'VIII', 'IX']);
    expect(plateNumeral(3, 'ar')).toBe('٣');
  });
});

describe('the retired faces', () => {
  it('leaves no page sheet naming a face the lapis thread retired', () => {
    const dir = new URL('../styles/', import.meta.url);
    const chunk = ['index', 'atlas', 'region', 'bibliography', 'glossary', 'charter', 'capabilities', 'capability', 'cosci', 'instrument', 'methods', 'ethics', 'open'];
    for (const f of readdirSync(dir)) {
      if (!chunk.some((c) => f === `${c}.css`)) continue;
      const css = readFileSync(new URL(f, dir), 'utf8');
      for (const face of ['DM Serif', 'Cardo', 'Old Standard', 'Bellefair', 'STIX', 'Brygada']) expect(css, `${f} ${face}`).not.toContain(face);
    }
  });
  it('sets small capitals with the face’s own features, never a fake', () => {
    const css = readFileSync(new URL('../deeplink.css', import.meta.url), 'utf8');
    expect(css).toContain('font-synthesis-small-caps: none');
    expect(css).not.toMatch(/font-variant:\s*small-caps/);
  });
});

describe('chunk B: the instruments and the folios', () => {
  it('reads oxblood on the brass patch, vellum and buff', () => {
    for (const bg of [CORE.brassDarkest, '#f1e6c8', '#e5d5aa']) expect(ratio(CORE.oxblood, bg)).toBeGreaterThanOrEqual(4.5);
  });
  it('keeps the ink and soft ink readable on buff', () => {
    expect(ratio(CORE.ink, '#e5d5aa')).toBeGreaterThanOrEqual(7);
  });
  it('reads the figure labels and the "Simulated data" stamp on every lapis ground they sit on (chunk B review 3)', () => {
    for (const bg of [CORE.lapis1, CORE.lapis2, '#050b24']) {
      expect(ratio(CORE.textSoft, bg), `figure label on ${bg}`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(PIGMENTS.vermilion.lapis, bg), `stamp on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
    // The vellum values stay on vellum and buff, where the leaf scope sets them.
    for (const bg of [CORE.vellum, CORE.buff]) expect(ratio(CORE.carmineInk, bg)).toBeGreaterThanOrEqual(4.5);
  });
  it('reads the focus ring and the Unsolved stamp: gilt-hi on lapis and enamel, ink on vellum, buff and brass', () => {
    for (const bg of [CORE.lapis1, CORE.lapis2, CORE.enamel]) expect(ratio(CORE.giltHi, bg)).toBeGreaterThanOrEqual(3);
    for (const bg of [CORE.vellum, CORE.buff, CORE.brassDarkest]) expect(ratio(CORE.ink, bg)).toBeGreaterThanOrEqual(3);
    expect(ratio('#b5370a', CORE.vellumHi)).toBeGreaterThanOrEqual(4.5);
    expect(ratio('#b5370a', CORE.vellum)).toBeGreaterThanOrEqual(4.5);
  });
  it('keeps the focus rule above the global one (a deeper selector than a:focus-visible)', () => {
    const css = readFileSync(new URL('../deeplink.css', import.meta.url), 'utf8');
    expect(css).toMatch(/\.dl-root :is\(a, button, input, select, textarea, summary[^)]*\):focus-visible/);
  });
  it('loads no page-only font file from the retired routes', () => {
    for (const r of ['capabilities/index', 'capabilities/$id', 'co-scientist', 'instrument', 'methods', 'ethics', 'open-problems']) {
      const src = readFileSync(new URL(`../../../app/routes/deeplink/${r}.tsx`, import.meta.url), 'utf8');
      expect(src, r).not.toContain('app/fonts/deeplink-');
    }
  });
});
