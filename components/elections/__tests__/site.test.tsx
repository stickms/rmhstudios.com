// @vitest-environment node
/**
 * RMH Elections microsite: every page renders complete, readable server HTML
 * (motion is added on top client-side), the overview links every sub-page, the
 * methodology states the figures the code uses, and the hemicycle draws exactly
 * the chamber's seats in party order.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { CopyFallbackProvider } from '@/components/ui/copy-fallback';
import { describe, expect, it, vi } from 'vitest';
import { cycleForYear } from '@/lib/elections/calendar';
import { ELECTION_SECTIONS } from '@/lib/elections/site';
import type { ChamberControl } from '@/lib/elections/types';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown>) => {
      const d = (o?.defaultValue as string | undefined) ?? _k;
      return d.replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? ''));
    },
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    children,
    className,
    hash,
  }: {
    to: string;
    params?: Record<string, string>;
    children?: unknown;
    className?: string;
    hash?: string;
  }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') + (hash ? `#${hash}` : ''), className },
      children as never,
    ),
  useNavigate: () => () => undefined,
  useSearch: () => ({}),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/elections' } }),
  useLoaderData: () => ({}),
  Outlet: () => null,
}));
vi.mock('@/hooks/useRiskSurfacesHidden', () => ({ useRiskSurfacesHidden: () => false }));

const cycle = cycleForYear(2026);
const fake = {
  cycle,
  param: '2026',
  isGeneral: true,
  options: [cycle],
  data: undefined,
  snapshot: undefined,
  isError: false,
  isFetching: false,
  dataUpdatedAt: 0,
  refetch: () => undefined,
  phase: 'archive',
  live: false,
  hasData: false,
  offices: cycle.offices,
  facts: null,
  bullets: [],
  events: [],
  eventsStatus: 'offline',
  now: null,
  baseline: {},
  leans: { senate: null, house: null },
  alertPrefs: { states: [], calls: true, flips: true, closings: false },
  setAlertPrefs: () => undefined,
  wireState: null,
  setWireState: () => undefined,
  room: null,
  openRoom: () => undefined,
  closeRoom: () => undefined,
  setCycle: () => undefined,
  openState: () => undefined,
  share: async () => undefined,
  headline: null,
};
vi.mock('../site/context', () => ({
  useElectionsLive: () => fake,
  useElectionsLiveMaybe: () => fake,
}));

const { OverviewPage } = await import('../site/OverviewPage');
const { MethodologyPage } = await import('../site/MethodologyPage');
const { Hemicycle } = await import('../site/Chamber');
const { ElectionsNotFoundPage } = await import('../site/StatusPage');
const { BallotPage } = await import('../site/BallotPage');
const { ForecastPage } = await import('../site/ForecastPage');
const { LeaguesPage } = await import('../site/LeaguesPage');
const { NewswirePage } = await import('../site/NewswirePage');
const { WatchPage } = await import('../site/WatchPage');
const { eventTag } = await import('../NightTimeline');

describe('overview (server HTML)', () => {
  const html = renderToString(createElement(OverviewPage));

  it('renders the board header and the chambers heading before any data', () => {
    expect(html).toContain('class="ov-title"');
    expect(html).toContain('2026');
    expect(html).toContain('The chambers');
    expect(html).toContain('data-page="overview"');
  });

  it('links every sub-page from the rooms directory', () => {
    for (const s of ELECTION_SECTIONS) expect(html).toContain(`href="/elections/${s}"`);
  });

  it('lists the nine pages as a numbered index, with no decorative fx images', () => {
    expect(html).toContain('ov-index');
    expect(html).not.toContain('/elections/fx/');
    expect(html).not.toContain('data-vfx');
  });

  it('sets no motion start state in server HTML (nothing hidden before hydration)', () => {
    expect(html).not.toMatch(/visibility:\s*hidden|opacity:\s*0/);
  });
});

describe('methodology (server HTML)', () => {
  const html = renderToString(createElement(MethodologyPage));

  it('walks the five links of the chain of custody, all readable', () => {
    for (const title of ['The results feed', 'Our server', 'The cross-check', 'Events', 'Your screen']) {
      expect(html).toContain(title);
    }
  });

  it('prints every custody line and the numbered clauses, with the string drawn (no motion start state)', () => {
    for (const part of ['Counts agree within 1.5 points per candidate', 'What a call means', 'Swing, ratings and the chambers', 'Limits, plainly'])
      expect(html).toContain(part);
    expect(html).toContain('mt-tag__twine');
    expect(html.match(/class="mt-stamp"/g)).toHaveLength(5);
    expect(html).toContain('Take the data');
    expect(html).not.toContain('data-vfx');
    expect(html).not.toMatch(/stroke-dashoffset|visibility:\s*hidden|opacity:\s*0/);
  });

  it('quotes the code’s own figures', () => {
    expect(html).toContain('20 seconds');
    expect(html).toContain('5 minutes');
    expect(html).toContain('1.5 points');
    expect(html).toContain('90 seconds');
  });

  it('offers the CSV and JSON downloads for the open election', () => {
    expect(html).toContain('/api/elections/races.csv?cycle=2026');
    expect(html).toContain('/api/elections/public?cycle=2026');
  });
});

describe('not found inside the microsite', () => {
  it('offers the way back to every page', () => {
    const html = renderToString(createElement(ElectionsNotFoundPage));
    expect(html).toContain('No such precinct.');
    expect(html).toContain('data-page="status"');
    expect(html).toContain('Spoiled');
    for (const s of ELECTION_SECTIONS) expect(html).toContain(`href="/elections/${s}"`);
  });
});

describe('Hemicycle', () => {
  const senate: ChamberControl = {
    office: 'senate',
    total: 100,
    seatsUp: 35,
    seats: { DEM: 47, GOP: 50, OTH: 2 },
    notUp: { DEM: 30, GOP: 33, OTH: 2 },
    before: { DEM: 47, GOP: 53, OTH: 0 },
    toWin: 51,
    racesCalled: 34,
    flips: { DEM: 0, GOP: 3, OTH: 0 },
    controlledBy: null,
    derived: false,
  };

  it('draws one seat per member, dealt by party from the live tally', () => {
    const html = renderToString(createElement(Hemicycle, { c: senate, live: true, races: [] }));
    expect(html.match(/class="el-seat /g)).toHaveLength(100);
    expect(html.match(/el-seat--DEM/g)).toHaveLength(47);
    expect(html.match(/el-seat--GOP/g)).toHaveLength(50);
    expect(html.match(/el-seat--OTH/g)).toHaveLength(2);
    expect(html.match(/el-seat--open/g)).toHaveLength(1);
    expect(html).toContain('Seats held or won');
  });

  it('shows current control before any votes are counted', () => {
    const html = renderToString(createElement(Hemicycle, { c: senate, live: false, races: [] }));
    expect(html.match(/el-seat--GOP/g)).toHaveLength(53);
    expect(html).toContain('Current control');
  });
});

describe('page identities (server HTML)', () => {
  const page = (C: () => unknown) =>
    renderToString(
      createElement(
        QueryClientProvider,
        { client: new QueryClient({ defaultOptions: { queries: { retry: false } } }) },
        createElement(CopyFallbackProvider, null, createElement(C as never)),
      ),
    );

  it('ballot is a printed sheet with a worked sample and both columns', () => {
    const html = page(BallotPage);
    expect(html).toContain('data-page="ballot"');
    expect(html).toContain('Ballot measures');
    expect(html).toContain('Reading a measure');
    expect(html).toContain('bo-cols');
  });

  it('forecast keeps the predictor, the honest portrait caption and the Call-a-state control', () => {
    const html = page(ForecastPage);
    expect(html).toContain('data-page="forecast"');
    expect(html).toContain('Call it');
    expect(html).toContain('/elections/briefer-3.webp');
    expect(html).toContain('John Kiriakou');
    expect(html).toContain('Named with his agreement');
    expect(html).toContain('generated automatically');
  });

  it('forecast with a snapshot of no races shows the ghost painter, not the loading hatch', () => {
    const html = page(ForecastPage);
    expect(html).toContain('el-skel');
    (fake as { snapshot: unknown }).snapshot = { races: [], chambers: {} };
    const empty = page(ForecastPage);
    (fake as { snapshot: unknown }).snapshot = undefined;
    expect(empty).toContain('fc-ghost');
    expect(empty).toContain('The map opens when the candidates are set');
    expect(empty).not.toContain('el-skel');
  });

  it('leagues prints a labelled specimen table and the marquee coupon with a way to the painter', () => {
    const html = page(LeaguesPage);
    expect(html).toContain('data-page="leagues"');
    expect(html).toContain('Who called it best');
    expect(html).not.toContain('flap');
    expect(html).toContain('How your table will look');
    expect(html).toContain('lg-table--specimen');
    expect(html).toContain('Paint your map first');
    expect(html).toContain('href="/elections/forecast"');
  });

  it('newswire is a plain roll with the night takes and the end mark', () => {
    const html = page(NewswirePage);
    expect(html).toContain('data-page="newswire"');
    expect(html).toContain('The wire');
    expect(html).toContain('The night, as it happened');
    expect(html).toContain('— 30 —');
    expect(html).toContain('role="switch"');
    expect(html).toContain('Chime on alerts');
  });

  it('watch shows the monitor wall with nothing loaded until a cut', () => {
    const html = page(WatchPage);
    expect(html).toContain('data-page="watch"');
    expect(html).not.toContain('<iframe');
  });

  it('eventTag maps importance to the wire tags', () => {
    expect(eventTag(3)).toBe('flash');
    expect(eventTag(2)).toBe('bulletin');
    expect(eventTag(1)).toBe('advisory');
  });
});
