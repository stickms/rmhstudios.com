// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { ARCHIVE_STATS } from '@/lib/rmh-research/catalog';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, params, children, className }: { to: string; params?: Record<string, string>; children?: unknown; className?: string }) =>
    createElement('a', { href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? ''), className }, children as never),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-research' } }),
  getRouteApi: () => ({ useParams: () => ({}) }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const html = async (file: string) => renderToString(createElement((await import(file)).default));

describe('the methods routing slip', () => {
  it('server-renders every stamp, both referees, the five checks and the link to the r-index', async () => {
    const out = await html('../MethodsPage');
    expect(out).toContain('Routing slip');
    for (const w of ['RECEIVED', 'REFEREED', 'ANSWERED', 'ADMITTED', 'MEASURED']) expect(out).toContain(w);
    expect(out).toContain('Referee A');
    expect(out).toContain('Referee B');
    expect(out.match(/class="mt-tick"/g)).toHaveLength(5);
    expect(out).toContain('href="/rmh-research/r-index"');
    expect(out).toContain(`${ARCHIVE_STATS.papers} papers`);
  });
  it('is not armed on the server, so every stamp is pressed in the still path', async () => {
    const out = await html('../MethodsPage');
    expect(out).not.toContain('mt--armed');
    expect(out.match(/class="mt-box is-pressed"/g)).toHaveLength(5);
  });
});

describe('the colophon', () => {
  it('lists every leaf with its tint, the rooms still to join with their face, the two original faces and the credits', async () => {
    const out = await html('../ColophonPage');
    expect(out).toContain('Playfair Display');
    expect(out).toContain('Spectral');
    expect(out.match(/<tr>/g)!.length).toBeGreaterThanOrEqual(14);
    for (const f of ['Sono', 'Gloock', 'Saira Stencil One', 'Roboto Flex', 'Charis SIL']) expect(out).toContain(f);
    expect(out).toContain('Prussian blue');
    // the nine folio leaves list a tint and a figure; none claims a face the site no longer loads
    expect(out).toContain('Every leaf, its tint and its figure');
    for (const f of ['Petrona', 'Crimson Pro', 'Six Caps', 'Syne', 'Encode Sans', 'Rokkitt', 'Forum', 'Libre Caslon Display']) expect(out).not.toContain(f);
  });
});

describe('the psychology deck', () => {
  it('has one card per finding, each with its back, and the credits', async () => {
    const out = await html('../PsychologyPage');
    const cards = out.match(/class="ps-card"/g) ?? [];
    expect(cards.length).toBeGreaterThanOrEqual(15);
    expect(out.match(/class="ps-finding"/g)).toHaveLength(cards.length);
    expect(out).toContain('Image credits');
    expect(out).toContain('href="/rmh-research/fields/psychology"');
  });

  it('gives each card a Rorschach plate that exists on disk, and no two faces repeat', async () => {
    const { existsSync } = await import('node:fs');
    const out = await html('../PsychologyPage');
    const faces = [...out.matchAll(/src="(\/images\/rmh-research\/blots\/(?:plate|wing)-\d+\.webp)"/g)].map((m) => m[1]!);
    expect(faces.length).toBeGreaterThanOrEqual(15);
    const cardFaces = faces.slice(faces.length / 2);
    expect(new Set(cardFaces).size).toBe(cardFaces.length);
    for (const f of new Set(faces)) expect(existsSync(`public${f}`), f).toBe(true);
  });
});
