// @vitest-environment node
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { SERVICES, VENTURES } from '../identities';
import { MENU_DESTINATIONS } from '../menu-data';

// As hubs-render.test.tsx, except the shell shows its header slot, where the menu sits.
vi.mock('@/components/feed/PageLayout', () => ({
  PageLayout: ({ title, headerRight, children }: { title: string; headerRight?: React.ReactNode; children: React.ReactNode }) =>
    createElement('main', null, createElement('h1', null, title), headerRight, children),
}));
vi.mock('@/components/shell/NoMargin', () => ({ NoMargin: () => null }));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: { to: string; children: React.ReactNode }) => createElement('a', { href: to, ...rest }, children),
}));

const ALL = [...VENTURES, ...SERVICES];

async function render(hub: 'ventures' | 'services') {
  if (hub === 'ventures') {
    const { VenturesPage } = await import('../VenturesPage');
    return renderToStaticMarkup(createElement(VenturesPage));
  }
  const { ServicesPage } = await import('../ServicesPage');
  return renderToStaticMarkup(createElement(ServicesPage));
}

/** The menu's markup: from its trigger to the end of its panel. */
const menuOf = (html: string) => html.slice(html.indexOf('data-slot="morph-menu-trigger"'), html.indexOf('class="hv"') > 0 ? html.indexOf('class="hv"') : html.indexOf('class="hs"'));
const panelOf = (menu: string, chip: string) => {
  const start = menu.indexOf(`id="hub-menu-${chip}"`);
  expect(start, chip).toBeGreaterThan(-1);
  const next = menu.indexOf('<div id="hub-menu-', start + 10);
  return menu.slice(start, next > 0 ? next : undefined);
};

describe('the hub menu', () => {
  for (const hub of ['ventures', 'services'] as const) {
    it(`on ${hub} lists all 14 destinations, its own group first, each card 1 linking to the destination`, async () => {
      const menu = menuOf(await render(hub));
      const own = hub === 'ventures' ? VENTURES : SERVICES;
      const other = hub === 'ventures' ? SERVICES : VENTURES;
      const rows = [...menu.matchAll(/class="mm-row"[^>]*aria-controls="hub-menu-([a-z]+)"|aria-controls="hub-menu-([a-z]+)"[^>]*class="mm-row"/g)].map((m) => m[1] ?? m[2]);
      expect(rows).toEqual([...own, ...other].map((e) => e.chip));
      for (const e of ALL) {
        const panel = panelOf(menu, e.chip);
        const first = panel.slice(panel.indexOf('<a '), panel.indexOf('</a>'));
        expect(first, e.chip).toContain(`href="${e.href}"`);
        expect(first).toContain('aria-label="Open '); // the test has no i18n instance, so {{name}} stays
        expect(panel.match(/mm-card__arrow/g), e.chip).toHaveLength(1);
        expect(panel).toContain(`data-chip="${e.chip}"`);
        expect(panel.match(/data-variant="picture"/g)).toHaveLength(2);
      }
      // The footer links to the other hub.
      expect(menu).toContain(`href="${hub === 'ventures' ? '/services' : '/ventures'}" class="lq-quiet`);
    });

    it(`on ${hub} defines each wordmark symbol once`, async () => {
      const html = await render(hub);
      for (const e of ALL) expect(html.match(new RegExp(`<symbol id="hub-wm-${e.chip}"`, 'g')), e.chip).toHaveLength(1);
    });

    it(`on ${hub} has no handler attribute and every picture is lazy with its size`, async () => {
      const menu = menuOf(await render(hub));
      expect(menu).not.toMatch(/\son[a-z]+=/);
      const imgs = [...menu.matchAll(/<img [^>]*>/g)].map((m) => m[0]);
      expect(imgs).toHaveLength(ALL.length * 2);
      for (const img of imgs) {
        expect(img).toMatch(/src="\/images\/hubs-menu\/[a-z]+-[ab]-\d+\.webp"/);
        expect(img).toContain('loading="lazy"');
        expect(img).toContain('decoding="async"');
        expect(img).toMatch(/width="\d+"/);
        expect(img).toMatch(/height="\d+"/);
        expect(img).toContain('alt=""');
      }
    });

    it(`on ${hub} labels every main page`, async () => {
      const menu = menuOf(await render(hub));
      for (const e of ALL) {
        const panel = panelOf(menu, e.chip);
        for (const p of MENU_DESTINATIONS[e.chip].pages) {
          expect(panel, `${e.chip}/${p.id}`).toMatch(new RegExp(`<a href="${p.href}">[^<]+</a>`));
        }
      }
    });
  }

  it('keeps every page href unique within its destination and under its root', () => {
    for (const e of ALL) {
      const d = MENU_DESTINATIONS[e.chip];
      const hrefs = d.pages.map((p) => p.href);
      expect(new Set(hrefs).size, e.chip).toBe(hrefs.length);
      expect(new Set(d.pages.map((p) => p.id)).size, e.chip).toBe(d.pages.length);
      for (const h of hrefs) expect(h === d.root || h.startsWith(`${d.root}/`), `${e.chip} ${h}`).toBe(true);
    }
    expect(MENU_DESTINATIONS.rideshare.root).toBe('/rmh-cars');
  });
});
