// @vitest-environment node
/**
 * The maximalist chrome (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Chrome"): the nav,
 * the menu overlay and the footer render whole in server HTML, keep every link and line they had, and carry the new
 * stamps (tonight, the closures, the grams of the nine spheres, the weather proverb with its source, the picture
 * credits of the page). The wipe's colours and the credits folder follow the destination page.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

let pathname = '/rebar-rutabaga';
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, ' ');
const { Footer, Nav } = await import('../Chrome');
const { menuSphereGrams, sphereGrams, sphereGramRange } = await import('@/lib/rebar-rutabaga/chrome-facts');
const { PAGE_GROUNDS, collageKeyFor, wipeInksFor, COURSE_WIPE, STATUS_WIPE } =
  await import('@/lib/rebar-rutabaga/pages');

// A Wednesday in March 2026 at 18:00 in Göteborg (17:00 UTC): the first seating is on.
const WED = new Date('2026-03-18T17:00:00Z');
// A Monday: shut.
const MON = new Date('2026-03-16T12:00:00Z');

describe('the footer', () => {
  const html = renderToString(createElement(Footer, { now: WED }));
  const t = text(html);

  it('keeps every line and link of the mill certificate', () => {
    for (const line of [
      'Verkstadsgatan 4, 417 07 Göteborg, Sverige',
      '17:15 · 20:30',
      'Wednesday to Saturday',
      '17:30 · 20:45',
      '22 covers each',
      '+46 31 18 14 63',
      'bord@rebarochrutabaga.se',
      'Bookings open on the first of each month at 09:00 CET, for the month after next.',
      'A kitchen by RMH Studios. Two stars. Nine spheres.',
      '← RMH Studios',
    ])
      expect(t).toContain(line);
    expect(html).toContain('href="tel:+4631181463"');
    expect(html).toContain('href="mailto:bord@rebarochrutabaga.se"');
    expect(html).toContain('href="/"');
    for (const p of PAGE_GROUNDS) expect(html).toContain(`href="${p.path}"`);
  });

  it('stamps tonight, computed from the date', () => {
    expect(t).toContain('The first seating is at the table.');
    const shut = text(renderToString(createElement(Footer, { now: MON })));
    expect(shut).toContain('Shut today.');
    expect(shut).toContain('Next doors Wednesday 18 March at 17:15.');
  });

  it('stamps the closures, the grams, the proverb with its source and the credits', () => {
    expect(t).toContain(
      'Shut all of July, the week of midsummer and 22 December to 7 January. Tuesdays belong to private dining.',
    );
    expect(t).toContain('90.1 g');
    expect(t).toContain('Regn på sjusovaredagen betyder regn i sju veckor framåt.');
    expect(html).toContain('href="https://sv.wikipedia.org/wiki/Sjusovaredagen"');
    expect(html).toContain('href="/rebar-rutabaga/collage/index/CREDITS.md"');
    expect(html).toContain('href="/rebar-rutabaga/collage/chrome/CREDITS.md"');
  });

  it('hides nothing before scripts, and mirrors', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*(opacity:\s*0[;"]|visibility:\s*hidden)/);
    const rtl = renderToString(createElement('div', { dir: 'rtl' }, createElement(Footer, { now: WED })));
    expect(rtl).toContain('Verkstadsgatan 4');
  });
});

describe('the nav and the scrapbook menu', () => {
  const html = renderToString(createElement(Nav));
  const t = text(html);

  it('keeps the brand, the reserve button and the menu toggle', () => {
    expect(html).toContain('href="/rebar-rutabaga"');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
    expect(html).toContain('aria-controls="rrx-menu"');
    expect(t).toContain('Reserve');
    expect(t).toContain('Menu');
  });

  it('lays every page out with its name, its line, a teaser and a cut-out picture', () => {
    for (const p of PAGE_GROUNDS) {
      expect(html).toContain(`href="${p.path}"`);
      expect(html).toMatch(new RegExp(`collage/chrome/${p.pic}-\\d+\\.webp`));
    }
    expect(t).toContain('Nine courses laid on a millimetre plate.');
    expect(t).toContain('Every sphere drawn at true size, with its price and its pairing.');
    expect(t).toContain('The way to the door, and whether it is open now.');
    for (const img of html.match(/<img [^>]+>/g) ?? []) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
    }
  });

  it('hides only the closed overlay before scripts', () => {
    expect(html.match(/\shidden(=|\s|>)/g) ?? []).toHaveLength(1);
    expect(html).toMatch(/id="rrx-menu"[^>]*hidden/);
    expect(html).not.toMatch(/style="[^"]*(opacity:\s*0[;"]|visibility:\s*hidden)/);
  });
});

describe('the chrome facts', () => {
  it('weighs one sphere of each course as water', () => {
    expect(sphereGrams(10)).toBeCloseTo(Math.PI / 6, 6);
    expect(sphereGrams(38)).toBeCloseTo(28.73, 2);
    expect(menuSphereGrams()).toBe(90.1);
    expect(sphereGramRange()).toEqual({ min: 0.004, max: 28.7 });
  });

  it('gives each destination its own wipe and credits folder', () => {
    expect(wipeInksFor('/rebar-rutabaga/menu/gravel')).toBe(COURSE_WIPE);
    expect(wipeInksFor('/rebar-rutabaga/nowhere')).toBe(STATUS_WIPE);
    expect(wipeInksFor('/rebar-rutabaga/cellar/')).toEqual(PAGE_GROUNDS.find((p) => p.key === 'cellar')!.wipe);
    expect(new Set(PAGE_GROUNDS.map((p) => p.wipe.join())).size).toBe(PAGE_GROUNDS.length);
    expect(collageKeyFor('/rebar-rutabaga')).toBe('index');
    expect(collageKeyFor('/rebar-rutabaga/menu/gravel')).toBe('course/gravel');
    expect(collageKeyFor('/rebar-rutabaga/private-dining')).toBe('private');
    expect(collageKeyFor('/rebar-rutabaga/visit')).toBe('visit');
    expect(collageKeyFor('/rebar-rutabaga/nowhere')).toBe('status');
    expect(collageKeyFor('/rebar-rutabaga/menu/no-such-course')).toBe('status');
  });

  it('keys the footer credits to the page it sits under', () => {
    pathname = '/rebar-rutabaga/menu/gravel';
    expect(renderToString(createElement(Footer, { now: WED }))).toContain(
      'href="/rebar-rutabaga/collage/course/gravel/CREDITS.md"',
    );
    pathname = '/rebar-rutabaga';
  });
});
