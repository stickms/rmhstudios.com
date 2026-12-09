// @vitest-environment node
/**
 * The chrome that is not a page: the end panel, the bottom bar (a glass capsule with one slider), the top bar's glass
 * and the axis names, as the server prints them.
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
const { useAxes } = await import('../chrome/axes');
const { CELL_GAP, CHAPTER_MIN, STOP_MIN, bigStep, cellAtX, cellsOfStops, firstStopOf, fractionOfX, layoutCells, restNear, xOfFraction } =
  await import('../chrome/track');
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
  });

  it('says the legal text in sentences, with no semicolon splice', () => {
    expect(tx).toContain('applicable law and regulation. Nothing herein is investment, legal, or tax advice.');
    expect(tx).not.toMatch(/regulation; nothing/);
  });

  it('prints no column labels: the three lists are named for assistive tech only', () => {
    expect(out).not.toContain('<h2');
    for (const h of ['Firm', 'Record', 'Connect']) expect(out).toContain(`<ul aria-label="${h}">`);
    expect(tx).not.toMatch(/\b(Firm|Record|Connect)\b/);
  });

  it('gives the printed board book a plain name', () => {
    expect(out).toContain('>Board book</a>');
    expect(tx).not.toContain('Operating Atlas');
  });

  it('links each address once', () => {
    const hrefs = [...out.matchAll(/href="([^"]+)"/g)].map((m) => m[1]);
    expect(new Set(hrefs).size).toBe(hrefs.length);
    expect(hrefs).toContain('/rmh-capital/careers');
    expect(hrefs).toContain('/rmh-capital/contact?type=Media');
  });

  it('has one way out, a secondary ledger line, back to RMH Studios', () => {
    const line = out.match(/<a [^>]*class="[^"]*rc-endp-back[^"]*"[^>]*>/g) ?? [];
    expect(line).toHaveLength(1);
    expect(line[0]).toContain('rc-cta--line');
    expect(line[0]).not.toContain('rc-glass');
    expect(line[0]).toContain('href="/"');
    expect(out).toContain('Back to RMH Studios');
  });
});

describe('the rail', () => {
  const out = renderToString(
    createElement(Rail, {
      label: 'US dollars',
      readout: '$50',
      count: '3 / 5',
      onBack: () => {},
      onForward: () => {},
      controls: { current: null },
    }),
  );
  const slider = /<div [^>]*role="slider"[^>]*>/.exec(out)?.[0] ?? '';

  it('is a band that paints nothing, holding one glass capsule', () => {
    expect(out).toMatch(/^<div class="rc-rail" data-rc-ground="paper"/);
    expect(out.match(/class="rc-cap rc-glass rc-glass--capsule"/g)).toHaveLength(1);
    expect(out).not.toContain('rc-glass--bar');
  });

  it('has Back and Forward as round glass buttons at the capsule ends, with the engine hooks', () => {
    expect(out.match(/class="rc-rail-btn rc-glass rc-glass--round"/g)).toHaveLength(2);
    expect(out.indexOf('data-rc-back=""')).toBeLessThan(out.indexOf('role="slider"'));
    expect(out.indexOf('role="slider"')).toBeLessThan(out.indexOf('data-rc-forward=""'));
    expect(out).toMatch(/data-rc-back="" aria-disabled="true" aria-label="Back"/);
    expect(out).toMatch(/data-rc-forward="" aria-disabled="false" aria-label="Forward"/);
  });

  it('keeps the readout hook, and the marker stand-in the engine measures the reading line from', () => {
    // The place is isolated (<bdi>), so a figure keeps its order inside Arabic.
    expect(out).toContain('<span class="rc-cap-read"><bdi data-rc-readout="">$50</bdi></span>');
    expect(out).toContain('<div class="rc-rail-mark" data-rc-mark="" aria-hidden="true"></div>');
  });

  it('keeps the count for the engine, out of sight and out of the tree', () => {
    expect(out).toContain('<span class="rc-visually-hidden" data-rc-count="" aria-hidden="true">3 / 5</span>');
  });

  it('is one slider for assistive tech at every width, and prints no stop count before the tape has measured', () => {
    expect(slider).toContain('aria-label="Page position"');
    expect(slider).toContain('aria-orientation="horizontal"');
    expect(slider).toContain('aria-valuemin="1"');
    // The server's count is a guess the client then changes (a phone has more stops): nothing is printed until the
    // tape has measured, and the slider says it is busy.
    expect(slider).not.toContain('aria-valuemax');
    expect(slider).not.toContain('aria-valuenow');
    expect(slider).toContain('aria-busy="true"');
    expect(slider).toContain('aria-valuetext="$50"');
    expect(slider).toContain('tabindex="0"');
    expect(slider).not.toContain('aria-hidden');
    expect(out.match(/role="slider"/g)).toHaveLength(1);
  });

  it('draws the track as one whole line before it is measured, with a dot', () => {
    // One muted line and one travelled line; the client cuts them into cells (chrome/track.ts).
    expect(out.match(/class="rc-cap-seg"/g)).toHaveLength(2);
    expect(out).toContain('class="rc-cap-dot"');
  });

  it('draws no minimap, no crosshair, no marker flag, no axis letters and shows no count', () => {
    for (const gone of ['rc-mm', 'data-rc-minimap', 'rc-cross', 'rc-rail-flag', 'rc-rail-x', 'rc-rail-y', 'rc-rail-axis', 'rc-rail-ticks'])
      expect(out).not.toContain(gone);
    expect(out).not.toContain('data-rc-ylabel');
    expect(out).not.toContain('rc-rail-label');
    // The count's only element is the hidden one.
    expect(out.match(/3 \/ 5/g)).toHaveLength(1);
  });

  it('is the deep capsule on a deep ground', () => {
    const deep = renderToString(
      createElement(Rail, { readout: 'Overview', count: '1 / 2', onBack: () => {}, onForward: () => {}, ground: 'deep' }),
    );
    expect(deep).toMatch(/^<div class="rc-rail" data-rc-ground="deep"/);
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
  it('draws no crosshair, and ends on the end panel above the capsule', () => {
    expect(out).not.toContain('rc-cross');
    expect(out.indexOf('rc-endp')).toBeLessThan(out.indexOf('rc-cap '));
    expect(out).toContain('data-rc-count="" aria-hidden="true">1 / 3<');
    expect(out).not.toContain('aria-valuemax');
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
    expect(axes.deals).toBe('US dollars');
    expect(axes.history).toBe('Year');
    expect(axes.contact).toBe('Longitude');
    expect(axes.insights).toBe('Date published');
    expect(axes.businesses).toBe('Stage of a company');
    expect(axes.firm).toBe('Our firm');
    expect(axes.careers).toBe('Careers');
    expect(axes.team).toBe('Team');
    expect(axes.platform).toBe('Our platform');
  });

  it('carry no slogan or paraphrase', () => {
    const banned = [/step by step/i, /written down/i, /in order/i, /how the firm is built/i, /then the firm/i, /theses/i];
    for (const v of Object.values(axes)) for (const b of banned) expect(v).not.toMatch(b);
  });
});

describe('the track cells', () => {
  const stops = [0, 1600, 3200, 4800];

  it('cuts one cell per rest stop, the borders halfway between neighbours', () => {
    const cells = cellsOfStops(stops, 4800);
    expect(cells).toHaveLength(4);
    expect(cells[0]).toMatchObject({ a: 0 });
    expect(cells[0]!.b).toBeCloseTo(1 / 6);
    expect(cells[1]!.a).toBeCloseTo(1 / 6);
    expect(cells[3]!.b).toBe(1);
    expect(cellsOfStops([0], 4800)).toEqual([]);
    expect(cellsOfStops(stops, 0)).toEqual([]);
  });

  it('keeps every cell at its floor and the track at its length', () => {
    const cells = [
      { id: 'a', label: '', a: 0, b: 0.02 },
      { id: 'b', label: '', a: 0.02, b: 0.5 },
      { id: 'c', label: '', a: 0.5, b: 1 },
    ];
    const laid = layoutCells(cells, 240, CHAPTER_MIN);
    expect(laid[0]!.w).toBe(CHAPTER_MIN);
    for (const c of laid) expect(c.w).toBeGreaterThanOrEqual(CHAPTER_MIN);
    const last = laid[2]!;
    expect(last.x + last.w).toBeCloseTo(240);
    expect(laid[1]!.x).toBeCloseTo(laid[0]!.w + CELL_GAP);
  });

  it('draws a stop cell at 12px or more, and shrinks the floor only when the cells cannot all have it', () => {
    const many = cellsOfStops(Array.from({ length: 12 }, (_, i) => i * 100), 1100);
    const laid = layoutCells(many, 230, STOP_MIN);
    for (const c of laid) expect(c.w).toBeGreaterThanOrEqual(STOP_MIN - 1e-9);
    const crowded = layoutCells(cellsOfStops(Array.from({ length: 40 }, (_, i) => i * 100), 3900), 230, STOP_MIN);
    expect(crowded.at(-1)!.x + crowded.at(-1)!.w).toBeCloseTo(230);
  });

  it('maps the tape to the track and back, one to one inside a cell', () => {
    const laid = layoutCells(cellsOfStops(stops, 4800), 300, STOP_MIN);
    expect(xOfFraction(laid, 0)).toBe(0);
    expect(xOfFraction(laid, 1)).toBeCloseTo(300);
    for (const f of [0.05, 0.3, 0.5, 0.77, 0.95]) expect(fractionOfX(laid, xOfFraction(laid, f))).toBeCloseTo(f, 5);
    // The cell under a press is the stop nearest to it.
    expect(cellAtX(laid, laid[2]!.x + 1)).toBe(2);
  });

  it('settles a press or a let-go drag on the nearest rest stop, never between', () => {
    expect(restNear(stops, 1000)).toBe(1600);
    expect(restNear(stops, 700)).toBe(0);
    expect(restNear(stops, 99999)).toBe(4800);
    expect(restNear([], 123)).toBe(123);
  });

  it('takes the larger step of three stops, and the first stop where a chapter is read', () => {
    expect(bigStep(stops, 0, 1)).toBe(4800);
    expect(bigStep(stops, 3200, -1)).toBe(0);
    expect(bigStep([0, 100, 200, 300, 400, 500, 600], 100, 1)).toBe(400);
    // a chapter that starts at 7200 with the reading line 480px in is read from the stop at 7200
    expect(firstStopOf([0, 4000, 5600, 7200, 8800], 7200, 480)).toBe(7200);
    expect(firstStopOf([0, 4000, 5600, 7200, 8800], 4000, 480)).toBe(4000);
    expect(firstStopOf([0, 14922, 16522], 15348, 426)).toBe(14922);
  });
});
