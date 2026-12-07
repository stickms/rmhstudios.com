// @vitest-environment node
/**
 * Every page of the banquet site renders whole in server HTML: its text, its
 * links, its tables, with no motion attached (the pinned scenes and reveals are
 * added by effects, which do not run here), so a visit without scripts, or
 * before hydration, reads complete.
 */
import { createElement } from 'react';
import type { ComponentType } from 'react';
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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rebar-rutabaga' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), matchMedia: vi.fn() }, ScrollTrigger: {} }));
// The globe is a canvas: server HTML is the element only.
vi.mock('../MenuGlobe', () => ({ MenuGlobe: () => createElement('canvas', { role: 'img' }) }));

const text = (html: string) => html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&amp;/g, '&').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');

const { HomePage } = await import('../HomePage');
const { MenuPage } = await import('../MenuPage');
const { CoursePage } = await import('../CoursePage');
const { HousePage } = await import('../HousePage');
const { RoomsPage } = await import('../RoomsPage');
const { KitchenPage } = await import('../KitchenPage');
const { CellarPage } = await import('../CellarPage');
const { ReservationsPage } = await import('../ReservationsPage');
const { PrivateDiningPage } = await import('../PrivateDiningPage');
const { VisitPage } = await import('../VisitPage');
const { Footer, Nav } = await import('../shared');
const { RebarNotFoundPage } = await import('../StatusPage');
const { COURSE_IDS } = await import('@/lib/rebar-rutabaga/course-ids');

const render = (C: ComponentType) => renderToString(createElement(C));

describe('server HTML', () => {
  it('home: name, menu and booking links, every course page, the house figures', () => {
    const html = render(HomePage);
    const t = text(html);
    expect(t).toContain('Rebar & Rutabaga');
    expect(t).toContain('The hall bent steel for thirty-five years. Now it bends liquids.');
    expect(html).toContain('href="/rebar-rutabaga/menu"');
    expect(html).toContain('href="/rebar-rutabaga/reservations"');
    for (const id of COURSE_IDS) expect(html).toContain(`href="/rebar-rutabaga/menu/${id}"`);
    expect(t).toContain('Rutabaga Sphere, 400 Days');
    expect(t).toMatch(/SEK\s?1,450|1,450/);
  });

  it('menu: the bill of fare names all nine courses and the pairings', () => {
    const t = text(render(MenuPage));
    for (const name of ['Birch Sap Caviar', 'Oyster, Reverse-Spherified', 'Gravel', 'Cloudberry, Frozen Reverse']) expect(t).toContain(name);
    expect(t).toContain('Every course starts in the same bath.');
    expect(t).toContain('Wine pairing');
  });

  it('a course page has its name, specs, both pairings and its neighbours', () => {
    const html = renderToString(createElement(CoursePage, { id: 'rutabaga-400' }));
    const t = text(html);
    expect(t).toContain('Rutabaga Sphere, 400 Days');
    expect(t).toContain('Course 4 of nine');
    expect(t).toContain('38 mm');
    expect(t).toContain('62 °C');
    expect(t).toContain('Savagnin, Jura 2018');
    expect(t).toContain('Roasted rutabaga tea, salted');
    expect(html).toContain('href="/rebar-rutabaga/menu/oyster-reverse"');
    expect(html).toContain('href="/rebar-rutabaga/menu/cod-nitro"');
  });

  it('every course page renders', () => {
    for (const id of COURSE_IDS) expect(renderToString(createElement(CoursePage, { id }))).toContain('<h1');
  });

  it('rooms: the four rooms and the materials schedule as a table', () => {
    const html = render(RoomsPage);
    const t = text(html);
    for (const r of ['The weighbridge', 'The foundry hall', 'The bath', 'The pattern shop']) expect(t).toContain(r);
    expect(html).toContain('<table');
    expect(t).toContain('Crane rail');
  });

  it('house, kitchen, cellar, private dining and visit carry their substance', () => {
    expect(text(render(HousePage))).toContain('1998');
    const kitchen = text(render(KitchenPage));
    expect(kitchen).toContain('Reverse spherification');
    expect(kitchen).toContain('Nine cooks for twenty-two guests.');
    expect(kitchen).toContain('1100 km');
    const cellar = text(render(CellarPage));
    expect(cellar).toContain('Eight pours for nine courses.');
    expect(cellar).toContain('Sea buckthorn kombucha');
    expect(text(render(PrivateDiningPage))).toContain('The whole hall');
    expect(text(render(VisitPage))).toContain('Verkstadsgatan 4');
  });

  it('reservations: the form is in the HTML, with the house rules and the email for large parties', () => {
    const html = render(ReservationsPage);
    expect(html).toContain('<form');
    expect(html).toContain('type="email"');
    expect(html).toContain('mailto:bord@rebarochrutabaga.se');
    expect(text(html)).toContain('Allergies');
  });

  it('nav and footer link the whole site, and back to RMH Studios', () => {
    const nav = render(Nav);
    const footer = render(Footer);
    for (const to of ['menu', 'house', 'rooms', 'kitchen', 'cellar', 'private-dining', 'visit', 'reservations']) {
      expect(footer).toContain(`href="/rebar-rutabaga/${to}"`);
    }
    expect(nav).toContain('href="/rebar-rutabaga"');
    expect(footer).toContain('href="/"');
  });

  it('the not-found page stays in the house', () => {
    const html = render(RebarNotFoundPage);
    expect(text(html)).toContain('Not on tonight’s menu.');
    expect(html).toContain('href="/rebar-rutabaga/menu"');
  });

  it('nothing is hidden before scripts arm the motion', () => {
    for (const C of [HomePage, MenuPage, RoomsPage, KitchenPage]) {
      const html = render(C);
      expect(html).not.toContain('data-armed');
      expect(html).not.toMatch(/style="[^"]*opacity:\s*0[;"]/);
      expect(html).not.toMatch(/visibility:\s*hidden/);
    }
  });

  it('effects: each page keeps the effect sections readable in server HTML', () => {
    expect(text(render(HomePage))).toContain('Draw the candle across the hall.');
    expect(render(HomePage)).toContain('foundry.svg');
    const menu = render(MenuPage);
    expect(text(menu)).toContain('The nine, on a carousel.');
    expect(text(menu)).toContain('Turn it over for the bath.');
    const kitchen = text(render(KitchenPage));
    expect(kitchen).toContain('One: a liquid.');
    expect(kitchen).toContain('Three: a sphere.');
    expect(text(render(CellarPage))).toContain('Pick up a bottle.');
    expect(text(render(RoomsPage))).toContain('Fly through a night at the foundry.');
  });
});
