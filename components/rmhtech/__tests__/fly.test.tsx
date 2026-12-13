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
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/adaptive-intelligence/fly' } }),
}));

const clean = (html: string) => html.replace(/<!--.*?-->/g, '');
const text = (html: string) => html.replace(/<[^>]+>/g, ' ');
const { default: FlyPage } = await import('../pages/FlyPage');

const BANNED =
  /\b(rna-seq|geo series|dexamethasone|patient|clinical|therapy|therapeutic|disease|drug|surgical|wet-lab|in vitro|biolog(y|ical) (assay|sample)|haeckel|radiolari|diatom)\b/i;

describe('fly page', () => {
  const html = clean(renderToString(createElement(FlyPage)));
  const words = text(html);

  it('opens on the launch line with a Start that downloads nothing yet', () => {
    expect(html).toContain('Fly brain.');
    expect(html).toMatch(/MB of connectome, downloaded when you start/);
    expect(html).toContain('Start');
    // the gate shows the size before anything is fetched
    expect(html).toMatch(/Starting downloads [\d.]+ MB of connectome/);
  });

  it('says which part is the connectome and which is the controller', () => {
    expect(words).toContain('stated controller');
    expect(words).toContain('FlyWire version 783');
    expect(words).toMatch(/five synapses or more/);
  });

  it('names the cell types each stimulus reaches, with the papers', () => {
    for (const s of ['MN9', 'CB0701', 'aBN1', 'aDN1', 'aDN2', 'DNp01', 'LC4', 'LPLC2', 'DNp09', 'DNa02', 'MDN']) {
      expect(words).toContain(s);
    }
    for (const doi of [
      '10.1038/s41586-024-07558-y',
      '10.1038/s41586-024-07686-5',
      '10.1038/s41586-024-07763-9',
      'zenodo.org/records/10676866',
    ]) {
      expect(html).toContain(doi);
    }
    expect(words).toContain('oDN1');
  });

  it('labels every control and keeps the raster key in words', () => {
    for (const l of ['Brain speed', 'Camera', 'Place sugar', 'Touch antennae', 'Cast a shadow', 'Spontaneous spikes']) {
      expect(words).toContain(l);
    }
    expect(words).toContain('Above the rule, the 20 readout neurons.');
  });

  it('keeps to the lab’s words', () => {
    expect(words).not.toMatch(BANNED);
    expect(words).not.toMatch(/is conscious|are conscious|achieves consciousness/i);
    expect(words).not.toMatch(/!/);
  });
});
