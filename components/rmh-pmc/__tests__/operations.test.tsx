// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k,
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc/operations' } }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { OperationsPage } = await import('../OperationsPage');

describe('OperationsPage SSR', () => {
  const html = renderToString(createElement(OperationsPage));
  it('names all three operations', () => {
    for (const n of ['Operation Overdrive', 'Operation No Reservations', 'Operation Exodus']) expect(html).toContain(n);
  });
  it('names all three locations', () => {
    for (const n of ['The Last Roadhouse', 'Red Silk Lantern Court', 'Sabotka Fishing Co.']) expect(html).toContain(n);
  });
  it('links the full statement in the newsroom', () => {
    expect(html).toContain('href="/rmh-pmc/newsroom/los-suenos-order-restored"');
  });
  it('keeps the best lines and no exclamation marks', () => {
    expect(html).toContain('Building secured in under an hour. A company record.');
    expect(html).toContain('That is a 100% reduction.');
    expect(html).toContain('We delivered finality, and we have invoiced accordingly.');
    expect(html.replace(/<!--.*?-->/g, '')).not.toContain('!');
  });
});
