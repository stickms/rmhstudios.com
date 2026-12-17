// @vitest-environment node
/**
 * The maximalist house page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "House"): the
 * crane rail is a scrapbook of the decades. It keeps every dated load, the kept things, the hall wipe, the arrows and
 * the way out, and gains beside every date what else happened that year in Göteborg and in the world, a scrapbook
 * caption and a ticket stub on every load, and at least fifteen pictures from unrelated worlds.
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
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) => createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga/house' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#x27;/g, "'").replace(/&quot;/g, '"').replace(/\s+/g, ' ');
const { HousePage, SWING, swingStep, targetAngle, flutterAngle } = await import('../HousePage');
const html = renderToString(createElement(HousePage));
const page = text(html);

describe('the house page', () => {
  it('keeps every dated load, the kept things, the section and the way out', () => {
    for (const year of ['1963', '1971', '1998', '2019', '2021', '2023', '2025']) expect(page).toContain(year);
    expect(page).toContain('A foundry that kept its floor.');
    expect(page).toContain('hangs a ten-tonne crane on a rail 6.2 metres up');
    expect(page).toContain('The busiest year: cages for the estates going up north of the river, two shifts, sixty men.');
    expect(page).toContain('The last cage leaves on a Friday.');
    expect(page).toContain('a carpet somebody laid in 2004');
    expect(page).toContain('Opening night: nine courses, all of them spheres, for twenty-two people.');
    expect(page).toContain('The first star. The inspector’s only note was about the chairs.');
    expect(page).toContain('The second star. The chairs were not changed.');
    expect(page).toContain('Load 1 of 7');
    expect(page).toContain('Load 7 of 7');
    for (const s of ['The slab', 'The crane rail', 'The weighbridge', 'The templates', 'Nothing distressed, nothing pretending.']) expect(page).toContain(s);
    expect(page).toContain('Same roof. Different trade.');
    expect(page).toContain('Up to forty tonnes of steel a day.');
    expect(page).toContain('Cross the weighbridge. Nobody will read the number.');
    expect(page).toContain('40 tonnes a day, 1963 to 1998. Rail at 6.2 metres. 212 templates on the wall.');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
    expect(html).toContain('href="/rebar-rutabaga/rooms"');
    expect(html).toContain('type="range"');
    expect(html).toContain('aria-label="Back along the rail"');
    expect(html).toContain('aria-label="Forward along the rail"');
    for (const img of ['house-1963-800', 'house-1998-800', 'house-slab-800', 'house-hall-then-1200', 'house-hall-now-1200']) expect(html).toContain(img);
  });

  it('sets what else happened in Göteborg and the world beside every date', () => {
    expect(page).toContain('Götaverken opens its Arendal yard on Hisingen');
    expect(page).toContain('Valentina Tereshkova rides Vostok 6 into orbit');
    expect(page).toContain('Scandinavium opens for the city’s 350th birthday');
    expect(page).toContain('Mariner 9 goes into orbit round Mars');
    expect(page).toContain('just over 459,500 people');
    expect(page).toContain('the first module of the International Space Station');
    expect(page).toContain('Global Destination Sustainability Index');
    expect(page).toContain('the first picture of a black hole');
    expect(page).toContain('the King opens the new Hisingsbron');
    expect(page).toContain('the first powered flight on another planet');
    expect(page).toContain('a festival from 2 to 5 June');
    expect(page).toContain('Chandrayaan-3');
    expect(page).toContain('a record 1,920 teams');
    expect(page).toContain('Blue Ghost lands in Mare Crisium');
    expect((page.match(/Göteborg, \d{4}/g) ?? []).length).toBe(7);
  });

  it('gives every load a scrapbook caption and a ticket stub', () => {
    expect((html.match(/class="rph-stub[ "]/g) ?? []).length).toBe(11);
    expect((html.match(/<figcaption class="rph-cap/g) ?? []).length).toBeGreaterThanOrEqual(11);
    expect(page).toContain('Slab poured. Crane hung at 6.2 m. Safe load 10 t.');
    expect(page).toContain('Two stars. Chairs unchanged.');
    expect(page).toContain('212 patterns. One for every shape of bar.');
    expect(page).toContain('Zarya, the space station’s first module');
    expect(page).toContain('Kremlin Tower Clock, House of Fabergé');
  });

  it('pins at least fifteen pictures, every one sized', () => {
    const imgs = html.match(/<img [^>]+>/g) ?? [];
    const collage = new Set(imgs.map((i) => /collage\/house\/([a-z0-9-]+)-\d+\.webp/.exec(i)?.[1]).filter(Boolean));
    expect(collage.size).toBeGreaterThanOrEqual(15);
    for (const img of imgs) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
    }
  });

  it('hides nothing before scripts, and mirrors', () => {
    expect(html).not.toMatch(/\shidden(=|\s|>)/);
    expect(html).not.toMatch(/style="[^"]*(opacity:\s*0[;"]|visibility:\s*hidden)/);
    // the title is a ransom note, one torn slip per word, so read it as text
    const rtl = renderToString(createElement('div', { dir: 'rtl' }, createElement(HousePage)));
    expect(rtl.replace(/<[^>]*>/g, '').replace(/\s+/g, ' ')).toContain('A foundry that kept its floor.');
  });
});

describe('the plate', () => {
  it('swings on a spring that settles, and flutters within a degree and a half', () => {
    expect(targetAngle(1e6)).toBe(-SWING.maxDeg);
    let s = { a: 5, w: 0 };
    for (let i = 0; i < 600; i++) s = swingStep(s.a, s.w, 0, 1 / 60);
    expect(Math.abs(s.a)).toBeLessThan(0.01);
    for (let k = 0; k < 200; k++) {
      const f = flutterAngle(k * 0.37, k % 11, k % 3 === 0 ? 4000 : 0);
      expect(Math.abs(f)).toBeLessThanOrEqual(1.5);
    }
    expect(flutterAngle(1.2, 3, 0)).toBe(flutterAngle(1.2, 3, 0));
  });
});
