// @vitest-environment node
/**
 * The maximalist error and not-found pages (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Error and not-found"): the pearl has rolled into a pinball machine. Both keep their message and their way out, and
 * gain every page of the house with a line on each, the true pinball and comet notes, and the captions of the pictures.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rebar-rutabaga/nowhere' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const text = (html: string) =>
  html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, ' ');
const { RebarErrorPage, RebarNotFoundPage } = await import('../StatusPage');
const { PAGE_GROUNDS } = await import('@/lib/rebar-rutabaga/pages');

const notFound = renderToString(createElement(RebarNotFoundPage));
const failed = renderToString(createElement(RebarErrorPage, { error: new Error('x') }));

describe('the status pages', () => {
  it('keep their message and their way out', () => {
    const t = text(notFound);
    expect(t).toContain('Not on tonight’s menu.');
    expect(t).toContain(
      'There is no page at this address. The nine courses, the rooms and the book are all one step away.',
    );
    expect(notFound).toContain('href="/rebar-rutabaga/menu"');
    expect(notFound).toContain('href="/rebar-rutabaga"');
    const e = text(failed);
    expect(e).toContain('Something fell off the pass.');
    expect(e).toContain('This page did not reach the table. Try again, or go back to the front of the house.');
    expect(e).toContain('Try again');
    expect(failed).toContain('role="alert"');
  });

  it('list every page of the house with a line on each', () => {
    for (const html of [notFound, failed]) {
      const t = text(html);
      expect(t).toContain('Every room in the house');
      for (const p of PAGE_GROUNDS) expect(html).toContain(`href="${p.path}"`);
      expect(t).toContain('Nine courses laid on a millimetre plate.');
      expect(t).toContain('Verkstadsgatan 4. Doors at quarter past five.');
    }
  });

  it('carry the pinball notes and the picture captions', () => {
    const t = text(notFound);
    expect(t).toContain('New York City banned pinball from the early 1940s until 1976.');
    expect(t).toContain('Comet Hale–Bopp stayed visible to the naked eye for a record eighteen months.');
    expect(t).toContain('Paperweight, New England Glass Company, 1850–60');
    expect(t).toContain('Fireworks at Ryōgoku Bridge, Utagawa Hiroshige, 1858');
    for (const img of notFound.match(/<img [^>]+>/g) ?? []) {
      expect(img).toMatch(/width="\d+"/);
      expect(img).toMatch(/height="\d+"/);
    }
    expect((notFound.match(/<img /g) ?? []).length).toBeGreaterThanOrEqual(15);
  });

  it('hide nothing before scripts, and mirror', () => {
    for (const html of [notFound, failed]) {
      expect(html).not.toMatch(/\shidden(=|\s|>)/);
      expect(html).not.toMatch(/style="[^"]*(opacity:\s*0[;"]|visibility:\s*hidden)/);
    }
    expect(renderToString(createElement('div', { dir: 'rtl' }, createElement(RebarNotFoundPage)))).toContain(
      'Not on tonight’s menu.',
    );
  });
});
