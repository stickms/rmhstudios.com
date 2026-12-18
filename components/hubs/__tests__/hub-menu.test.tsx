// @vitest-environment node
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { SERVICES, VENTURES } from '../identities';
import { MENU_DESTINATIONS } from '../menu-data';

// As hubs-render.test.tsx.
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

/** React writes `popoverTarget` camelCase; browsers read it the same. */
const lower = (h: string) => h.replace(/popoverTarget=/g, 'popovertarget=');

/** The escaping React's serializer applies to an attribute. */
const esc = (v: string) => v.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/'/g, '&#x27;').replace(/</g, '&lt;');

/** The panel with this chip: from its opening tag to the next panel (or the end). */
const panelOf = (html: string, chip: string) => {
  const start = html.indexOf(`<div id="hub-panel-${chip}"`);
  expect(start, chip).toBeGreaterThan(-1);
  const next = html.indexOf('<div id="hub-panel-', start + 10);
  return html.slice(start, next > 0 ? next : undefined);
};

describe('the hub panels', () => {
  for (const hub of ['ventures', 'services'] as const) {
    const own = hub === 'ventures' ? VENTURES : SERVICES;
    const other = hub === 'ventures' ? SERVICES : VENTURES;

    it(`on ${hub} has seven triggers and seven panels in order, each panel inside its folder`, async () => {
      const html = lower(await render(hub));
      const triggers = [...html.matchAll(/<button type="button" [^>]*popovertarget="hub-panel-([a-z]+)"[^>]*aria-controls="hub-panel-\1"[^>]*class="mp-trigger[^"]*"/g)].map((m) => m[1]);
      expect(triggers).toEqual(own.map((e) => e.chip));
      const panels = [...html.matchAll(/<div id="hub-panel-([a-z]+)" popover="auto" role="dialog"/g)].map((m) => m[1]);
      expect(panels).toEqual(own.map((e) => e.chip));
      for (const e of own) {
        const at = html.indexOf(`<div id="hub-panel-${e.chip}"`);
        // The panel sits inside its own folder's list item, after the trigger, so focus order carries on from the folder.
        const from = html.indexOf(`popovertarget="hub-panel-${e.chip}"`);
        expect(from, e.chip).toBeGreaterThan(-1);
        expect(from, e.chip).toBeLessThan(at);
        expect(html.slice(from, at), e.chip).not.toContain('</li>');
        expect(html).toContain(`aria-label="${esc(e.name)}"`);
      }
      expect(html).not.toContain('data-slot="morph-menu-trigger"');
    });

    it(`on ${hub} has no header menu, no handler attribute and no destination of the other hub`, async () => {
      const html = lower(await render(hub));
      expect(html).not.toMatch(/\son[a-z]+=/);
      expect(html).not.toContain('hub-menu"');
      for (const e of other) {
        expect(html, e.chip).not.toContain(`hub-panel-${e.chip}`);
        expect(html, e.chip).not.toContain(`<symbol id="hub-wm-${e.chip}"`);
        expect(html, e.chip).not.toContain(`/images/hubs-menu/${e.chip}-`);
      }
    });

    it(`on ${hub} links each panel's first card to its destination, with exactly one arrow`, async () => {
      const html = lower(await render(hub));
      for (const e of own) {
        const panel = panelOf(html, e.chip);
        const first = panel.slice(panel.indexOf('<a '), panel.indexOf('</a>'));
        expect(first, e.chip).toContain(`href="${e.href}"`);
        expect(first).toContain('aria-label="Open '); // the test has no i18n instance, so {{name}} stays
        expect(panel.match(/mp-card__arrow/g), e.chip).toHaveLength(1);
        expect(panel).toContain(`data-chip="${e.chip}"`);
        expect(panel.match(/data-variant="picture"/g)).toHaveLength(2);
        const firstPage = MENU_DESTINATIONS[e.chip].pages[0]!;
        expect(panel.slice(panel.lastIndexOf('<a ')), e.chip).toContain(`href="${firstPage.href}"`);
      }
    });

    it(`on ${hub} defines its own seven wordmark symbols once each`, async () => {
      const html = await render(hub);
      for (const e of own) expect(html.match(new RegExp(`<symbol id="hub-wm-${e.chip}"`, 'g')), e.chip).toHaveLength(1);
    });

    it(`on ${hub} gives every picture its size, lazy and async, with no text`, async () => {
      const html = await render(hub);
      const imgs = [...html.matchAll(/<img [^>]*\/images\/hubs-menu\/[^>]*>/g)].map((m) => m[0]);
      // Rebar & Rutabaga's panel is a collage of the restaurant's own cut-outs (rebar.tsx), not two hubs-menu photos;
      // its pictures are held to the same rules below.
      expect(imgs).toHaveLength(own.filter((e) => e.chip !== 'rebar').length * 2);
      if (own.some((e) => e.chip === 'rebar')) {
        const cuts = [...panelOf(html.toLowerCase(), 'rebar').matchAll(/<img [^>]*>/g)].map((m) => m[0]);
        expect(cuts.length).toBeGreaterThanOrEqual(8);
        imgs.push(...cuts);
      }
      for (const img of imgs) {
        expect(img).toMatch(/src="\/(images\/hubs-menu\/[a-z]+-[ab]-\d+|rebar-rutabaga\/collage\/index\/[a-z-]+(-\d+)?)\.webp"/);
        expect(img).toContain('loading="lazy"');
        expect(img).toContain('decoding="async"');
        expect(img).toMatch(/width="\d+"/);
        expect(img).toMatch(/height="\d+"/);
        expect(img).toContain('alt=""');
      }
    });

    it(`on ${hub} labels every main page`, async () => {
      const html = await render(hub);
      for (const e of own) {
        const panel = panelOf(html, e.chip);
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
