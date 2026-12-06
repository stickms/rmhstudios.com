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
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), matchMedia: vi.fn() }, ScrollTrigger: {} }));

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

  it('platform: renders every product chapel with its anchor', async () => {
    const html = await render('../PlatformPage');
    for (const id of ['colocation', 'bare-metal', 'accelerated', 'storage', 'resilience']) {
      expect(html).toContain(`id="${id}"`);
    }
  });

  it('network: renders the full latency matrix', async () => {
    const html = await render('../NetworkPage');
    expect(text(html)).toContain('214');
    expect(text(html)).toContain('328');
    expect(html).toMatch(/aria-pressed/);
  });

  it('power, cooling, sustainability, SLA and tour render their headings', async () => {
    for (const page of ['../PowerPage', '../CoolingPage', '../SustainabilityPage', '../SlaPage', '../TourPage']) {
      const html = await render(page);
      expect(html, page).toMatch(/<h1/);
      expect(text(html).length, page).toBeGreaterThan(400);
    }
  });

  it('cooling: prints every pane figure so colour never carries the reading alone', async () => {
    const html = await render('../CoolingPage');
    expect(html).toContain('role="table"');
    expect((html.match(/role="cell"/g) ?? []).length).toBeGreaterThanOrEqual(72);
  });

  it('SLA: the calculator renders a native, labelled input', async () => {
    const html = await render('../SlaPage');
    expect(html).toMatch(/<input[^>]+type="number"/);
    expect(html).toMatch(/<label[^>]+for=/);
  });

  it('contact: preselects the desk from the intent', async () => {
    const html = await render('../ContactPage', { initialIntent: 'Site tour' });
    expect(html).toMatch(/<option[^>]+selected=""[^>]*>Site tour<\/option>|<option[^>]*value="Site tour"[^>]*selected/);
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
    }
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
