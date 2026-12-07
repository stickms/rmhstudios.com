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
    const text = html.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ');
    expect(text).toContain('Peace through lethality.');
    expect(text).toContain('Order through strength.');
    expect(html).toContain('Teams deployed: several. Locations: withheld.');
  });

  it('keeps the hero words apart in the accessible name and copied text', () => {
    const h1 = /<h1[^>]*>([\s\S]*?)<\/h1>/.exec(html)?.[1] ?? '';
    // Strip tags with '' (not ' '): visual gaps do not count, real spaces must.
    const text = h1.replace(/<!-- -->/g, '').replace(/<[^>]+>/g, '');
    expect(text).toContain('Peace through lethality.');
    expect(text).toContain('Order through strength.');
  });

  it('links the five umbrellas and operations', () => {
    for (const id of ['special-operations', 'intelligence', 'influence', 'protective-services', 'sovereign-solutions']) {
      expect(html).toContain(`href="/rmh-pmc/capabilities/${id}"`);
    }
    expect(html).toContain('href="/rmh-pmc/operations"');
    expect(html).not.toContain('href="/rmh-pmc/newsroom"');
  });

  it('lists the posts and the closing CTA', () => {
    expect(html).toContain('Los Sueños received tasking');
    expect(html).toContain('href="/rmh-pmc/newsroom/b"');
    expect(html).toContain('The apology era is over.');
    expect(html).toContain('href="/rmh-pmc/contact"');
  });

  it('names no specific operation outside the Operations page', () => {
    const empty = renderToString(createElement(HomePage, { posts: [] }));
    expect(empty).not.toMatch(/Los Sue(ñ|n)os/);
  });

  it('shows the empty state with no posts', () => {
    const empty = renderToString(createElement(HomePage, { posts: [] }));
    expect(empty).toContain('No statements yet. The press can wait.');
  });
});

describe('safePmcPosts', () => {
  it('returns [] when the loader throws, and passes posts through otherwise', async () => {
    const { safePmcPosts } = await import('@/lib/rmh-pmc/safe-posts');
    const spy = vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(await safePmcPosts(() => Promise.reject(new Error('db down')))).toEqual([]);
    expect(await safePmcPosts(() => Promise.resolve(posts))).toEqual(posts);
    spy.mockRestore();
  });
});
