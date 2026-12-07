// @vitest-environment node
import { createElement, type ReactElement } from 'react';
import { readFileSync } from 'node:fs';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      String(o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  Outlet: () => null,
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-cars' } }),
  useRouter: () => ({ invalidate: vi.fn() }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), matchMedia: vi.fn() }, ScrollTrigger: {} }));

const { HomePage } = await import('../HomePage');
const { ShowroomPage } = await import('../ShowroomPage');
const { ModelPage } = await import('../ModelPage');
const { EditorialPage } = await import('../EditorialPage');
const { MODEL_SLUGS, PAGE_SLUGS } = await import('@/lib/rmh-cars/site');

function textOf(el: ReactElement): { html: string; text: string } {
  const html = renderToString(el);
  const text = html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');
  return { html, text };
}

/** Server HTML must be readable as it arrives: nothing hidden for an animation to reveal. */
function expectNothingHidden(html: string) {
  expect(html).not.toMatch(/opacity:\s*0[;"]/);
  expect(html).not.toMatch(/visibility:\s*hidden/);
  expect(html).not.toContain('is-pinned');
}

describe('home', () => {
  const { html, text } = textOf(createElement(HomePage));
  it('server-renders its words and links every model', () => {
    expect(html).toContain('<h1');
    expect(text).toContain('Two houses');
    for (const slug of MODEL_SLUGS) expect(html).toContain(`href="/rmh-cars/models/${slug}"`);
    expect(html).toContain('href="/rmh-cars/ride"');
    expectNothingHidden(html);
  });
  it('states the live tariff', () => {
    expect(text).toContain('$2.50');
    expect(text).toContain('$1.20');
    expect(text).toContain('$0.22');
  });
});

describe('showroom', () => {
  const { html } = textOf(createElement(ShowroomPage));
  it('offers all seven doors, one checked', () => {
    expect(html.match(/role="radio"/g)).toHaveLength(MODEL_SLUGS.length);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
    expectNothingHidden(html);
  });
});

describe('model pages', () => {
  for (const slug of MODEL_SLUGS) {
    it(`${slug}: title, draught, three fares and neighbours in server HTML`, () => {
      const { html } = textOf(createElement(ModelPage, { slug }));
      expect(html.match(/<h1/g)).toHaveLength(1);
      expect(html).toContain('rmhc-draught');
      expect(html).toMatch(/\d\.\d\d m/);
      expect(html.match(/<tbody>[\s\S]*?<\/tbody>/)?.[0].match(/<tr/g)).toHaveLength(3);
      expect(html).toMatch(/rel="prev"|href="\/rmh-cars\/models\/[a-z]+"/);
      expectNothingHidden(html);
    });
  }
  it('labels the helicopter by its own measures', () => {
    const { text } = textOf(createElement(ModelPage, { slug: 'heli' }));
    expect(text).toContain('Height to the rotor hub');
    expect(text).toContain('Rotor diameter');
    expect(text).not.toContain('Wheel diameter');
  });
});

describe('editorial pages', () => {
  for (const slug of PAGE_SLUGS) {
    it(`${slug}: one h1 and readable sections`, () => {
      const { html } = textOf(createElement(EditorialPage, { slug }));
      expect(html.match(/<h1/g)).toHaveLength(1);
      expect(html.length).toBeGreaterThan(2000);
      expectNothingHidden(html);
    });
  }
  it('the tariff page works the payout from the live rates', () => {
    const { text } = textOf(createElement(EditorialPage, { slug: 'fares' }));
    expect(text).toContain('$17.80');
  });
  it('the safety page reads the report window from its constant', () => {
    const { text } = textOf(createElement(EditorialPage, { slug: 'safety' }));
    expect(text).toContain('30 days');
  });
});

describe('the rideshare apps', () => {
  const src = (f: string) => readFileSync(new URL(`../${f}`, import.meta.url), 'utf8');
  it('send signed-out visitors back to the new addresses', () => {
    expect(src('RidePage.tsx')).toContain('callbackURL="/rmh-cars/ride"');
    expect(src('DrivePage.tsx')).toContain('callbackURL="/rmh-cars/drive"');
  });
  it('keep every rideshare call they made before the move', () => {
    const ride = src('RidePage.tsx');
    for (const api of ['listRidesApi', 'listSavedPlacesApi', 'createRideApi', 'rideActionApi']) expect(ride).toContain(api);
    for (const c of ['<RideMap', '<ActiveRidePanel', '<SavedPlaces', '<FareBreakdown', '<ReportTripButton']) expect(ride).toContain(c);
    const drive = src('DrivePage.tsx');
    for (const api of ['getDriverApi', 'applyToDriveApi', 'setDriverOnlineApi', 'listRidesApi', 'rideActionApi']) expect(drive).toContain(api);
    for (const c of ['<DriverEarnings', '<ActiveRidePanel']) expect(drive).toContain(c);
  });
  it('remount a model page per slug, so its pinned scenes are rebuilt', () => {
    const route = readFileSync(new URL('../../../app/routes/rmh-cars/models/$model.tsx', import.meta.url), 'utf8');
    expect(route).toMatch(/<ModelPage key=\{model\}/);
  });
});

describe('the ten effects', () => {
  const effectSrc = (name: string) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8');
  const home = textOf(createElement(HomePage));
  const showroom = textOf(createElement(ShowroomPage));
  const model = textOf(createElement(ModelPage, { slug: 'x' }));

  it('leave their copy in server HTML, readable without scripts', () => {
    expect(home.text).toContain('Every body begins as a line');
    expect(home.html).toContain('data-vfx="liquid"');
    expect(home.html).toContain('data-vfx="tunnel"');
    expect(showroom.text).toContain('Turn the ring');
    expect(showroom.text).toContain('Brass to handle');
    expect(showroom.html).toContain('/images/rmh-cars/body-x.webp');
    expect(model.text).toContain('Turn it over');
    expect(model.html).toContain('data-vfx="clip"');
    for (const { html } of [home, showroom, model]) expectNothingHidden(html);
  });

  it('are wired where the plan puts them', () => {
    expect(effectSrc('HeritagePage.tsx')).toContain('<CoachHouseHalls');
    expect(effectSrc('HeritagePage.tsx')).toContain('<Genie');
    expect(effectSrc('OwnershipPage.tsx')).toContain('<AgenticBuild');
    expect(effectSrc('OwnershipPage.tsx')).toContain('data-fx-build');
  });

  it('ship the pictures the WebGL effects load, from the same origin', () => {
    const fx = effectSrc('fx/effects.tsx');
    for (const m of fx.matchAll(/\/images\/rmh-cars\/[\w-]+\.jpg/g)) {
      expect(() => readFileSync(new URL(`../../../public${m[0]}`, import.meta.url))).not.toThrow();
    }
  });
});
