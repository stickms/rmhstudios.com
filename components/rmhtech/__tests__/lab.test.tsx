// @vitest-environment node
/**
 * The brain lab page (pages/LabPage.tsx): it renders on the server with both tools, the eight presets and the sources,
 * keeps the microsite's safety scan, and claims no mind.
 */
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
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/adaptive-intelligence/lab' } }),
}));

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');
const { default: LabPage } = await import('../pages/LabPage');
const { PRESETS } = await import('@/lib/adaptive-intelligence/lab/presets');
const { SOURCES, SOURCE_ORDER } = await import('@/lib/adaptive-intelligence/lab/sources');

const BANNED =
  /\b(rna-seq|geo series|dexamethasone|patient|clinical|therapy|therapeutic|disease|drug|surgical|wet-lab|in vitro|biolog(y|ical) (assay|sample)|haeckel|radiolari|diatom)\b/i;

describe('lab page', () => {
  const html = clean(renderToString(createElement(LabPage)));
  const text = html.replace(/<[^>]+>/g, ' ');

  it('renders both tools with their controls', () => {
    expect(html).toContain('Brain lab');
    expect(html).toContain('id="compose"');
    expect(html).toContain('id="evolve"');
    expect(html).toContain('Open in Compose');
    expect(html).toMatch(/<canvas[^>]+aria-label="A spike raster/);
    expect(html).toMatch(/<canvas[^>]+aria-label="The world from above/);
  });

  it('shows every preset and links its sources', () => {
    for (const p of PRESETS) {
      expect(html).toContain(`id="preset-${p.id}"`);
      for (const s of p.sources) expect(html).toContain(SOURCES[s].url);
    }
  });

  it('lists every source as a DOI link', () => {
    for (const id of SOURCE_ORDER) expect(SOURCES[id].url).toMatch(/^https:\/\/doi\.org\/10\./);
    expect(html.match(/class="lb-source"/g)).toHaveLength(SOURCE_ORDER.length);
    for (const id of SOURCE_ORDER) expect(html).toContain(`href="${SOURCES[id].url}"`);
  });

  it('says what it is not, and links on to the fly and the models', () => {
    expect(html).toContain('What this is and is not.');
    expect(html).toContain('href="/adaptive-intelligence/fly"');
    expect(html).toContain('href="/adaptive-intelligence/models"');
  });

  it('keeps the safety scan and claims no mind', () => {
    expect(text).not.toMatch(BANNED);
    expect(text).not.toMatch(/\bis conscious\b|\bare conscious\b|\bachieves consciousness\b/i);
  });

  it('keeps to the words rules: no em dashes and no exclamation marks in its copy', () => {
    const words = text.replace(/&#x27;|&quot;|&amp;/g, ' ');
    expect(words).not.toMatch(/—/);
    expect(words).not.toMatch(/!/);
  });
});
