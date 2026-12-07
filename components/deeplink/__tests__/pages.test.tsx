// @vitest-environment node
/**
 * Every page renders complete in server HTML (motion only arms what is already there), carries the fiction notice in
 * its footer, and keeps to the computational side.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className, hash }: { to: string; params?: Record<string, string>; children?: unknown; className?: string; hash?: string }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') + (hash ? `#${hash}` : ''), className },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/deeplink' } }),
  useRouter: () => ({ invalidate: vi.fn() }),
  Outlet: () => null,
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { default: HomePage } = await import('../pages/HomePage');
const { DeeplinkPageView } = await import('../pages/PageView');
const { CapabilityPage } = await import('../pages/CapabilityPage');
const { RegionPage } = await import('../pages/RegionPage');
const { default: DeeplinkLayout } = await import('../Layout');
const { driftExperiment, DRIFT_PROTOCOL } = await import('../math/kalman');
const { CAPABILITY_IDS, DEEPLINK_PAGES, REGION_IDS } = await import('@/lib/deeplink/site');

const text = (html: string) => html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');
const drift = driftExperiment({ ...DRIFT_PROTOCOL, days: 3, seeds: 2 });

/** Words that would mean the copy had strayed into clinical or procedural territory. */
const OFF_LIMITS = /\b(dosage|dose of|surgical technique|implant(ation)? procedure|craniotomy|incision|prescri(be|ption)|cures?\b|treats? (patients|disease))/i;

describe('the frontispiece', () => {
  const html = renderToString(createElement(HomePage));
  const body = text(html);

  it('opens with the heritage line and the statement', () => {
    expect(body).toContain('The future is neural.');
    expect(body).toContain('One instrument. Every experiment. Honest error bars.');
  });
  it('renders all eight atlas plates and the five movements of the loop', () => {
    expect(html.match(/class="dl-tour-plate"/g)).toHaveLength(8);
    expect(html.match(/class="dl-loop-item"/g)).toHaveLength(5);
  });
  it('says what the co-scientist will not do', () => {
    expect(body).toContain('What it will not do');
    expect(body).toMatch(/medical advice/);
  });
});

describe('every page', () => {
  const pages = [
    ...DEEPLINK_PAGES.map((p) => ({ name: p, html: renderToString(createElement(DeeplinkPageView, { page: p, drift })) })),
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

describe('the shell', () => {
  const body = text(renderToString(createElement(DeeplinkLayout, null, createElement('p', null, 'x'))));
  it('says the venture is fictional and the literature real', () => {
    expect(body).toContain('RMH Deeplink is fictional');
    expect(body).toContain('The literature it cites is real');
    expect(body).toContain('Nothing on this site is medical advice.');
  });
});
