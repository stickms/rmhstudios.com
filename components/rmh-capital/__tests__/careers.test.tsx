// @vitest-environment node
/**
 * The careers page and the not-found page, as the server sends them: plain headings, the programmes and the
 * recruiting process as stacks, the one apply action, and no satire notice in the body.
 */
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => {
      let out = o?.defaultValue ?? _k;
      for (const [k, v] of Object.entries(o ?? {})) out = out.replaceAll(`{{${k}}}`, String(v));
      return out;
    },
    i18n: { language: 'en' },
  }),
}));

interface MockLinkProps {
  to: string;
  params?: Record<string, string>;
  children?: ReactNode;
  search?: { type?: string; program?: string };
  [attr: string]: unknown;
}
function linkProps({ to, params, search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return {
    ...rest,
    href:
      to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
      (search?.type ? `?type=${encodeURIComponent(search.type)}` : '') +
      (search?.program ? `?program=${encodeURIComponent(search.program)}` : ''),
  };
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    (p: MockLinkProps) =>
      createElement(Comp, linkProps(p)),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/careers' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: CareersPage } = await import('../CareersPage');
const { CapitalNotFoundPage } = await import('../StatusPage');

const html = (node: ReactNode) => renderToString(node);
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ');
/** The visible text of every h1, h2 and h3, in order. */
const headings = (s: string) =>
  [...s.matchAll(/<(h[123])\b[^>]*>([\s\S]*?)<\/\1>/g)].map((m) => text(m[2]!).trim());

describe('careers page', () => {
  const out = html(createElement(CareersPage));
  const page = out.slice(0, out.indexOf('data-rc-end-panel'));
  /** The visible text of the page's own panels: no ticks (axis labels), no hidden text, no alt text. */
  const visible = text(
    page
      .slice(0, page.lastIndexOf('<footer'))
      .replace(/<span class="rc-tick[^"]*"[^>]*>[\s\S]*?<\/span>/g, ' ')
      .replace(/<span class="rc-visually-hidden">[\s\S]*?<\/span>/g, ' '),
  ).trim();

  it('names every section plainly, in order, with one h1', () => {
    const hs = headings(page);
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(hs[0]).toBe('Careers');
    const sections = hs.filter((h) =>
      ['Six places to start', 'Programs', 'What to expect', 'What we offer', 'Apply'].includes(h),
    );
    expect(sections).toEqual(['Six places to start', 'Programs', 'What to expect', 'What we offer', 'Apply']);
    for (const slogan of [/written down/i, /the way in/i, /step by step/i, /ready when you are/i, /\?/, /—/])
      for (const h of hs) expect(h).not.toMatch(slogan);
  });

  it('leads with the one-line claim, the picture and two equal doors to the apply action', () => {
    expect(text(page)).toContain('Start in one of six businesses. Move to another when you are ready.');
    expect(page.match(/<img /g)?.length).toBe(1);
    expect(page).toMatch(/<img [^>]*src="[^"]*photo-careers-1024\.webp"/);
    expect(page).not.toContain('<figcaption');
    const doors = [...page.matchAll(/<a [^>]*class="[^"]*rc-careers-door[^"]*"[^>]*>([\s\S]*?)<\/a>/g)];
    expect(doors).toHaveLength(2);
    expect(text(doors[0]![1]!)).toMatch(/^\s*Students and graduates\s/);
    expect(text(doors[1]![1]!)).toMatch(/^\s*Experienced hires\s/);
    expect(doors[0]![0]).toContain('href="/rmh-capital/careers/apply/students"');
    expect(doors[1]![0]).toContain('href="/rmh-capital/careers/apply/experienced"');
    for (const d of doors) {
      const line = text(d[1]!).trim().split(/\s{1}/);
      expect(line.length).toBeLessThanOrEqual(2 + 15 + 3);
    }
  });

  it('lists the six businesses in arc order, each name a link to its page, one short line each', () => {
    const block = page.slice(page.indexOf('rc-careers-starts'), page.indexOf('rc-careers-progs'));
    const ids = [...block.matchAll(/href="\/rmh-capital\/businesses\/([a-z-]+)"/g)].map((m) => m[1]);
    expect(ids).toEqual([
      'venture-capital',
      'corporate-banking',
      'investment-banking',
      'markets',
      'management-consulting',
      'private-equity',
    ]);
    expect(block).not.toContain('<img');
    for (const m of block.matchAll(/<p class="rc-t-body">([^<]+)<\/p>/g))
      expect(text(m[1]!).trim().split(' ').length).toBeLessThanOrEqual(15);
  });

  it('shows the three programs side by side, each with who it is for, the work and when', () => {
    const block = page.slice(page.indexOf('rc-careers-progs'), page.indexOf('rc-careers-process'));
    expect(block).not.toContain('data-rc-stack');
    expect(headings(block).slice(1)).toEqual(['Students and graduates', 'Experienced hires', 'Engineering']);
    // Each program's name is a link to its application page; two of them preselect their program.
    expect([...block.matchAll(/<a [^>]*href="([^"]+)"/g)].map((m) => m[1])).toEqual([
      '/rmh-capital/careers/apply/students?program=campus',
      '/rmh-capital/careers/apply/experienced',
      '/rmh-capital/careers/apply/students?program=engineering',
    ]);
    for (const label of ['For', 'Work', 'When'])
      expect(block.match(new RegExp(`<dt[^>]*>${label}</dt>`, 'g'))?.length).toBe(3);
    for (const m of block.matchAll(/<dd[^>]*>([^<]+)<\/dd>/g))
      expect(text(m[1]!).trim().split(' ').length).toBeLessThanOrEqual(10);
    expect(text(block)).toContain('Internships start in June');
    expect(text(block)).toContain('The firm’s client record and trading systems');
    expect(text(block)).not.toMatch(/risk/i);
    expect(text(block)).toContain('From September');
  });

  it('numbers the four steps in one row with a duration each, and has no Risk or Compliance interview', () => {
    const block = page.slice(page.indexOf('rc-careers-process'), page.indexOf('rc-careers-close'));
    expect(block).not.toContain('data-rc-stack');
    expect(block.match(/<li class="rc-careers-step"/g)?.length).toBe(4);
    expect(headings(block).slice(1)).toEqual(['1. Application', '2. Case interview', '3. Final interviews', '4. Offer']);
    expect(block.match(/class="rc-t-body rc-careers-long"/g)?.length).toBe(4);
    expect(text(block)).not.toMatch(/in total|seven weeks/i);
    expect(text(page)).not.toMatch(/risk or compliance/i);
  });

  it('offers three things, says the move between businesses once (in the lede) and applies in one sentence', () => {
    const block = page.slice(page.indexOf('rc-careers-close'));
    expect(block.match(/<dt[^>]*>(Pay|Training|Responsibility)<\/dt>/g)?.length).toBe(3);
    expect(block).not.toContain('Mobility');
    expect(text(page)).not.toMatch(/or office|first year/i);
    expect(text(page).match(/move to another/gi)).toHaveLength(1);
    expect(text(page)).not.toMatch(/one analyst in four|1 in 4|quarter|impact housing/i);
    expect(text(block)).toContain('We reply within three weeks.');
    expect(text(page)).not.toMatch(/Ownership|Six weeks|bonus/);
    expect(text(page)).toContain('Growth equity and affordable housing.');
  });

  it('sets the page title at the page size and every section opener at the section size', () => {
    expect(page).toMatch(/<h1 [^>]*class="[^"]*rc-t-display/);
    expect(page.match(/<h2 [^>]*class="[^"]*rc-t-section/g)).toHaveLength(5);
  });

  it('names the last stop for what it offers', () => {
    expect(page).toContain('data-tick="What we offer"');
    expect(page).toContain('data-tick="Six places to start"');
  });

  it('has no bar graphic, no stack and no index list', () => {
    expect(page).not.toContain('rc-careers-spans');
    expect(page).not.toContain('data-rc-stack');
    expect(page).not.toContain('rc-stack-index');
  });

  it('keeps to 250 words of visible text', () => {
    const words = visible.split(' ').filter(Boolean).length;
    expect(words).toBeLessThanOrEqual(250);
  });

  it('leads every way in to an application page, none to Contact, and has no satire notice in the body', () => {
    expect(page).not.toContain('/rmh-capital/contact');
    const apply = [...page.matchAll(/href="(\/rmh-capital\/careers\/apply\/[a-z]+)(\?[^"]*)?"/g)];
    // Two doors, three program names, two buttons on the last screen.
    expect(apply).toHaveLength(7);
    const close = page.slice(page.indexOf('rc-careers-close'));
    expect(close).toMatch(/href="\/rmh-capital\/careers\/apply\/students"[^>]*>[\s\S]*?Students/);
    expect(close).toMatch(/href="\/rmh-capital\/careers\/apply\/experienced"[^>]*>[\s\S]*?Experienced hires/);
    expect(page).not.toContain('rc-notice');
    expect(text(page)).not.toMatch(/work of (fiction|satire)/i);
  });

  it('writes large headings in ink only through <Ink>', () => {
    for (const id of [
      'rc-careers-title',
      'rc-careers-starts-title',
      'rc-careers-progs-title',
      'rc-careers-process-title',
      'rc-careers-offer-title',
      'rc-careers-apply-title',
    ])
      expect(page).toMatch(
        new RegExp(`<h[12] [^>]*class="rc-shift rc-ink[^"]*"[^>]*id="${id}"|<h[12] [^>]*id="${id}"[^>]*class="rc-shift rc-ink`),
      );
  });
});

describe('not-found page', () => {
  const out = html(createElement(CapitalNotFoundPage));
  const page = out.slice(0, out.indexOf('data-rc-end-panel'));

  it('says what happened in a plain heading and links home and to Insights', () => {
    expect(headings(page)[0]).toBe('Page not found');
    expect(text(page)).not.toContain('Off the chart');
    expect(page).toMatch(/<a [^>]*href="\/rmh-capital"[^>]*>[\s\S]*?Home page/);
    expect(page).toMatch(/<a [^>]*href="\/rmh-capital\/insights"[^>]*>[\s\S]*?Insights/);
  });

  it('names the six businesses under the arc, each a link to its page', () => {
    expect(page.match(/href="\/rmh-capital\/businesses\/[a-z-]+"/g)?.length).toBe(6);
  });

  it('holds no drawing: the 3D ribbon is gone and nothing sits beside the heading', () => {
    expect(page).not.toContain('data-rc-scene');
    expect(page).not.toContain('rc-status-ribbon');
  });
});
