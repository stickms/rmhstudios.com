// @vitest-environment node
/**
 * RMH Fashion's pages render complete, readable server HTML: every page's text and links are there before any
 * script runs, nothing is inert or hidden, and every look's words exist.
 */
import { createElement } from 'react';
import type { ComponentType } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => {
  const t = (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
    (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? ''));
  return { useTranslation: () => ({ t }) };
});
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    search,
    hash,
    children,
    className,
  }: {
    to: string;
    params?: Record<string, string>;
    search?: Record<string, string>;
    hash?: string;
    children?: unknown;
    className?: string;
  }) => {
    const path = to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '');
    const q = search && Object.keys(search).length ? `?${new URLSearchParams(search)}` : '';
    return createElement('a', { href: `${path}${q}${hash ? `#${hash}` : ''}`, className }, children as never);
  },
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-fashion' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { default: HomePage } = await import('../HomePage');
const { default: MaisonPage } = await import('../MaisonPage');
const { default: CollectionsPage } = await import('../CollectionsPage');
const { default: CollectionPage } = await import('../CollectionPage');
const { default: AtelierPage } = await import('../AtelierPage');
const { default: LookbookPage } = await import('../LookbookPage');
const { default: AppointmentsPage } = await import('../AppointmentsPage');
const { default: Layout } = await import('../Layout');
const { FashionNotFoundPage } = await import('../StatusPage');
const { COLLECTION_IDS, ALL_LOOKS } = await import('@/lib/fashion/collections');

const html = (c: ComponentType<never>, props: Record<string, unknown> = {}) =>
  renderToString(createElement(c as ComponentType<Record<string, unknown>>, props));

function expectReadable(out: string) {
  // Genie's empty, aria-hidden slice overlay is the one `inert` element server HTML may carry.
  expect(out.replace(/<div[^>]*vfx-genie-slices[^>]*><\/div>/g, '')).not.toContain('inert');
  expect(out).not.toMatch(/style="[^"]*(opacity:\s*0|visibility:\s*hidden)/);
}

describe('server HTML', () => {
  it('home: the name, the house rule, the thickness rule, four collection links and the close', () => {
    const out = html(HomePage);
    expectReadable(out);
    expect(out).toContain('RMH Fashion');
    expect(out).toContain('Cut from the body outward.');
    expect(out).toContain('Layering is a distance, not a stacking order.');
    for (const id of COLLECTION_IDS) expect(out).toContain(`href="/rmh-fashion/collections/${id}"`);
    expect(out).toContain('46 mm');
    expect(out).toContain('href="/rmh-fashion/appointments"');
  });

  it('maison: the three rules and counts taken from the wardrobe', () => {
    const out = html(MaisonPage);
    expectReadable(out);
    expect(out).toContain('The body comes first.');
    expect(out).toContain('Thickness is the order of dressing.');
    expect(out).toContain('One place holds one thing.');
    expect(out).toContain('The body has 16 places');
  });

  it('collections: every collection and every look on the runway', () => {
    const out = html(CollectionsPage);
    expectReadable(out);
    for (const name of ['Galerie des Glaces', 'Petit Trianon', 'Fêtes de nuit', 'Orangerie']) expect(out).toContain(name);
    for (const look of ALL_LOOKS) expect(out).toContain(`#${look.id}"`);
  });

  it('a collection: its story and all four looks stacked, each with a studio link', () => {
    for (const id of COLLECTION_IDS) {
      const out = html(CollectionPage, { id });
      expectReadable(out);
      const looks = ALL_LOOKS.filter((l) => out.includes(`id="${l.id}"`));
      expect(looks, id).toHaveLength(4);
      for (const l of looks) expect(out).toContain(`href="/rmh-fashion/studio?look=${l.id}"`);
    }
    const glaces = html(CollectionPage, { id: 'galerie-des-glaces' });
    expect(glaces).toContain('357 panes');
    expect(glaces).toContain('Le Grand Couvert');
  });

  it('every look has its own name, not its id', () => {
    const out = html(LookbookPage);
    expectReadable(out);
    for (const look of ALL_LOOKS) {
      expect(out).toContain(`href="/rmh-fashion/studio?look=${look.id}"`);
      expect(out).not.toContain(`>${look.id}<`);
    }
  });

  it('atelier: six steps, stacked', () => {
    const out = html(AtelierPage);
    expectReadable(out);
    for (const title of ['Take the measure', 'Name what it covers', 'Give it a thickness', 'Loft the cloth', 'One place, one thing', 'Dye it, then poke it']) {
      expect(out).toContain(title);
    }
  });

  it('appointments: a labelled form that preselects ?salon= and says it sends nothing', () => {
    const out = html(AppointmentsPage, { salon: 'trianon' });
    expectReadable(out);
    expect(out).toContain('<form');
    expect(out).toMatch(/<option[^>]*value="trianon"[^>]*selected/);
    expect(out).toContain('sends nothing anywhere');
    expect(out).toContain('Your name');
  });

  it('layout and status pages stay inside the maison', () => {
    const out = html(Layout);
    expect(out).toContain('rmhf-root');
    expect(out).toContain('Skip to content');
    expect(out).toContain('fictional');
    expect(out).toContain('href="/"');
    expect(html(FashionNotFoundPage)).toContain('This page was never cut.');
  });
});
