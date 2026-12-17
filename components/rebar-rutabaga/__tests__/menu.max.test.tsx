// @vitest-environment node
/**
 * The maximalist menu (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Menu"): a seed catalogue
 * meets a chemistry lab and a mineral cabinet. It keeps the calibration plate, the ledger, the three bath drawings and
 * the prices with pairings, and gains a specimen label per course (binomials, a true "the size of…", the bath as
 * chemistry), a margin glossary and the picture captions. Everything is in server HTML, nothing hidden before scripts.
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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/menu' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#x27;/g, "'").replace(/&quot;/g, '"').replace(/\s+/g, ' ');

const { MenuPage } = await import('../MenuPage');
const { COURSE_IDS } = await import('@/lib/rebar-rutabaga/course-ids');
const { COURSES } = await import('@/lib/rebar-rutabaga/menu');
const { MENU_PALETTE, ratio, shade } = await import('../menu-palette');

const html = renderToString(createElement(MenuPage));
const t = text(html);

describe('the maximalist menu', () => {
  it('keeps the bill of fare, the plate, the bath and the prices', () => {
    for (const name of ['Birch Sap Caviar', 'Oyster, Reverse-Spherified', 'Gravel', 'Cloudberry, Frozen Reverse', 'Rutabaga Sphere, 400 Days']) {
      expect(t).toContain(name);
    }
    expect(t).toContain('Nine courses. All of them spheres.');
    expect(t).toContain('Every course starts in the same bath.');
    for (const s of ['Bind', 'Drop', 'Hold', 'Wine pairing', 'Juice pairing', 'What it costs', 'Take a table', 'The pairings', '2 h 50 min', 'Four times a year']) {
      expect(t).toContain(s);
    }
    expect(t).toMatch(/1,450/);
    expect(t).toMatch(/950/);
    expect(t).toMatch(/650/);
    for (const id of COURSE_IDS) expect(html).toContain(`href="/rebar-rutabaga/menu/${id}"`);
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
    expect(html).toContain('href="/rebar-rutabaga/cellar"');
    expect(html).toContain('type="range"');
    expect(html).toContain('<table');
    for (const s of ['Running order', 'Diameter', 'Temperature', 'The one on the sign', 'Savagnin, Jura 2018', 'Course three has been in the bath since you parked.']) {
      expect(t).toContain(s);
    }
    // the vernier opens at 26 mm and names the course within a millimetre
    expect(t).toContain('26 mm: Rye Air, Cultured Butter Gel (26 mm)');
  });

  it('pins a specimen label to every course', () => {
    for (const s of [
      'Betula pendula',
      'Ostrea edulis',
      'Brassica napus var. napobrassica',
      'Gadus morhua',
      'Rubus chamaemorus',
      'Rangifer tarandus',
      'Vaccinium vitis-idaea',
      'Theobroma cacao',
      'Secale cereale',
      'A two-euro coin, 25.75 mm across.',
      'A British two-pound coin, 28.4 mm across.',
      'An airsoft pellet, 6 mm.',
      'Liquid nitrogen boils at −195.8 °C',
    ]) {
      expect(t).toContain(s);
    }
    expect(html.match(/data-specimen=/g)).toHaveLength(COURSES.length);
  });

  it('carries the margin glossary and the picture captions', () => {
    for (const s of ['Egg-box model', 'Leidenfrost effect', 'E. C. C. Stanford in 1881', 'Kelco found in 1978', 'Maule’s seed catalogue, Philadelphia, 1898', 'Ernst Haeckel, Spumellaria']) {
      expect(t).toContain(s);
    }
    expect(html.match(/<img /g)!.length).toBeGreaterThanOrEqual(15);
    for (const img of html.match(/<img [^>]*>/g)!) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
      expect(img).toMatch(/\.webp/);
    }
  });

  it('hides nothing before scripts', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
    expect(html).not.toMatch(/visibility:\s*hidden/);
  });

  it('renders inside a right-to-left page', () => {
    const rtl = renderToString(createElement('div', { dir: 'rtl' }, createElement(MenuPage)));
    expect(text(rtl)).toContain('Every course starts in the same bath.');
  });

  it('holds 4.5:1 for every text pair on its palette', () => {
    for (const [fg, bg] of MENU_PALETTE.pairs) expect(ratio(fg, bg), `${fg} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    // the papered fields, at the darkest pixel of their scans
    for (const [fg, bg] of MENU_PALETTE.papered) {
      expect(ratio(fg, shade(bg, MENU_PALETTE.paperFloor)), `${fg} on ${bg} under paper`).toBeGreaterThanOrEqual(4.5);
    }
    expect(Object.keys(MENU_PALETTE.colours).length).toBeGreaterThanOrEqual(16);
  });
});
