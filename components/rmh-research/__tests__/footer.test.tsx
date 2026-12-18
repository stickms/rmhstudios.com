// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

// The router Link renders its target as the href, so the test can see where each link goes.
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className, to }: { children?: unknown; className?: string; to?: string }) =>
    createElement('a', { className, href: to }, children as never),
  useRouterState: () => '/rmh-research',
  useRouter: () => ({ subscribe: () => () => undefined }),
}));

vi.mock('@/components/Providers', () => ({ useSession: () => ({ data: null }) }));
vi.mock('@/components/rmh-research/Composer', () => ({ Composer: () => null }));

const { SheetFoot } = await import('@/components/rmh-research/sheet-chrome');
const { NCBI_COPYRIGHT_URL, NCBI_DISCLAIMER_URL, SOURCE_IDS, SOURCES } = await import('@/lib/rmh-research/scholar/sources');

const out = renderToString(createElement(SheetFoot)).replace(/<!-- -->/g, '');

describe('the sheet foot', () => {
  it('names every source, linked to its home', () => {
    for (const id of SOURCE_IDS) {
      expect(out).toContain(`href="${SOURCES[id].home}"`);
      expect(out).toContain(SOURCES[id].name);
    }
  });

  it('carries the NCBI line with both its links, and the arXiv sentence', () => {
    expect(out).toContain('PubMed records come from the U.S. National Library of Medicine.');
    expect(out).toContain(`href="${NCBI_DISCLAIMER_URL}"`);
    expect(out).toContain(`href="${NCBI_COPYRIGHT_URL}"`);
    expect(out).toContain('Thank you to arXiv for use of its open access interoperability.');
  });

  it('links the sources page', () => {
    expect(out).toContain('href="/rmh-research/sources"');
  });

  it('names no source the site does not use', () => {
    expect(out.toLowerCase()).not.toContain('unpay' + 'wall');
    expect(out.toLowerCase()).not.toContain('semantic scholar');
  });
});
