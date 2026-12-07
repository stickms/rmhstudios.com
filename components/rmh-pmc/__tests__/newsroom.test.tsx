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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-pmc/newsroom' } }),
  notFound: () => new Error('notFound'),
  createServerFn: () => ({ validator: () => ({ handler: () => () => undefined }), handler: () => () => undefined }),
}));
vi.mock('@tanstack/react-start', () => ({
  createServerFn: () => ({ validator: () => ({ handler: () => () => undefined }), handler: () => () => undefined }),
}));
vi.mock('@/lib/blog', () => ({ getPostsByBusiness: vi.fn(), getPostBySlug: vi.fn() }));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { NewsroomPage } = await import('../NewsroomPage');
const { assertPmcPost } = await import('@/lib/rmh-pmc/newsroom');

describe('NewsroomPage', () => {
  it('shows the empty state when there are no posts', () => {
    const html = renderToString(createElement(NewsroomPage, { posts: [] }));
    expect(html).toContain('No statements yet. The press can wait.');
  });

  it('lists each post linking to its newsroom page', () => {
    const html = renderToString(
      createElement(NewsroomPage, {
        posts: [
          { slug: 'one', title: 'First statement', date: '2026-12-05', description: 'd1' },
          { slug: 'two', title: 'Second statement', date: '2026-12-04', description: 'd2' },
        ],
      }),
    );
    expect(html).toContain('First statement');
    expect(html).toContain('Second statement');
    expect(html).toContain('href="/rmh-pmc/newsroom/one"');
    expect(html).toContain('href="/rmh-pmc/newsroom/two"');
    expect(html).not.toContain('No statements yet');
  });
});

describe('NewsroomPage Los Sueños', () => {
  const posts = [{ slug: 'los-suenos-order-restored', title: 'Los Sueños, order restored', date: '2026-12-05', description: 'd' }];
  const html = renderToString(createElement(NewsroomPage, { posts }));
  it('names all three operations and locations', () => {
    for (const n of ['Operation Overdrive', 'Operation No Reservations', 'Operation Exodus']) expect(html).toContain(n);
    for (const n of ['The Last Roadhouse', 'Red Silk Lantern Court', 'Sabotka Fishing Co.']) expect(html).toContain(n);
  });
  it('serves the stacked stills with their copy; the particle stage is script-only', () => {
    expect(html.match(/class="ops-chapter"/g)).toHaveLength(3);
    expect(html.match(/class="ops-still"/g)).toHaveLength(3);
    expect(html).not.toContain('dis-live');
    expect(html).not.toContain('<canvas');
    for (const f of ['op-overdrive', 'op-no-reservations', 'op-exodus']) expect(html).toContain(`/rmh-pmc/media/${f}.jpg`);
  });
  it('keeps the best lines and no exclamation marks', () => {
    expect(html).toContain('Building secured in under an hour.');
    expect(html).toContain('A 100% reduction.');
    expect(html).toContain('We delivered finality, and invoiced it in full.');
    expect(html.replace(/<!--.*?-->/g, '')).not.toContain('!');
  });
  it('links the full statement only when that post is published', () => {
    expect(html).toContain('href="/rmh-pmc/newsroom/los-suenos-order-restored"');
    const none = renderToString(createElement(NewsroomPage, { posts: [] }));
    expect(none).not.toContain('Read the full statement');
    expect(none).not.toContain('/rmh-pmc/newsroom/los-suenos-order-restored');
  });
  it('carries the Brisa Cove post-op, linked only when that post is published', () => {
    const slug = 'brisa-cove-every-terrorist-eliminated';
    const href = `href="/rmh-pmc/newsroom/${slug}"`;
    expect(html).toContain('Brisa Cove: every terrorist eliminated');
    expect(html).toContain('Operation Leviathan.');
    expect(html).not.toContain(href);
    const published = renderToString(createElement(NewsroomPage, { posts: [{ slug, title: 't', date: '2026-12-06', description: 'd' }] }));
    expect(published).toContain('Read the post-op');
    expect(published).toContain(href);
  });
  it('has the statements anchor and the newsroom band picture', () => {
    expect(html).toContain('id="statements"');
    expect(html).toContain('/rmh-pmc/media/pg-newsroom.jpg');
  });
});

describe('assertPmcPost', () => {
  it('passes a PMC post through', () => {
    const post = { business: 'rmh-pmc', title: 't' };
    expect(assertPmcPost(post)).toBe(post);
  });
  it('throws not-found for another business', () => {
    expect(() => assertPmcPost({ business: 'rmh-studios' })).toThrow();
    expect(() => assertPmcPost({ business: null })).toThrow();
  });
});
