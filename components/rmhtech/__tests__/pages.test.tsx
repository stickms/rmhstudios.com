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
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');
const { default: HomePage } = await import('../pages/HomePage');
const { default: EmulatorPage } = await import('../pages/EmulatorPage');
const { default: ModelPage } = await import('../pages/ModelPage');
const { default: SimulationPage } = await import('../pages/SimulationPage');
const { default: ComputePage } = await import('../pages/ComputePage');
const { default: OpenProblemsPage } = await import('../pages/OpenProblemsPage');
const { default: EthicsPage } = await import('../pages/EthicsPage');
const { MODEL_IDS } = await import('@/lib/adaptive-intelligence/models');
const { SIMULATION_IDS } = await import('@/lib/adaptive-intelligence/simulations');

// Whole page text, lower-cased, for the safety scan below.
const BANNED =
  /\b(rna-seq|geo series|dexamethasone|patient|clinical|therapy|therapeutic|disease|drug|surgical|wet-lab|in vitro|biolog(y|ical) (assay|sample)|haeckel|radiolari|diatom)\b/i;

describe('home', () => {
  const html = clean(renderToString(createElement(HomePage)));
  it('echoes "The future is neural" and keeps the dek', () => {
    expect(html).toContain('The future is neural.');
    expect(html).toContain('We compute it.');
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
  it('the LIF page draws its figures from the numerics', () => {
    const html = clean(renderToString(createElement(ModelPage, { id: 'lif' })));
    expect(html).toContain('k-fig-line');
    expect(html).toContain('k-fig-spike');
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
