// @vitest-environment node
/**
 * Every page renders complete in server HTML (motion only arms what is already there), carries no fiction notice, and
 * keeps to the computational side.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const leafRoute = vi.hoisted(() => ({ id: '/deeplink/overview' }));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className, hash }: { to: string; params?: Record<string, string>; children?: unknown; className?: string; hash?: string }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') + (hash ? `#${hash}` : ''), className },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/deeplink' }, matches: [{ routeId: leafRoute.id }] }),
  useRouter: () => ({ invalidate: vi.fn() }),
  useSearch: () => ({}),
  useNavigate: () => vi.fn(),
  Outlet: () => null,
}));

const { default: HomePage } = await import('../pages/HomePage');
const { GlossaryPage } = await import('../pages/GlossaryPage');
const { CharterPage } = await import('../pages/CharterPage');
const { BibliographyPage } = await import('../pages/BibliographyPage');
const { InstrumentPage } = await import('../pages/InstrumentPage');
const { MethodsPage } = await import('../pages/MethodsPage');
const { EthicsPage } = await import('../pages/EthicsPage');
const { OpenProblemsPage } = await import('../pages/OpenProblemsPage');
const { CapabilityPage } = await import('../pages/CapabilityPage');
const { CapabilitiesPage } = await import('../pages/CapabilitiesPage');
const { CoScientistPage } = await import('../pages/CoScientistPage');
const { AtlasPage } = await import('../pages/AtlasPage');
const { RegionPage } = await import('../pages/RegionPage');
const { useProtocols } = await import('../data/protocols');
const { rackReadouts } = await import('../math/readouts');
const { default: DeeplinkLayout } = await import('../Layout');
const { driftExperiment, DRIFT_PROTOCOL } = await import('../math/kalman');
const { CAPABILITY_IDS, REGION_IDS } = await import('@/lib/deeplink/site');

const text = (html: string) => html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');
const drift = driftExperiment({ ...DRIFT_PROTOCOL, days: 3, seeds: 2 });
const readouts = rackReadouts();

/** Words that would mean the copy had strayed into clinical or procedural territory. */
const OFF_LIMITS = /\b(dosage|dose of|surgical technique|implant(ation)? procedure|craniotomy|incision|prescri(be|ption)|cures?\b|treats? (patients|disease))/i;

describe('the index', () => {
  const html = renderToString(createElement(HomePage));
  const body = text(html);

  it('opens with the heritage line and the statement', () => {
    expect(body).toContain('The future');
    expect(body).toContain('is neural.');
    expect(body).toContain('One instrument. Every experiment. Honest error bars.');
  });
  it('says what the recording is: synthetic, with its seed', () => {
    expect(body).toMatch(/64 channels, synthetic, seed 7\. Not a recording of a person\./);
  });
  it('says what the co-scientist will not do', () => {
    expect(body).toMatch(/medical advice/);
  });
  it('has one h1', () => {
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
  });
});

describe('the glossary', () => {
  const html = renderToString(createElement(GlossaryPage));
  it('renders every entry once, with a thumb tab for each letter that has entries', () => {
    const entries = html.match(/class="gl-entry"/g) ?? [];
    const tabs = html.match(/class="gl-tab"/g) ?? [];
    expect(entries.length).toBeGreaterThan(20);
    expect(tabs.length).toBeGreaterThan(8);
    expect(tabs.length).toBeLessThan(entries.length);
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
  });
  it('links see-also references to headwords on the page', () => {
    const ids = new Set([...html.matchAll(/id="([a-z0-9-]+)" class="gl-entry"/g)].map((m) => m[1]));
    const refs = [...html.matchAll(/class="gl-also"[\s\S]*?<\/span><\/span>/g)].flatMap((m) => [...m[0].matchAll(/href="#([a-z0-9-]+)"/g)].map((r) => r[1]!));
    expect(refs.length).toBeGreaterThan(3);
    for (const r of refs) expect(ids.has(r), r).toBe(true);
  });
});

describe('the charter', () => {
  const html = renderToString(createElement(CharterPage));
  it('prints every commitment in the server HTML, filled, with one h1', () => {
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
    expect(html.match(/class="ch-article"/g)).toHaveLength(9);
    expect(text(html)).toContain('Its formulas come from the literature it cites');
    expect(text(html)).not.toMatch(/fictional|does not exist/);
  });
});

describe('the bibliography', () => {
  const html = renderToString(createElement(BibliographyPage));
  it('lists works with their annotations and one h1', () => {
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
    expect(text(html)).toContain('Every work this site cites is published.');
    expect(text(html)).not.toContain('RMH Deeplink is not');
  });
});

describe('every page', () => {
  const pages = [
    { name: 'instrument', html: renderToString(createElement(InstrumentPage)) },
    { name: 'methods', html: renderToString(createElement(MethodsPage)) },
    { name: 'ethics', html: renderToString(createElement(EthicsPage)) },
    { name: 'open-problems', html: renderToString(createElement(OpenProblemsPage)) },
    { name: 'atlas', html: renderToString(createElement(AtlasPage)) },
    { name: 'capabilities', html: renderToString(createElement(CapabilitiesPage, { readouts })) },
    { name: 'co-scientist', html: renderToString(createElement(CoScientistPage, { drift })) },
    ...CAPABILITY_IDS.map((id) => ({ name: id, html: renderToString(createElement(CapabilityPage, { id })) })),
    ...REGION_IDS.map((id) => ({ name: id, html: renderToString(createElement(RegionPage, { id })) })),
  ];

  it('renders one h1 and real content', () => {
    for (const p of pages) {
      expect(p.html.match(/<h1[ >]/g), p.name).toHaveLength(1);
      expect(text(p.html).length, p.name).toBeGreaterThan(600);
    }
  });
  it('stays off clinical and procedural ground', () => {
    for (const p of pages) expect(text(p.html), p.name).not.toMatch(OFF_LIMITS);
  });
  it('prints the worked example’s numbers from the simulation it was given', () => {
    const co = pages.find((p) => p.name === 'co-scientist')!;
    expect(text(co.html)).toContain(drift.lastDayGain.mean.toFixed(2));
  });
});

describe('the capability protocols', () => {
  const protocols = useProtocols();
  it('gives every capability its own step count, with at least one critical step and a troubleshooting table', () => {
    for (const id of CAPABILITY_IDS) {
      const p = protocols[id];
      expect(p.steps.length, id).toBeGreaterThanOrEqual(5);
      expect(p.steps.some((s) => s.critical), id).toBe(true);
      expect(p.equipment.length, id).toBeGreaterThanOrEqual(3);
      expect(p.trouble.length, id).toBeGreaterThanOrEqual(3);
    }
    expect(new Set(CAPABILITY_IDS.map((id) => protocols[id].steps.length)).size).toBeGreaterThan(3);
  });
  it('prints every step, marks the critical ones in words, and lists the limitations', () => {
    for (const id of CAPABILITY_IDS) {
      const html = renderToString(createElement(CapabilityPage, { id }));
      expect((html.match(/class="cp-step/g) ?? []).length).toBeGreaterThan(0);
      expect(html.match(/id="step-\d+"/g), id).toHaveLength(protocols[id].steps.length);
      expect(html.match(/cp-crit/g)?.length ?? 0, id).toBe(protocols[id].steps.filter((s) => s.critical).length);
      expect(text(html)).toContain('Critical step');
      expect(html).toContain('cp-limit-list');
    }
  });
});

describe('the rack', () => {
  it('computes a readout for every capability', () => {
    for (const id of CAPABILITY_IDS) expect(readouts[id].value, id).toMatch(/\d/);
    expect(Number(readouts['decoder-design'].value)).toBeGreaterThan(0.3);
  });
});

describe('the atlas', () => {
  const html = renderToString(createElement(AtlasPage));
  it('puts a pin and a legend entry on every region, linked to its plate', () => {
    for (const id of REGION_IDS) expect(html.match(new RegExp(`href="/deeplink/atlas/${id}"`, 'g')), id).toHaveLength(2);
    expect(text(html)).toContain('Region boundaries are approximate');
  });
});

describe('the shell', () => {
  const body = text(renderToString(createElement(DeeplinkLayout, null, createElement('p', null, 'x'))));
  it('carries the medical line and no fiction notice (owner, 2026-12-09)', () => {
    expect(body).not.toMatch(/fictional|does not exist/);
    expect(body).toContain('Nothing on this site is medical advice.');
  });
  it('names the room a page belongs to and links back to it on the walk', () => {
    expect(body).toContain('Back to the Lobby');
    expect(body).toContain('Book a chair');
    expect(renderToString(createElement(DeeplinkLayout, null, createElement('p', null, 'x')))).toContain('href="/deeplink#clinic-lobby"');
  });
});

describe('the layout page key', () => {
  const keyFor = (id: string, children?: boolean) => {
    leafRoute.id = id;
    const html = renderToString(createElement(DeeplinkLayout, { status: children }, createElement('p', null, 'x')));
    return /data-dl-page="([a-z]+)"/.exec(html)?.[1];
  };
  it('maps every route to its own page key', () => {
    expect(keyFor('/deeplink/')).toBe('clinic');
    expect(keyFor('/deeplink/overview')).toBe('index');
    expect(keyFor('/deeplink/glossary')).toBe('gloss');
    expect(keyFor('/deeplink/charter')).toBe('charter');
    expect(keyFor('/deeplink/bibliography')).toBe('bib');
    expect(keyFor('/deeplink/atlas/')).toBe('atlas');
    expect(keyFor('/deeplink/atlas/$region')).toBe('region');
    expect(keyFor('/deeplink/capabilities/')).toBe('caps');
    expect(keyFor('/deeplink/capabilities/$id')).toBe('cap');
    expect(keyFor('/deeplink/co-scientist')).toBe('cosci');
    expect(keyFor('/deeplink/instrument')).toBe('instrument');
    expect(keyFor('/deeplink/methods')).toBe('methods');
    expect(keyFor('/deeplink/ethics')).toBe('ethics');
    expect(keyFor('/deeplink/open-problems')).toBe('open');
    expect(keyFor('/deeplink/', true)).toBe('status');
  });
});
