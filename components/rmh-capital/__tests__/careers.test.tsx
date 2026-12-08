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
  search?: { type?: string };
  [attr: string]: unknown;
}
function linkProps({ to, params, search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return {
    ...rest,
    href:
      to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
      (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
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

  it('names every section plainly, in order, with one h1', () => {
    const hs = headings(page);
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(hs[0]).toBe('Careers');
    const sections = hs.filter((h) =>
      ['Programmes', 'Our recruiting process', 'What we offer', 'Apply'].includes(h),
    );
    expect(sections).toEqual(['Programmes', 'Our recruiting process', 'What we offer', 'Apply']);
    for (const slogan of [/written down/i, /the way in/i, /step by step/i, /ready when you are/i, /\?/, /—/])
      for (const h of hs) expect(h).not.toMatch(slogan);
  });

  it('shows a picture of people at work on the lead, with alt text and no caption', () => {
    expect(page.match(/<img /g)?.length).toBe(1);
    expect(page).toMatch(/<img [^>]*src="[^"]*photo-careers-1024\.webp"/);
    expect(page).toMatch(/<img [^>]*alt="A person in a suit striding across[^"]+"/);
    expect(page).not.toContain('<figcaption');
  });

  it('lays the programmes out as a stack of three, each for whom, what you do and when to apply', () => {
    const stack = page.slice(page.indexOf('id="programmes"'), page.indexOf('id="process"'));
    expect(stack).toContain('data-rc-stack="column"');
    expect(stack.match(/data-rc-item=""/g)?.length).toBe(3);
    for (const label of ['Who it is for', 'What you do', 'When to apply'])
      expect(stack.match(new RegExp(`<dt[^>]*>${label}</dt>`, 'g'))?.length).toBe(3);
  });

  it('numbers the four recruiting steps and says how long each takes', () => {
    const stack = page.slice(page.indexOf('id="process"'), page.indexOf('rc-careers-close'));
    expect(stack.match(/data-rc-item=""/g)?.length).toBe(4);
    const steps = headings(stack).slice(1);
    expect(steps).toEqual(['1. Application', '2. Case interview', '3. Final interviews', '4. Offer']);
    expect(stack.match(/<dt[^>]*>How long<\/dt>/g)?.length).toBe(4);
  });

  it('draws the career spans once, in the programmes aside, as decoration', () => {
    const stack = page.slice(page.indexOf('id="programmes"'), page.indexOf('id="process"'));
    expect(page.match(/class="rc-careers-spans"/g)?.length).toBe(1);
    expect(stack).toMatch(/<div class="rc-careers-spans" aria-hidden="true">/);
    expect(stack.match(/class="rc-careers-span-ink"/g)?.length).toBe(3);
  });

  it('names the offer region once: the panel holds the label, not a second section', () => {
    expect(page.match(/aria-labelledby="rc-careers-offer-title"/g)?.length).toBe(1);
  });

  it('carries one apply action, and no satire notice in the body', () => {
    expect(page.match(/href="\/rmh-capital\/contact\?type=Careers"/g)?.length).toBe(1);
    expect(page).not.toContain('rc-notice');
    expect(text(page)).not.toMatch(/work of (fiction|satire)/i);
  });

  it('writes large headings in ink only through <Ink>', () => {
    for (const id of ['rc-careers-title', 'rc-careers-progs-title', 'rc-careers-process-title', 'rc-careers-offer-title'])
      expect(page).toMatch(new RegExp(`<h[12] [^>]*class="rc-shift rc-ink[^"]*"[^>]*id="${id}"|<h[12] [^>]*id="${id}"[^>]*class="rc-shift rc-ink`));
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

  it('holds one drawing: the arc, and no second mark beside the heading', () => {
    expect(page.match(/data-rc-scene="/g)).toEqual(['data-rc-scene="']);
    expect(page).toContain('data-rc-scene="arc"');
  });
});
