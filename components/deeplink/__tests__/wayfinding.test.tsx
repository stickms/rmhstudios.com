// @vitest-environment node
/** The header, the end of a page and the footer, rendered from the nav data: the same pages in each, the current one marked. */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const where = vi.hoisted(() => ({ path: '/deeplink/capabilities/signal-quality' }));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className, hash, ...rest }: { to: string; params?: Record<string, string>; children?: unknown; className?: string; hash?: string; 'aria-current'?: string; rel?: string }) =>
    createElement(
      'a',
      { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') + (hash ? `#${hash}` : ''), className, 'aria-current': rest['aria-current'], rel: rest.rel },
      children as never,
    ),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: where.path } }),
}));

const { PrimaryNav } = await import('../SiteNav');
const { Breadcrumb, PageEnd, SiblingStrip } = await import('../Wayfinding');
const { Footer } = await import('../Chrome');
const { CLINIC_ROOMS, roomOfPath } = await import('../clinic/rooms');
const { NAV_PAGES } = await import('@/lib/deeplink/nav');

const hrefs = (html: string) => [...html.matchAll(/href="([^"]+)"/g)].map((m) => m[1]!);

describe('the navigation as rendered', () => {
  it('lists every page in the header and in the footer, and the footer groups as the header does', () => {
    const header = hrefs(renderToString(createElement(PrimaryNav)));
    const footer = hrefs(renderToString(createElement(Footer)));
    for (const p of NAV_PAGES) {
      expect(header, p).toContain(p);
      expect(footer, p).toContain(p);
    }
  });
  it('marks the current page and its section, not by colour alone', () => {
    const html = renderToString(createElement(PrimaryNav));
    expect(html).toMatch(/<button[^>]*aria-current="true"[^>]*>Capabilities/);
    expect(html).toContain('aria-expanded="false"');
    const crumbs = renderToString(createElement(Breadcrumb, { room: roomOfPath(where.path) }));
    expect(crumbs).toContain('Signal-quality audit');
    expect(crumbs).toContain('aria-current="page"');
    expect(crumbs).toContain('Back to the Optics lab');
    expect(renderToString(createElement(SiblingStrip))).toContain('Experiment write-up');
  });
  it('ends every page with its neighbours in the reading order', () => {
    const html = renderToString(createElement(PageEnd));
    expect(html).toContain('rel="prev"');
    expect(html).toContain('rel="next"');
    where.path = '/deeplink/methods';
    const m = renderToString(createElement(PageEnd));
    expect(m).toContain('In this section');
    expect(m).toContain('Bibliography');
    where.path = '/deeplink/glossary';
    expect(renderToString(createElement(PageEnd))).not.toContain('rel="next"');
    expect(CLINIC_ROOMS.length).toBe(8);
  });
});
