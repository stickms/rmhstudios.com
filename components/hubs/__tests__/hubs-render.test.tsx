// @vitest-environment node
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { SERVICES, VENTURES } from '../identities';

// The shell (router state) and the router's Link are not under test: a Link is a plain anchor in a static document.
vi.mock('@/components/feed/PageLayout', () => ({
  PageLayout: ({ title, description, children }: { title: string; description: string; children: React.ReactNode }) =>
    createElement('main', null, createElement('h1', null, title), createElement('p', null, description), children),
}));
vi.mock('@/components/shell/NoMargin', () => ({ NoMargin: () => null }));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: { to: string; children: React.ReactNode }) => createElement('a', { href: to, ...rest }, children),
}));

describe('the pages render as static documents', () => {
  it('ventures lists seven folders with their links', async () => {
    const { VenturesPage } = await import('../VenturesPage');
    const html = renderToStaticMarkup(createElement(VenturesPage));
    for (const v of VENTURES) {
      expect(html).toContain(`id="${v.id}"`);
      expect(html).toContain(`href="${v.href}"`);
    }
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(html).not.toContain('<script');
  });
  it('services lists seven entries, their links and the thumb index', async () => {
    const { ServicesPage } = await import('../ServicesPage');
    const html = renderToStaticMarkup(createElement(ServicesPage));
    for (const s of SERVICES) {
      expect(html).toContain(`id="${s.id}"`);
      expect(html).toContain(`href="${s.href}"`);
      expect(html).toContain(`href="#${s.id}"`);
    }
    expect(html.match(/<h1/g)).toHaveLength(1);
    expect(html).not.toContain('<script');
  });
  it('names each wordmark face in its swatch strip and draws no texture', async () => {
    const { ServicesPage } = await import('../ServicesPage');
    const { VenturesPage } = await import('../VenturesPage');
    const html = renderToStaticMarkup(createElement(ServicesPage)) + renderToStaticMarkup(createElement(VenturesPage));
    expect(html.match(/class="hub-swatches"/g)).toHaveLength(VENTURES.length + SERVICES.length);
    expect(html).not.toMatch(/grain|paper-tooth/);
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
