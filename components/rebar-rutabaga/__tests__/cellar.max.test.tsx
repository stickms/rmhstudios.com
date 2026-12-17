// @vitest-environment node
/**
 * The maximalist cellar (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Cellar"): a descent
 * from the hall's slab through Göteborg's clay to the old oil store 3.2 m down, crossed with fossils, caves, mines and
 * Haeckel's deep sea. It keeps the section read downwards with every section printing its depth, the gauge (added by
 * script), the pairings as racks (every course's wine and juice, both prices) and one mark per bottle. It gains a layer
 * of ground and a true fact at each depth, a grape, a soil and a note per rack, and the bottles counted by region.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/cellar' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');

const page = await import('../CellarPage');
const { CellarPage } = page;
const strata = await import('@/lib/rebar-rutabaga/cellar-strata');
const { COURSES } = await import('@/lib/rebar-rutabaga/menu');
const { ratio } = await import('../menu-palette');

const html = renderToString(createElement(CellarPage));
const t = text(html);

describe('the maximalist cellar keeps everything', () => {
  it('keeps the descent, the slab, the vault and the closing', () => {
    for (const s of [
      'Three metres down, where it stays eleven degrees.',
      'Two pairings, poured course by course',
      'The hall’s slab',
      'A stone vault, not ours.',
      'The first glass is birch sap, and it is on the house.',
      'Take a table',
    ]) {
      expect(t).toContain(s);
    }
    expect(html).toContain('cellar-vault-1600.webp');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
  });

  it('prints its own depth and temperature in every section', () => {
    for (const s of ['0.0 m · 19 °C', '0.4 m · 18 °C', '2.4 m · 13 °C', '3.2 m · 11 °C']) expect(t).toContain(s);
  });

  it('keeps the racks: every course, its wine and its juice, and both prices', () => {
    expect(t).toContain('Eight pours for nine courses.');
    expect(t).toContain('The birch caviar is served with nothing');
    expect(html).toContain('<table');
    expect(t).toMatch(/Wine pairing SEK\s?950 a guest; juice pairing SEK\s?650/);
    for (const c of COURSES) expect(html).toContain(`href="/rebar-rutabaga/menu/${c.id}"`);
    for (const s of [
      'None. It would be in the way.',
      'Riesling',
      'Mosel 2021',
      'Savagnin',
      'Jura 2018',
      'Sea buckthorn kombucha',
      'Kaffeverket',
      'Cold birch sap, unreduced',
      'Roasted rutabaga tea, salted',
      'Cold-brewed coffee, Kaffeverket',
    ]) {
      expect(t).toContain(s);
    }
  });

  it('keeps the oil store, its facts and one mark per bottle', () => {
    for (const s of [
      'The foundry’s oil store.',
      'It took four months to get the smell out.',
      'Non-drinkers are not an afterthought',
      'Bottles',
      '1,400',
      '11 °C',
      '3.2 m',
      'Twelve, changed weekly',
      'one bottle per table',
    ]) {
      expect(t).toContain(s);
    }
    expect(t).toMatch(/SEK\s?450, one bottle per table/);
    const field = html.match(/<svg[^>]*class="rc-bottles-svg"[\s\S]*?<\/svg>/)![0];
    expect(field.match(/M/g)).toHaveLength(1400);
  });

  it('leaves the gauge to script, and keeps the reading exported', () => {
    expect(html).not.toContain('data-live');
    expect(page.STORE_DEPTH_M).toBe(3.2);
    expect(page.HALL_TEMP_C).toBe(19);
    expect(page.STORE_TEMP_C).toBe(11);
    expect(page.readingAt(1)).toEqual({ depth: 3.2, temp: 11 });
  });
});

describe('what the cellar gains', () => {
  it('names a layer of ground with a true fact at each depth', () => {
    for (const s of [
      'Concrete and fill',
      'Stora Hamnkanalen',
      'The weathered top of the clay',
      'Grey glacial clay',
      'between 16,000 and 14,500 years ago',
      '50 to 100 metres thick',
      'The water table',
      'wooden piles',
      'Quick clay',
      'south of Tuve church',
      'Gneiss and granite',
      'Göta älv zone',
    ]) {
      expect(t).toContain(s);
    }
    expect(html.match(/data-stratum=/g)!.length).toBeGreaterThanOrEqual(6);
  });

  it('gives every rack a grape, a soil, a fruit and a note, and its own depth', () => {
    expect(html.match(/data-rack=/g)).toHaveLength(COURSES.length);
    for (const s of ['Blue Devonian slate', 'Grey Jura marl', 'Kimmeridgian limestone', 'Granite', 'Heavy loam and clay of Mittelburgenland', 'Hippophae rhamnoides']) {
      expect(t).toContain(s);
    }
    for (let i = 0; i < COURSES.length; i++) {
      const d = strata.rackDepth(i);
      expect(t).toContain(`${d.toFixed(1)} m · ${strata.tempAtDepth(d)} °C`);
    }
  });

  it('counts the bottles by region, summing to 1,400', () => {
    expect(t).toContain('The 1,400, by region');
    for (const r of strata.BOTTLE_REGIONS) expect(html).toContain(`data-region="${r.id}"`);
    for (const s of ['Mosel', 'The Loire', 'Northern Rhône', 'Everywhere else']) expect(t).toContain(s);
    expect(strata.BOTTLE_REGIONS.reduce((s, r) => s + r.n, 0)).toBe(1400);
  });

  it('captions its pictures and sizes every one', () => {
    for (const s of ['Kunstformen der Natur', 'trilobite', 'Mammoth Cave', 'Gulf of Bothnia', 'anglerfish']) expect(t).toContain(s);
    const imgs = html.match(/<img [^>]*>/g)!;
    // the second pass: three layers of picture, at least 60 distinct ones on the page
    expect(imgs.length).toBeGreaterThanOrEqual(60);
    expect(new Set(imgs.map((i) => i.match(/src="([^"]+)"/)![1])).size).toBeGreaterThanOrEqual(60);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
    }
  });

  it('sets its text in many treatments', () => {
    expect(html).toContain('<textPath'); // words on a wobbling path
    expect(html).toContain('rc-ticker'); // a ticker of the layers
    expect(html).toContain('rc-balloon'); // speech and thought balloons
    expect(html).toContain('rc-tag'); // the prices on a luggage tag
    expect(html).toContain('rc-card'); // the facts on an index card
    expect(html).toContain('rc-flow'); // text round a cut-out
    expect(html).toContain('rc-note-arrow'); // margin notes with arrows
    expect(html.match(/class="rp-body rc-frag/g)!.length).toBeGreaterThanOrEqual(3); // a column in fragments
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toContain('data-armed');
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside a right-to-left page', () => {
    const rtl = text(renderToString(createElement('div', { dir: 'rtl' }, createElement(CellarPage))));
    expect(rtl).toContain('Eight pours for nine courses.');
    expect(rtl).toContain('Grey glacial clay');
  });

  it('holds 4.5:1 for every text pair on its palette', () => {
    for (const [fg, bg] of strata.CELLAR_PAIRS) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
  });
});
