// @vitest-environment node
import { createElement, type ReactElement } from 'react';
import { readFileSync } from 'node:fs';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string; defaultValue_one?: string; defaultValue_other?: string }) => {
      // i18next picks the plural form from `count`: one for exactly 1, other for everything else (English)
      const plural = o && 'count' in o ? (o.count === 1 ? o.defaultValue_one : o.defaultValue_other) : undefined;
      return String(plural ?? o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? ''));
    },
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
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(text).toContain('Two houses');
    expect(html.match(/class="mh-door"/g)).toHaveLength(MODEL_SLUGS.length);
    for (const slug of MODEL_SLUGS) expect(html).toContain(`href="/rmh-cars/models/${slug}"`);
    expect(html).toContain('href="/rmh-cars/ride"');
    expectNothingHidden(html);
  });
  it('paints the name on a fascia and shows each body as a toned photograph in a door at true relative scale', () => {
    expect(html).toContain('mh-fascia-name');
    const doors = [...html.matchAll(/data-model="(\w+)" style="--dm:([\d.]+)/g)];
    expect(doors.map((m) => m[1])).toEqual([...MODEL_SLUGS]);
    const w = Object.fromEntries(doors.map((m) => [m[1], Number(m[2])]));
    // the helicopter (with its rotor) is far wider than the bicycle; no two doors are the same width
    expect(w.heli! / w.bike!).toBeGreaterThan(2);
    expect(new Set(Object.values(w)).size).toBe(MODEL_SLUGS.length);
    // behind each door is a found photograph (WebP only), not a drawn body
    const plates = [...html.matchAll(/<img[^>]*class="mh-door-plate"[^>]*src="([^"]+)"/g)].map((m) => m[1]);
    expect(plates).toEqual(MODEL_SLUGS.map((slug) => `/images/rmh-cars/door-${slug}.webp`));
    expect(html).not.toContain('data-livery');
    // each door carries its number and a pair of leaves; one primary action in the plinth
    expect(html.match(/mh-leaf mh-leaf-a/g)).toHaveLength(MODEL_SLUGS.length);
    expect(html.match(/class="mh-plinth"[\s\S]*?rmhc-cta/)).toBeTruthy();
  });
  it('states the live tariff', () => {
    expect(text).toContain('$2.50');
    expect(text).toContain('$1.20');
    expect(text).toContain('$0.22');
  });
});

describe('showroom', () => {
  const { html, text } = textOf(createElement(ShowroomPage));
  it('draws seven bodies on one sheet, each a link to its model', () => {
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(html.match(/class="ms-row"/g)).toHaveLength(MODEL_SLUGS.length);
    for (const slug of MODEL_SLUGS) expect(html).toContain(`href="/rmh-cars/models/${slug}"`);
    expect(text).toContain('Seven bodies, one hull, one scale');
    expectNothingHidden(html);
  });
  it('sorts by four measures and offers the overlay', () => {
    for (const axis of ['Length', 'Seats', 'Pickup', 'Fare']) expect(text).toContain(axis);
    expect(text).toContain('Overlay at one scale');
  });
  it('offers all seven doors on the turntable, one checked', () => {
    expect(html.match(/role="radio"/g)).toHaveLength(MODEL_SLUGS.length);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
  });
});

describe('model pages', () => {
  for (const slug of MODEL_SLUGS) {
    it(`${slug}: title, draught, three fares and neighbours in server HTML`, () => {
      const { html } = textOf(createElement(ModelPage, { slug }));
      expect(html.match(/<h1/g)).toHaveLength(1);
      expect(html).toContain('mp-draught');
      expect(html).toContain(`data-model="${slug}"`);
      expect(html).toMatch(/\d\.\d\d m/);
      expect(html.match(/<tbody>[\s\S]*?<\/tbody>/)?.[0].match(/<tr/g)).toHaveLength(3);
      expect(html).toMatch(/rel="prev"|href="\/rmh-cars\/models\/[a-z]+"/);
      expectNothingHidden(html);
    });
  }
  it('captions the bike poster with the print it shows, not the machine it stands for', () => {
    const { text } = textOf(createElement(ModelPage, { slug: 'bike' }));
    expect(text).toContain('a hobby horse');
    expect(text).toContain('Library of Congress');
    expect(text).not.toContain('Daumier');
  });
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
  it('the tariff meter opens on 8 km, 18 min in RMH-X: the app’s own $16.06', () => {
    const { html, text } = textOf(createElement(EditorialPage, { slug: 'fares' }));
    expect(html).toContain('aria-label="Fare $16.06"');
    expect(text).toContain('Fare $16.06');
    expect(text).toContain('$2.50');
    expect(text).toContain('$9.60');
    expect(text).toContain('$3.96');
    expect(text).not.toContain('Minimum applied');
    // every class on the board, three trips each
    expect(html.match(/<tbody>[\s\S]*?<\/tbody>/)?.[0].match(/<tr/g)).toHaveLength(MODEL_SLUGS.length);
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

describe('the pages that kept effects', () => {
  const effectSrc = (name: string) => readFileSync(new URL(`../${name}`, import.meta.url), 'utf8');

  it('each editorial page is its own scene, with the route linking its own faces', () => {
    expect(effectSrc('HeritagePage.tsx')).toContain('hr-road-wrap');
    expect(effectSrc('OwnershipPage.tsx')).toContain('data-pg="ownership"');
    expect(effectSrc('SafetyPage.tsx')).toContain('GANTRY_QUERY');
    expect(effectSrc('RidesharePage.tsx')).toContain('fareBreakdown');
    const route = readFileSync(new URL('../../../app/routes/rmh-cars/$page.tsx', import.meta.url), 'utf8');
    for (const f of ['heritage', 'ownership', 'safety', 'rideshare']) expect(route).toContain(`rmh-cars-${f}.css`);
  });

  it('ship every picture the redesigned pages load, from the same origin', () => {
    const files = ['ModelPage.tsx', 'ancestors.ts', 'pages/index.css'].map(effectSrc).join('\n');
    const refs = [...files.matchAll(/\/images\/rmh-cars\/[\w-]+\.webp/g)].map((m) => m[0]);
    expect(refs.length).toBeGreaterThanOrEqual(8);
    for (const ref of refs) expect(() => readFileSync(new URL(`../../../public${ref}`, import.meta.url))).not.toThrow();
  });

  it('every ancestor picture is recorded in CREDITS.md', () => {
    const credits = readFileSync(new URL('../../../public/images/rmh-cars/CREDITS.md', import.meta.url), 'utf8');
    for (const slug of MODEL_SLUGS) expect(credits).toContain(`ancestor-${slug}`);
    expect(credits).toContain('brick-wall');
  });
});

describe('plurals and the cockpit', () => {
  it('never prints "1 seats": a one-seat class reads "1 seat"', () => {
    expect(textOf(createElement(ShowroomPage)).text).not.toMatch(/\b1 seats\b/);
    const rank = textOf(createElement(EditorialPage, { slug: 'rideshare' })).text;
    expect(rank).toMatch(/\b1 seat\b/);
    for (const slug of ['rideshare', 'ownership', 'safety'] as const) {
      expect(textOf(createElement(EditorialPage, { slug })).text).not.toMatch(/\b1 seats\b/);
    }
  });
  it('the ride app sets the fare in the DM Mono figure and the drive app lights its lamps by shape and word', () => {
    const src = (f: string) => readFileSync(new URL(`../../${f}`, import.meta.url), 'utf8');
    expect(src('rideshare/FareFigure.tsx')).toContain('rd-figure');
    expect(src('rideshare/RideClassPicker.tsx')).toContain("aria-pressed={selected}");
    const drive = src('rmh-cars/DrivePage.tsx');
    expect(drive).toContain('data-shape={shape}');
    for (const shape of ["'ring'", "'disc'", "'square'"]) expect(drive).toContain(shape);
    expect(drive).toContain('<output');
    expect(src('rideshare/Odometer.tsx')).toContain('rd-sr');
  });
  it('each app route links only its own faces', () => {
    const route = (f: string) => readFileSync(new URL(`../../../app/routes/rmh-cars/${f}`, import.meta.url), 'utf8');
    expect(route('ride.tsx')).toContain('rmh-cars-ride.css');
    expect(route('ride.tsx')).not.toContain('b612');
    expect(route('drive.tsx')).toContain('rmh-cars-drive.css');
    expect(route('drive.tsx')).toContain('b612-mono-latin-700');
  });
});

describe('the drive odometer', () => {
  it('boxes only digits: the currency sign and the point stand unboxed beside the wheels', async () => {
    const { Odometer } = await import('@/components/rideshare/Odometer');
    const html = renderToString(createElement(Odometer, { cents: 548140 }));
    expect(html.match(/class="dv-wheel"/g)).toHaveLength(3);
    expect(html).toMatch(/class="dv-sep" data-kind="sign">\$</);
    expect(html).toMatch(/class="dv-sep" data-kind="point">\.</);
  });
});

describe('the cab rank and the gantry', () => {
  it('paints each bay with its class fare from the same tariff the ride page uses', async () => {
    const { fareBreakdown, formatUsd } = await import('@/lib/rideshare/geo');
    const { html } = textOf(createElement(EditorialPage, { slug: 'rideshare' }));
    expect((html.match(/rk-bay-fare/g) ?? []).length).toBe(7);
    const x = formatUsd(fareBreakdown(8000, Math.round((8 / 30) * 3600), 'RMH_X').totalCents);
    expect(html).toContain(x);
    expect(html).toContain('name="rk-bay"');
  });

  it('serves the safety signs whole, with the report window read from the code', async () => {
    const { RIDE_REPORT_WINDOW_DAYS } = await import('@/lib/rideshare/report-window');
    const { text } = textOf(createElement(EditorialPage, { slug: 'safety' }));
    expect(text).toContain(`for ${RIDE_REPORT_WINDOW_DAYS} days after`);
    for (const h of ['Every driver is reviewed', 'You can see who is coming', 'Reports, ratings and blocks', 'Saved places stay yours']) {
      expect(text).toContain(h);
    }
  });
});
