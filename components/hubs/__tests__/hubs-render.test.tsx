// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { isElectionSection } from '@/lib/elections/site';
import { isRustOnly } from '@/lib/rust-only/roots';
import { rustPages } from '../../../scripts/web-rs/rust-page-paths.mjs';
import { SERVICES, VENTURES } from '../identities';

// The shell (router state) and the router's Link are not under test: a Link renders as a plain anchor.
vi.mock('@/components/feed/PageLayout', () => ({
  PageLayout: ({ title, description, children }: { title: string; description: string; children: React.ReactNode }) =>
    createElement('main', null, createElement('h1', null, title), createElement('p', null, description), children),
}));
vi.mock('@/components/shell/NoMargin', () => ({ NoMargin: () => null }));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: { to: string; children: React.ReactNode }) =>
    createElement('a', { href: to, ...rest }, children),
}));

describe('the pages are whole before any script runs', () => {
  it('ventures lists seven folders with their links', async () => {
    const { VenturesPage } = await import('../VenturesPage');
    const html = renderToStaticMarkup(createElement(VenturesPage));
    for (const v of VENTURES) {
      expect(html).toContain(`id="${v.id}"`);
      expect(html).toContain(`href="${v.href}"`);
      // Its tab and its small folder in the lip.
      expect(html.match(new RegExp(`href="#${v.id}"`, 'g')), v.id).toHaveLength(2);
    }
    expect(html.match(/hv-paper--sheet/g)).toHaveLength(VENTURES.length * 2);
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(html).not.toContain('<script');
  });
  it('services lists eight things, each one link to its service', async () => {
    const { ServicesPage } = await import('../ServicesPage');
    const html = renderToStaticMarkup(createElement(ServicesPage));
    for (const s of SERVICES) {
      expect(html).toContain(`id="${s.id}"`);
      expect(html.match(new RegExp(`href="${s.href}"`, 'g')), s.id).toHaveLength(1);
    }
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(html).not.toContain('<script');
  });
  it('opens every sheet onto a page that exists', async () => {
    const { VenturesPage } = await import('../VenturesPage');
    const html = renderToStaticMarkup(createElement(VenturesPage));
    const routes = readFileSync(join(process.cwd(), 'app/routeTree.gen.ts'), 'utf8');
    const sheets = [...html.matchAll(/<a [^>]*class="hv-paper hv-paper--sheet"[^>]*>/g)].map(
      (m) => /href="([^"]+)"/.exec(m[0])![1]!,
    );
    expect(sheets).toHaveLength(VENTURES.length * 2);
    for (const to of sheets) {
      const section = /^\/elections\/(.+)$/.exec(to)?.[1];
      // The election site serves its sections from one route, which knows their names.
      if (section) expect(isElectionSection(section), to).toBe(true);
      else if (isRustOnly(to)) expect(rustPages(), to).toContain(to);
      else expect(routes, to).toContain(`'${to}'`);
    }
  });
  it('draws each wordmark once per page and keeps its name as text', async () => {
    const { ServicesPage } = await import('../ServicesPage');
    const { VenturesPage } = await import('../VenturesPage');
    for (const [Page, list] of [
      [VenturesPage, VENTURES],
      [ServicesPage, SERVICES],
    ] as const) {
      const html = renderToStaticMarkup(createElement(Page));
      for (const e of list) {
        expect(html.match(new RegExp(`<symbol id="hub-wm-${e.chip}"`, 'g')), e.chip).toHaveLength(1);
        expect(html).toContain(`<span class="hub-wm__text">${e.name.replace('&', '&amp;')}</span>`);
      }
    }
  });
});
