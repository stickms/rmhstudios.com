// @vitest-environment node
import { readFileSync } from 'node:fs';
import { createElement } from 'react';
import type { ComponentType } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { CAMPUS_IDS } from '@/lib/datacenter/campus-ids';
import { CAMPUSES, TOTAL_MW } from '@/lib/datacenter/campuses';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? k).replace(/\{\{(\w+)\}\}/g, (_, n: string) => String(o?.[n] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    to,
    params,
    hash,
    search,
    children,
    className,
  }: {
    to: string;
    params?: Record<string, string>;
    hash?: string;
    search?: Record<string, string>;
    children?: unknown;
    className?: string;
  }) => {
    let href = to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '');
    if (search) href += `?${new URLSearchParams(search).toString()}`;
    if (hash) href += `#${hash}`;
    return createElement('a', { href, className }, children as never);
  },
  Outlet: () => null,
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-datacenter' } }),
  useRouter: () => ({ invalidate: vi.fn() }),
}));

/** Visible text of server HTML, with React's text separators and tags dropped. */
function text(html: string): string {
  return html
    .replace(/<!-- -->/g, '')
    .replace(/<[^>]+>/g, ' ')
    .replace(/&amp;/g, '&')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, ' ');
}

async function render(path: string, props: Record<string, unknown> = {}): Promise<string> {
  const mod = (await import(path)) as { default: ComponentType<Record<string, unknown>> };
  return renderToString(createElement(mod.default, props));
}

describe('server-rendered pages', () => {
  it('home: names the estate, its figures and every campus page', async () => {
    const html = await render('../HomePage');
    expect(html).toMatch(/<h1/);
    expect(text(html)).toContain(String(TOTAL_MW));
    for (const id of CAMPUS_IDS) expect(html).toContain(`href="/rmh-datacenter/facilities/${id}"`);
    expect(html).toMatch(/href="\/rmh-datacenter\/contact[?"]/);
    // Nothing is hidden for the motion to reveal: SSR is the final state.
    expect(html).not.toMatch(/opacity:\s*0[;"]/);
  });

  it('facilities: lists the six campuses with anchors and links', async () => {
    const html = await render('../FacilitiesPage');
    for (const c of CAMPUSES) {
      expect(html).toContain(`id="${c.id}"`);
      expect(text(html)).toContain(c.code);
      expect(html).toContain(`href="/rmh-datacenter/facilities/${c.id}"`);
    }
  });

  it('facilities: every sheet is complete in the server HTML, with the sort rail and the committed stamp', async () => {
    const html = await render('../FacilitiesPage');
    const body = text(html);
    expect((html.match(/class="fs-sheet"/g) ?? []).length).toBe(CAMPUSES.length);
    expect((html.match(/aria-pressed/g) ?? []).length).toBe(4);
    for (const c of CAMPUSES) {
      expect(body, c.id).toContain(`Committed ${Math.round(c.committed * 100)}%`);
      expect(body, c.id).toContain(c.certs);
    }
    // Drawn at rest: nothing waits for a script to arm the draw-in.
    expect(html).toContain('data-draw="drawn"');
    expect(html).not.toContain('data-draw="armed"');
    expect(body).toContain('Five layers between the road and your cage');
    expect(html).toContain('href="/rmh-datacenter/tour"');
  });

  it('power: four stations, the toggle, the worst campus last, and the CTA with its intent', async () => {
    const html = await render('../PowerPage');
    for (const id of ['train-utility', 'train-ups', 'train-generation', 'train-distribution'])
      expect(html).toContain(`id="${id}"`);
    expect(html).toMatch(/<button[^>]+aria-pressed="false"[^>]*>[\s\S]*Lose the utility/);
    expect(html).toMatch(/role="status"/);
    // Static at rest: a labelled, focusable region until the pinned scrub arms.
    expect(html).toMatch(/tabindex="0"[^>]*role="region"|role="region"[^>]*tabindex="0"/);
    const rows = [
      ...html.matchAll(
        /class="pw-pue-row"[^>]*href="\/rmh-datacenter\/facilities\/([a-z0-9-]+)"|href="\/rmh-datacenter\/facilities\/([a-z0-9-]+)"[^>]*class="pw-pue-row"/g,
      ),
    ].map((m) => m[1] ?? m[2]);
    const byPue = [...CAMPUSES].sort((a, b) => a.pue - b.pue).map((c) => c.id);
    expect(rows).toEqual(byPue);
    expect(text(html)).toMatch(/SIN-01 Singapore worst/);
    expect(html).toMatch(/href="\/rmh-datacenter\/contact\?intent=Sustainability(%20| |\+)reporting"/);
  });

  it('platform: five datasheets in the page, one open, five tabs, the stack of layers', async () => {
    const html = await render('../PlatformPage');
    for (const id of ['colocation', 'bare-metal', 'accelerated', 'storage', 'resilience']) {
      expect(html).toContain(`id="${id}"`);
    }
    const sheets = html.match(/<section[^>]*class="pf-sheet"[^>]*>/g) ?? [];
    expect(sheets.length).toBe(5);
    expect(sheets.filter((x) => /\shidden=""/.test(x)).length).toBe(4);
    expect((html.match(/aria-pressed/g) ?? []).length).toBeGreaterThanOrEqual(5);
    expect(html).toMatch(/role="status"/);
    expect(html).toMatch(/href="\/rmh-datacenter\/sla"/);
  });

  it('network: five stations, the planner, and the full matrix kept in the collapsed table', async () => {
    const html = await render('../NetworkPage');
    expect(text(html)).toContain('214');
    expect(text(html)).toContain('328');
    expect(html).toMatch(/<details/);
    expect(html).toMatch(/role="button"[^>]*aria-pressed|aria-pressed[^>]*role="button"/);
    expect(html).toMatch(/role="status"/);
    expect(html).toMatch(/href="\/rmh-datacenter\/contact\?intent=Peering"/);
  });

  it('power, cooling, sustainability, SLA and tour render their headings', async () => {
    for (const page of ['../PowerPage', '../CoolingPage', '../SustainabilityPage', '../SlaPage', '../TourPage']) {
      const html = await render(page);
      expect(html, page).toMatch(/<h1/);
      expect(text(html).length, page).toBeGreaterThan(400);
    }
  });

  it('cooling: a grid of 72 racks that prints every inlet figure, painted without script', async () => {
    const html = await render('../CoolingPage');
    expect(html).toContain('role="grid"');
    expect((html.match(/role="gridcell"/g) ?? []).length).toBe(72);
    // Roving tabindex: exactly one rack is in the tab order.
    expect((html.match(/role="gridcell" tabindex="0"/g) ?? []).length).toBe(1);
    expect((html.match(/class="co-fig"/g) ?? []).length).toBe(72);
    // The server HTML is the fallback paint: every rack carries its iron colour.
    expect((html.match(/--iron:rgb\(/g) ?? []).length).toBe(72);
    expect((html.match(/aria-pressed/g) ?? []).length).toBe(3);
    expect(html).toMatch(/href="\/rmh-datacenter\/contact\?intent=Accelerated(%20| |\+)compute"/);
    for (const c of CAMPUSES) expect(html).toContain(`href="/rmh-datacenter/facilities/${c.id}"`);
  });

  it('sustainability: one waffle cell per contracted megawatt, São Paulo at 0%, every campus sourced', async () => {
    const html = await render('../SustainabilityPage');
    // Each chart is rendered inline and in the panel, so the cells appear twice.
    expect((html.match(/class="su-cell dc-seg"/g) ?? []).length).toBeGreaterThanOrEqual(TOTAL_MW);
    expect(text(html)).toContain('0%');
    for (const c of CAMPUSES) expect(html).toContain(`href="/rmh-datacenter/facilities/${c.id}"`);
  });

  it('SLA: the calculator renders a native, labelled input and its form', async () => {
    const html = await render('../SlaPage');
    expect(html).toMatch(/<input[^>]+type="number"/);
    expect(html).toMatch(/<input[^>]+type="range"/);
    expect(html).toMatch(/<label[^>]+for=/);
    expect(html).toMatch(/<canvas[^>]+role="img"/);
  });

  it('contact: nine jacks in a radio group, the intent\'s jack plugged and the log book naming its desk', async () => {
    const html = await render('../ContactPage', { initialIntent: 'Site tour' });
    expect(html).toContain('role="radiogroup"');
    expect((html.match(/type="radio"/g) ?? []).length).toBe(9);
    expect(html).toMatch(/<input[^>]*value="Site tour"[^>]*checked=""|<input[^>]*checked=""[^>]*value="Site tour"/);
    expect((html.match(/checked=""/g) ?? []).length).toBe(1);
    expect(text(html)).toContain('Subject Site tour');
    // The submit button belongs to the form it sits beside, not inside.
    expect(html).toMatch(/<button[^>]*type="submit"[^>]*form="ct-form"|<button[^>]*form="ct-form"[^>]*type="submit"/);
    for (const mail of ['capacity', 'noc', 'peering', 'abuse']) expect(html).toContain(`href="mailto:${mail}@rmhdatacenter.com"`);
    expect((html.match(/<dt>/g) ?? []).length).toBeGreaterThanOrEqual(4 + 6 + 4);
  });

  it('tour: eight doors in the server HTML, every one open, with the plan\'s eight ports and the request', async () => {
    const html = await render('../TourPage');
    expect((html.match(/class="tr-door"/g) ?? []).length).toBe(8);
    for (let n = 1; n <= 8; n++) {
      expect(html).toContain(`id="tour-door-${n}"`);
      expect(html).toContain(`href="#tour-door-${n}"`);
    }
    // Nothing is shut for the motion to open: no armed doors, no hidden text, in the server HTML.
    expect(html).not.toContain('data-armed');
    expect(text(html)).toContain('Mantrap');
    expect((html.match(/<img /g) ?? []).length).toBe(8);
    expect(html).toMatch(/href="\/rmh-datacenter\/contact\?intent=Site(%20| |\+)tour"/);
  });
});

describe('campus pages', () => {
  it('each campus renders its own name, code, figures and neighbours', async () => {
    const { CampusPage } = await import('../CampusPage');
    for (const c of CAMPUSES) {
      const html = renderToString(createElement(CampusPage, { id: c.id }));
      const body = text(html);
      expect(body, c.id).toContain(c.code);
      expect(body, c.id).toContain(`${c.megawatts}`);
      expect(body, c.id).toContain(c.pue.toFixed(2));
      // Latency to the other five, never to itself.
      for (const other of CAMPUSES) if (other.id !== c.id) expect(body, `${c.id}→${other.id}`).toContain(other.code);
      expect(html).toContain('href="/rmh-datacenter/facilities"');
      // The page's own accent and the width of its code come from its row.
      expect(html, c.id).toContain(`var(--dcb-c-${c.id.slice(0, 3)})`);
      expect(html, c.id).toMatch(/font-stretch:\d+%/);
    }
    const widths = CAMPUSES.map(
      (c) => /font-stretch:(\d+)%/.exec(renderToString(createElement(CampusPage, { id: c.id })))?.[1],
    );
    expect(new Set(widths).size).toBe(CAMPUSES.length);
  });

  it('the worst renewable share is shown, not hidden: São Paulo carries the grid badge and Frankfurt the heat arrow', async () => {
    const { CampusPage } = await import('../CampusPage');
    expect(renderToString(createElement(CampusPage, { id: 'gru-01' }))).toContain('cm-grid-badge');
    expect(renderToString(createElement(CampusPage, { id: 'ash-01' }))).not.toContain('cm-grid-badge');
    expect(renderToString(createElement(CampusPage, { id: 'fra-03' }))).toContain('cm-heat');
  });
});

describe('contact helpers', () => {
  it('falls back to Colocation for an unknown or missing intent', async () => {
    const { intentFrom } = await import('../ContactPage');
    expect(intentFrom(undefined)).toBe('Colocation');
    expect(intentFrom('nope')).toBe('Colocation');
    expect(intentFrom('Peering')).toBe('Peering');
  });

  it('builds a readable, encoded mailto', async () => {
    const { composeMailto, DESK_EMAIL } = await import('../ContactPage');
    const href = composeMailto({
      name: 'Ada',
      email: 'ada@example.com',
      organisation: 'A&B',
      intent: 'Storage',
      power: '',
      region: 'EU',
      detail: 'Two racks?',
    });
    expect(href.startsWith(`mailto:${DESK_EMAIL}?subject=`)).toBe(true);
    expect(href).toContain(encodeURIComponent('Storage — A&B'));
    const body = decodeURIComponent(href.split('&body=')[1] ?? '');
    expect(body).toContain('Contact: Ada <ada@example.com>');
    expect(body).toContain('Power envelope: —');
    expect(body.endsWith('Two racks?')).toBe(true);
  });
});

describe('contact log book', () => {
  it('writes the same lines the mail carries', async () => {
    const { composeMailto, enquiryLines } = await import('../ContactPage');
    const e = { name: 'Ada', email: 'ada@example.com', organisation: 'A&B', intent: 'Storage', power: '1 MW', region: '', detail: 'x' };
    const body = decodeURIComponent(composeMailto(e).split('&body=')[1] ?? '');
    for (const [k, v] of enquiryLines(e)) expect(body).toContain(`${k}: ${v}`);
  });
});

describe('routes', () => {
  const read = (p: string) => readFileSync(new URL(`../../../app/routes/${p}`, import.meta.url), 'utf8');

  it('the campus route refuses unknown slugs and remounts per campus', () => {
    const src = read('rmh-datacenter/facilities/$campus.tsx');
    expect(src).toMatch(/if \(!isCampusId\(params\.campus\)\) throw notFound\(\)/);
    expect(src).toMatch(/<CampusPage key=\{campus\}/);
  });

  it('every page sets its own canonical, and none sits under the main site shell', () => {
    for (const p of [
      'index',
      'facilities/index',
      'facilities/$campus',
      'platform',
      'network',
      'power',
      'cooling',
      'sustainability',
      'sla',
      'tour',
      'contact',
    ]) {
      const src = read(`rmh-datacenter/${p}.tsx`);
      expect(src, p).toMatch(/buildCanonical\(/);
      expect(src, p).toMatch(/buildMeta\(/);
      expect(src, p).not.toMatch(/SiteShell|PageLayout|components\/ui\//);
    }
    expect(read('rmh-datacenter.tsx')).not.toMatch(/SiteShell|PageLayout/);
  });
});
