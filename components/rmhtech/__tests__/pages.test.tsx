// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown>) =>
      String(o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, name: string) => String(o?.[name] ?? '')),
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    children,
    className,
  }: {
    to: string;
    params?: Record<string, string>;
    children?: unknown;
    className?: string;
  }) =>
    createElement(
      'a',
      { href: params ? to.replace(/\$(\w+)/, (_m, k: string) => params[k] ?? '') : to, className },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/adaptive-intelligence' } }),
}));

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');
const { default: HomePage } = await import('../pages/HomePage');
const { default: EmulatorPage } = await import('../pages/EmulatorPage');
const { default: ModelPage } = await import('../pages/ModelPage');
const { default: ModelsPage } = await import('../pages/ModelsPage');
const { default: SimulationPage } = await import('../pages/SimulationPage');
const { default: ComputePage } = await import('../pages/ComputePage');
const { default: LedgerPage } = await import('../pages/LedgerPage');
const { default: SimulationsPage } = await import('../pages/SimulationsPage');
const { default: OpenProblemsPage } = await import('../pages/OpenProblemsPage');
const { default: EthicsPage } = await import('../pages/EthicsPage');
const { default: MethodPage } = await import('../pages/MethodPage');
const { default: NeuromorphicPage } = await import('../pages/NeuromorphicPage');
const { default: CareersPage } = await import('../pages/CareersPage');
const { default: ContactPage, accessMailto } = await import('../pages/ContactPage');
const { MODEL_IDS } = await import('@/lib/adaptive-intelligence/models');
const { SIMULATION_IDS } = await import('@/lib/adaptive-intelligence/simulations');

// Whole page text, lower-cased, for the safety scan below.
const BANNED =
  /\b(rna-seq|geo series|dexamethasone|patient|clinical|therapy|therapeutic|disease|drug|surgical|wet-lab|in vitro|biolog(y|ical) (assay|sample)|haeckel|radiolari|diatom)\b/i;

describe('home', () => {
  const html = clean(renderToString(createElement(HomePage)));
  it('opens on the count it climbs, and does not reuse Deeplink\'s motto', () => {
    expect(html).toContain('Eighty-six billion neurons.');
    expect(html).toContain('We start with one.');
    expect(html).not.toContain('The future is neural.');
  });
  it('renders all seven rungs with computed compute', () => {
    for (const n of [
      'One neuron',
      'A Brunel network',
      'A cortical microcircuit',
      'C. elegans',
      'A fly brain',
      'A mouse brain',
      'A human brain',
    ]) {
      expect(html).toContain(n);
    }
    expect(html).toMatch(/FLOP\/s/);
  });
  it('says whole-brain emulation is not achieved', () => expect(html).toContain('has not been achieved'));
});

describe('model and simulation pages', () => {
  it.each(MODEL_IDS)('model %s has MathML and sources', (id) => {
    const html = clean(renderToString(createElement(ModelPage, { id })));
    expect(html).toContain('<math');
    expect(html).toContain('The equations');
    expect(html).toContain('doi.org');
  });
  it.each(MODEL_IDS)('datasheet %s has a part number, numbered equations and a live panel', (id) => {
    const html = clean(renderToString(createElement(ModelPage, { id })));
    expect(html).toMatch(/(LIF-01|IZH-02|HH-03|MC-04|RM-05)/);
    expect(html).toContain('ai-eq-n');
    expect(html).toContain('type="range"');
    expect(html).toContain('ai-plot-line');
    expect(html).toContain('Where it breaks');
  });
  it('the LIF datasheet computes its curves from the numerics at the default current', () => {
    const html = clean(renderToString(createElement(ModelPage, { id: 'lif' })));
    expect(html).toContain('0.8 nA');
    expect(html).toMatch(/\d spikes in 100 ms/);
  });
  it('the rack draws a computed trace for every model', () => {
    const html = clean(renderToString(createElement(ModelsPage)));
    for (const id of MODEL_IDS) expect(html).toContain(`/adaptive-intelligence/models/${id}`);
    expect(html).toContain('ai-trace');
    expect(html).toContain('mV/div');
    expect(html).toContain('Order the rack');
  });
  it.each(SIMULATION_IDS)('simulation %s names its sources, checks and limits', (id) => {
    const html = clean(renderToString(createElement(SimulationPage, { id })));
    expect(html).toContain('How it is checked');
    expect(html).toContain('Where it can be wrong');
    expect(html).toContain('doi.org');
  });
  it('the dt study prints its computed reference spike time', () => {
    const html = clean(renderToString(createElement(SimulationPage, { id: 'hh-dt-study' })));
    expect(html).toMatch(/Reference first spike at 1\.9\d\d ms/);
  });
});

describe('chunk 2 pages', () => {
  it('the simulations plate places all five studies and the Potjans-Diesmann count', () => {
    const html = clean(renderToString(createElement(SimulationsPage)));
    for (const id of SIMULATION_IDS) expect(html).toContain(`/adaptive-intelligence/simulations/${id}`);
    expect(html).toContain('Fig. 1.');
  });
  it('the Ledger prints eight chained lines with SHA-256 hashes and the guarantees', () => {
    const html = clean(renderToString(createElement(LedgerPage)));
    expect(html).toContain('The Ledger');
    expect(html).toContain('90847cc7');
    expect((html.match(/lg-row/g) ?? []).length).toBeGreaterThanOrEqual(8);
  });
  it('the Potjans-Diesmann listing sums its populations to 77,169', () => {
    const html = clean(renderToString(createElement(SimulationPage, { id: 'potjans-diesmann' })));
    expect(html).toContain('77,169');
  });
});

describe('chunk 3 and 4 pages', () => {
  it('the method bench judges a copy, a half step and another seed three ways', () => {
    const html = clean(renderToString(createElement(MethodPage)));
    expect(html).toContain('agree?');
    expect((html.match(/type="radio"/g) ?? []).length).toBe(3);
    expect(html).toMatch(/type="range"/);
  });
  it('neuromorphic sets three chips with their computed per-core counts', () => {
    const html = clean(renderToString(createElement(NeuromorphicPage)));
    for (const chip of ['TrueNorth', 'Loihi', 'SpiNNaker']) expect(html).toContain(chip);
    expect(html).toContain('244');
  });
  it('open problems numbers six problems and says what would count as solved', () => {
    const html = clean(renderToString(createElement(OpenProblemsPage)));
    expect((html.match(/aria-pressed/g) ?? []).length).toBe(6);
    expect(html).toContain('What would count as solved');
    expect(html).toContain('has not been achieved');
  });
  it('ethics sets five claims against their rules', () => {
    const html = clean(renderToString(createElement(EthicsPage)));
    expect((html.match(/Not claimed:/g) ?? []).length).toBe(5);
    expect((html.match(/We say:/g) ?? []).length).toBe(5);
  });
  it('careers has four roles and two notes as six terminals, each with a mail link', () => {
    const html = clean(renderToString(createElement(CareersPage)));
    expect((html.match(/href="#cr-/g) ?? []).length).toBe(6);
    expect(html).toContain('mailto:careers@rmhstudios.com');
  });
  it('contact writes the email from the five fields and sends nothing', () => {
    const labels = { name: 'Name', institution: 'Org', role: 'Role', data: 'Data', use: 'Use' };
    const url = accessMailto({ name: 'A', institution: 'B', role: 'C', data: 'D', use: 'E' }, labels, 'S');
    expect(url).toMatch(/^mailto:info@rmhstudios\.com\?subject=S&body=/);
    expect(decodeURIComponent(url)).toContain('Use: E');
    const html = clean(renderToString(createElement(ContactPage)));
    expect(html).toContain('Nothing is sent from this page');
    expect((html.match(/<(input|textarea)/g) ?? []).length).toBe(5);
  });
});

describe('calculator', () => {
  it('server HTML already holds the Potjans-Diesmann defaults and their results', () => {
    const html = clean(renderToString(createElement(ComputePage)));
    expect(html).toContain('value="77169"');
    expect(html).toContain('Synaptic events');
    expect(html).toContain('<math');
  });
});

describe('computational-only safety rule', () => {
  const pages = [
    ['home', HomePage],
    ['emulator', EmulatorPage],
    ['compute', ComputePage],
    ['open problems', OpenProblemsPage],
    ['ethics', EthicsPage],
    ['method', MethodPage],
    ['neuromorphic', NeuromorphicPage],
    ['careers', CareersPage],
    ['contact', ContactPage],
  ] as const;
  it.each(pages)('%s has no wet-lab, clinical or drug content and no consciousness claim', (_name, Page) => {
    const text = clean(renderToString(createElement(Page))).replace(/<[^>]+>/g, ' ');
    expect(text).not.toMatch(BANNED);
    expect(text).not.toMatch(/\bis conscious\b|\bare conscious\b|\bachieves consciousness\b/i);
  });
  it('ethics says it makes no claim that any simulation is conscious or experiences anything', () => {
    const html = clean(renderToString(createElement(EthicsPage)));
    expect(html).toContain('we do not claim it is');
  });
});
