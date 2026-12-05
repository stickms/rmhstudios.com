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
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) =>
    createElement('a', { href: to, className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc' } }),
  notFound: () => new Error('notFound'),
  createServerFn: () => ({ validator: () => ({ handler: () => () => undefined }), handler: () => () => undefined }),
}));
vi.mock('@tanstack/react-start', () => ({
  createServerFn: () => ({ validator: () => ({ handler: () => () => undefined }), handler: () => () => undefined }),
}));
vi.mock('@/lib/blog', () => ({ getPostsByBusiness: vi.fn(), getPostBySlug: vi.fn() }));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { HomePage } = await import('../HomePage');

const posts = [
  { slug: 'a', title: 'Los Sueños received tasking', date: '2026-12-04', description: 'd1' },
  { slug: 'b', title: 'Los Sueños post-mortem', date: '2026-12-05', description: 'd2' },
];

describe('HomePage', () => {
  const html = renderToString(createElement(HomePage, { posts }));

  it('sets the company line and status in server HTML', () => {
    expect(html).toContain('Peace through lethality.');
    expect(html).toContain('Order through strength.');
    expect(html).toContain('Los Sueños: curfew in force, 20:00–05:00');
  });

  it('links the five umbrellas and operations', () => {
    for (const id of ['special-operations', 'intelligence', 'influence', 'protective-services', 'sovereign-solutions']) {
      expect(html).toContain(`href="/rmh-pmc/capabilities/${id}"`);
    }
    expect(html).toContain('href="/rmh-pmc/operations"');
  });

  it('lists the posts and the closing CTA', () => {
    expect(html).toContain('Los Sueños received tasking');
    expect(html).toContain('href="/rmh-pmc/newsroom/b"');
    expect(html).toContain('Warriors, not apologies.');
    expect(html).toContain('href="/rmh-pmc/contact"');
  });

  it('shows the empty state with no posts', () => {
    const empty = renderToString(createElement(HomePage, { posts: [] }));
    expect(empty).toContain('No statements cleared for release yet.');
  });
});
