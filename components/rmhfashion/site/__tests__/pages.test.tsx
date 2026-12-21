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
  return { useTranslation: () => ({ t, i18n: { language: 'en' } }) };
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
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-fashion' } }),
  useRouter: () => ({ invalidate: () => Promise.resolve() }),
  Outlet: () => null,
}));

const { default: HomePage } = await import('../HomePage');
const { default: MaisonPage } = await import('../MaisonPage');
const { default: CollectionsPage } = await import('../CollectionsPage');
const { default: CollectionPage } = await import('../CollectionPage');
const { default: AtelierPage } = await import('../AtelierPage');
const { default: LookbookPage } = await import('../LookbookPage');
const { default: AppointmentsPage } = await import('../AppointmentsPage');
const { default: StudioPage } = await import('../StudioPage');
const { default: Layout } = await import('../Layout');
const { FashionNotFoundPage } = await import('../StatusPage');
const { sceneFor } = await import('../Layout');
const { PLATES, SILKS, ROBE } = await import('../plates');
const { COLLECTION_IDS, ALL_LOOKS } = await import('@/lib/fashion/collections');
const { SWATCHES } = await import('@/lib/fashion/palette');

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
    // The poster is three spans in one h1, so read the heading's text, not its markup.
    const h1 = /<h1[^>]*>(.*?)<\/h1>/s
      .exec(out)?.[1]
      ?.replace(/<[^>]+>/g, ' ')
      .replace(/\s+/g, ' ')
      .trim();
    expect(h1).toBe('Cut from the body outward.');
    // The first screen carries real imagery or drawn garments, never an empty stage.
    expect(out).toContain('class="plate"');
    expect(out).toContain('/rmh-fashion/plates/glaces.webp');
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
    for (const name of ['Galerie des Glaces', 'Petit Trianon', 'Fêtes de nuit', 'Orangerie'])
      expect(out).toContain(name);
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
    for (const title of [
      'Take the measure',
      'Name what it covers',
      'Give it a thickness',
      'Loft the cloth',
      'One place, one thing',
      'Dye it, then poke it',
    ]) {
      expect(out).toContain(title);
    }
  });

  it('appointments: three clocks, the week table and a labelled form that preselects ?salon= and says it sends nothing', () => {
    const out = html(AppointmentsPage, { salon: 'trianon' });
    expectReadable(out);
    expect(out).toContain('<form');
    expect(out).toMatch(/<option[^>]*value="trianon"[^>]*selected/);
    expect(out).toContain('sends nothing anywhere');
    expect(out).toContain('Your name');
    // Complete before any script: three drawn clock faces, each salon's hours in words, and every day in the table.
    expect(out.match(/class="ap-dial"/g)).toHaveLength(3);
    for (const hours of [
      'Tuesday to Saturday, 10:00–19:00',
      'Wednesday to Sunday, 11:00–18:00',
      'Monday to Saturday, 09:00–20:00',
    ]) {
      expect(out).toContain(hours);
    }
    expect(out).toContain('<table');
    for (const day of ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'])
      expect(out).toContain(day);
    // Open or closed is only said once the real time is read, never guessed on the server.
    expect(out).not.toContain('Open now');
    expect(out).toMatch(/aria-pressed="true"[^>]*>[^<]*Chosen for the form below/);
  });

  it('appointments: an unlisted salon falls back to the first', () => {
    const out = html(AppointmentsPage, {});
    expect(out).toMatch(/<option[^>]*value="galerie"[^>]*selected/);
  });

  it('studio: a viewport, the hanger rail with all sixteen looks, and the look name as the heading', () => {
    const out = html(StudioPage, { look: ALL_LOOKS[0]!.id });
    expectReadable(out);
    expect(out).toContain('class="sv-viewport');
    for (const look of ALL_LOOKS) expect(out).toContain(`href="/rmh-fashion/studio?look=${look.id}"`);
    const h1 = (o: string) => /<h1[^>]*>(.*?)<\/h1>/s.exec(o)?.[1];
    expect(h1(out)).not.toBe('The fitting room');
    expect(out).toContain('Dressed in');
    expect(h1(html(StudioPage, {}))).toBe('The fitting room');
    // An unknown look is ignored: the free fitting.
    const free = html(StudioPage, { look: 'no-such-look' });
    expect(h1(free)).toBe('The fitting room');
    expect(free).toContain('Free fitting');
  });

  it('layout and status pages stay inside the maison', () => {
    const out = html(Layout);
    expect(out).toContain('rmhf-root');
    expect(out).toContain('Skip to content');
    expect(out).toContain('Nothing here is for sale.');
    expect(out).not.toContain('fictional');
    expect(out).toContain('href="/"');
    expect(html(FashionNotFoundPage)).toContain('This page was never cut.');
  });

  it('maison: the dye book is twelve real buttons with one tab stop, and the ledger names every dye', () => {
    const out = html(MaisonPage);
    expect(out.match(/class="mf-sw"/g)).toHaveLength(SWATCHES.length);
    expect(out.match(/aria-pressed=/g)).toHaveLength(SWATCHES.length);
    expect(out.match(/tabindex="0"/g)).toHaveLength(1);
    expect(out).toContain('Every outer layer has a second colour underneath.');
    expect(out).toContain(ROBE.src);
  });

  it('a collection: the thickness ladder is a real table, innermost first', () => {
    const out = html(CollectionPage, { id: 'orangerie' });
    expect(out).toContain('<table');
    expect(out).toContain('<th');
    expect(out).toContain('mm');
  });

  it('collections: the plan has one marker link per collection', () => {
    const out = html(CollectionsPage);
    for (const id of COLLECTION_IDS) expect(out).toContain(`href="/rmh-fashion/collections/${id}"`);
  });
});

describe('scenes and assets', () => {
  it('sceneFor gives every page its own palette and an unknown address the status one', () => {
    expect(sceneFor('/rmh-fashion')).toBe('index');
    expect(sceneFor('/rmh-fashion/collections')).toBe('plan');
    expect(sceneFor('/rmh-fashion/maison')).toBe('maison');
    for (const id of COLLECTION_IDS) expect(sceneFor(`/rmh-fashion/collections/${id}`)).toMatch(/^album-/);
    expect(sceneFor('/rmh-fashion/lookbook')).toBe('lookbook');
    expect(sceneFor('/rmh-fashion/atelier')).toBe('atelier');
    expect(sceneFor('/rmh-fashion/appointments')).toBe('board');
    expect(sceneFor('/rmh-fashion/studio/')).toBe('studio');
    expect(sceneFor('/rmh-fashion/nowhere')).toBe('status');
  });

  it('every collection has a plate, a silk swatch, and dimensions for them', async () => {
    const { existsSync } = await import('node:fs');
    const { join } = await import('node:path');
    for (const id of COLLECTION_IDS) {
      expect(PLATES[id].width).toBeGreaterThan(0);
      expect(PLATES[id].height).toBeGreaterThan(0);
      expect(existsSync(join(process.cwd(), 'public', PLATES[id].src)), id).toBe(true);
      expect(existsSync(join(process.cwd(), 'public', SILKS[id])), id).toBe(true);
    }
    expect(existsSync(join(process.cwd(), 'public', ROBE.src))).toBe(true);
  });
});

describe('one scheme', () => {
  it('has no mono face, no gilt and no per-page display face left in the site sheets', async () => {
    const { readFileSync, readdirSync } = await import('node:fs');
    const { join } = await import('node:path');
    const dir = join(process.cwd(), 'components/rmhfashion/site');
    for (const f of readdirSync(dir).filter((n) => n.endsWith('.css'))) {
      const css = readFileSync(join(dir, f), 'utf8');
      expect(css, f).not.toMatch(/DM Mono|Italiana|Tenor Sans|Prata|Yeseva|Rufina|Lustria|Urbanist|#b8893a/i);
    }
  });

});
