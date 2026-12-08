// @vitest-environment node
/**
 * The chrome that is not a page: the end panel, the rail (with the minimap and the crosshair), the top bar's glass and
 * the axis names, as the server prints them.
 */
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const t = (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
  let out = o?.defaultValue ?? _k;
  for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
  return out;
};
vi.mock('react-i18next', () => ({ useTranslation: () => ({ t, i18n: { language: 'en' } }) }));
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, hash: _h, search, viewTransition: _v, activeProps: _a, ...rest }: Record<string, unknown>) =>
      createElement(Comp, {
        ...rest,
        href: `${String(to)}${(search as { type?: string } | undefined)?.type ? `?type=${encodeURIComponent((search as { type: string }).type)}` : ''}`,
      }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) => select({ location: { pathname: '/rmh-capital' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { EndPanel, END_STOPS } = await import('../chrome/EndPanel');
const { Rail } = await import('../chrome/Rail');
const { TopBar } = await import('../chrome/TopBar');
const { useAxes, axisIsQuantity } = await import('../chrome/axes');
const { Tape } = await import('../tape/Tape');
const { Panel } = await import('../tape/Panel');

const text = (html: string) =>
  html
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');

describe('the end panel', () => {
  const out = renderToString(createElement(EndPanel));
  const tx = text(out);

  it('is one deep screen, the one footer, and one stop', () => {
    expect(END_STOPS).toBe(1);
    expect(out).toMatch(/^<footer [^>]*class="rc-panel rc-panel--screen rc-tone-deep rc-endp"/);
    expect(out).toContain('role="contentinfo"');
    expect(out).toContain('data-rc-end-panel=""');
  });

  it('sets the wordmark in ink beside the 3D hexagon, whose still is the flat mark', () => {
    expect(out).toMatch(/<div class="rc-endp-word-row"><div class="rc-scene rc-scene--square rc-endp-hex"[^>]*data-rc-scene="hex"/);
    expect(out).toContain('rc-hex-still');
    expect(out).toMatch(/<p [^>]*class="[^"]*rc-end-word[^"]*"[^>]*><span>RMH<\/span> <span>Capital<\/span><\/p>/);
    // Decorative: the wordmark names the firm, the mark is not an image of its own.
    expect(out).not.toMatch(/data-rc-scene="hex"[^>]*role="img"/);
  });

  it('carries the motto, the index, the disclaimer, the satire notice and the copyright, each once', () => {
    expect(tx.match(/Capital at every scale\./g)).toHaveLength(1);
    expect(tx.match(/work of satire/g)).toHaveLength(1);
    expect(tx.match(/does not constitute an offer/g)).toHaveLength(1);
    expect(tx.match(/All rights reserved/g)).toHaveLength(1);
    for (const h of ['Firm', 'Record', 'Connect']) expect(out).toContain(`<h2 class="rc-endp-h rc-t-small">${h}</h2>`);
  });

  it('links each address once', () => {
    const hrefs = [...out.matchAll(/href="([^"]+)"/g)].map((m) => m[1]);
    expect(new Set(hrefs).size).toBe(hrefs.length);
    expect(hrefs).toContain('/rmh-capital/careers');
    expect(hrefs).toContain('/rmh-capital/contact?type=Media');
  });

  it('has one way out, the hero glass control, back to RMH Studios', () => {
    const solid = out.match(/<a [^>]*class="[^"]*rc-glass--solid[^"]*"[^>]*>/g) ?? [];
    expect(solid).toHaveLength(1);
    expect(solid[0]).toContain('href="/"');
    expect(out).toContain('Back to RMH Studios');
  });
});

describe('the rail', () => {
  const out = renderToString(
    createElement(Rail, {
      label: 'US dollars, log scale',
      readout: '$50',
      count: '1 / 5',
      onBack: () => {},
      onForward: () => {},
      controls: { current: null },
    }),
  );

  it('is glass, with round glass buttons and a glass flag', () => {
    expect(out).toMatch(/^<div class="rc-rail rc-glass rc-glass--bar"/);
    expect(out.match(/class="rc-rail-btn rc-glass rc-glass--round"/g)).toHaveLength(2);
    expect(out).toContain('class="rc-rail-flag rc-glass rc-t-axis" data-rc-readout="">$50<');
  });

  it('holds the minimap: a slider for assistive tech, inert until the tape is measured', () => {
    expect(out).toContain('data-rc-minimap=""');
    const win = /<div class="rc-mm-win rc-glass"[^>]*>/.exec(out)?.[0] ?? '';
    expect(win).toContain('role="slider"');
    expect(win).toContain('aria-label="Page map"');
    expect(win).toContain('aria-valuemin="1"');
    expect(win).toContain('aria-valuenow="1"');
    // Not measured yet on the server: out of the tab order and hidden, never an empty slider.
    expect(win).toContain('tabindex="-1"');
    expect(win).toContain('aria-hidden="true"');
  });

  it('has no row of tick labels of its own: the minimap and the flag name the places', () => {
    expect(out).not.toContain('rc-rail-ticks');
  });
});

describe('a tape', () => {
  const out = renderToString(
    createElement(
      Tape,
      { axis: { label: 'Year' } },
      createElement(Panel, { tick: 'Overview' }, 'One'),
      createElement(Panel, { tick: 'Next' }, 'Two'),
    ),
  );
  it('puts the crosshair over the scroller, hidden from assistive tech, and ends on the end panel', () => {
    expect(out).toContain('<div class="rc-cross" aria-hidden="true"><span class="rc-cross-flag rc-t-axis"></span></div>');
    expect(out.indexOf('rc-endp')).toBeLessThan(out.indexOf('rc-cross'));
    expect(out).toContain('data-rc-count="" aria-hidden="true">1 / 3<');
  });
});

describe('the top bar', () => {
  const out = renderToString(createElement(TopBar));
  it('is glass, with the Menu button a line glass control', () => {
    expect(out).toMatch(/<header class="rc-top rc-glass rc-glass--bar"/);
    expect(out).toContain('class="rc-menu-btn rc-glass rc-glass--line"');
  });
});

describe('the axis names', () => {
  let axes: Record<string, string> = {};
  function Probe() {
    axes = useAxes();
    return null;
  }
  renderToString(createElement(Probe));

  it('name the quantity and its unit where x is one, and the page elsewhere', () => {
    expect(axes.deals).toBe('US dollars, log scale');
    expect(axes.history).toBe('Year');
    expect(axes.contact).toBe('Longitude');
    expect(axes.insights).toBe('Date published');
    expect(axes.businesses).toBe('Stage of a company');
    expect(axes.firm).toBe('The firm');
    expect(axes.careers).toBe('Careers');
    expect(axes.governance).toBe('Governance');
    expect(axes.strategy).toBe('Strategy');
  });

  it('carry no slogan or paraphrase', () => {
    const banned = [/step by step/i, /written down/i, /in order/i, /how the firm is built/i, /then the firm/i, /theses/i];
    for (const v of Object.values(axes)) for (const b of banned) expect(v).not.toMatch(b);
  });

  it('mark which pages measure a quantity, for the menu', () => {
    expect(['businesses', 'deals', 'insights', 'history', 'contact'].every((p) => axisIsQuantity(p as never))).toBe(true);
    expect(['home', 'firm', 'strategy', 'governance', 'careers'].some((p) => axisIsQuantity(p as never))).toBe(false);
  });
});
