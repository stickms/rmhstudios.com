// @vitest-environment node
/**
 * Every page renders complete in server HTML (motion only arms what is already there), carries the fiction notice in
 * its footer, and keeps to the computational side.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const leafRoute = vi.hoisted(() => ({ id: '/deeplink/' }));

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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/deeplink' }, matches: [{ routeId: leafRoute.id }] }),
  useRouter: () => ({ invalidate: vi.fn() }),
  Outlet: () => null,
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { default: HomePage } = await import('../pages/HomePage');
const { GlossaryPage } = await import('../pages/GlossaryPage');
const { CharterPage } = await import('../pages/CharterPage');
const { BibliographyPage } = await import('../pages/BibliographyPage');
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
    expect(text(html)).toContain('The co-scientist does not exist.');
  });
});

describe('the bibliography', () => {
  const html = renderToString(createElement(BibliographyPage));
  it('lists works with their annotations and one h1', () => {
    expect(html.match(/<h1[ >]/g)).toHaveLength(1);
    expect(text(html)).toContain('Every work this site cites is real and published.');
  });
});

describe('every page', () => {
  const pages = [
    ...DEEPLINK_PAGES.filter((p) => !['glossary', 'bibliography', 'charter'].includes(p)).map((p) => ({ name: p, html: renderToString(createElement(DeeplinkPageView, { page: p, drift })) })),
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

describe('the layout page key', () => {
  const keyFor = (id: string, children?: boolean) => {
    leafRoute.id = id;
    const html = renderToString(createElement(DeeplinkLayout, null, children ? createElement('p', null, 'x') : undefined));
    return /data-dl-page="([a-z]+)"/.exec(html)?.[1];
  };
  it('maps the redesigned routes to their own page key and everything else to legacy', () => {
    expect(keyFor('/deeplink/')).toBe('index');
    expect(keyFor('/deeplink/glossary')).toBe('gloss');
    expect(keyFor('/deeplink/charter')).toBe('charter');
    expect(keyFor('/deeplink/bibliography')).toBe('bib');
    expect(keyFor('/deeplink/atlas')).toBe('legacy');
    expect(keyFor('/deeplink/', true)).toBe('status');
  });
});
