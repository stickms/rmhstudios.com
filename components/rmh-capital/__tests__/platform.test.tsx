// @vitest-environment node
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) => o?.defaultValue ?? _k,
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, children, ...rest }: { to: string; children?: ReactNode; [k: string]: unknown }) => {
      const { hash: _h, search: _s, params, viewTransition: _v, activeProps: _a, ...attrs } = rest;
      const href = to.replace(/\$(\w+)/g, (_m, k: string) => String((params as Record<string, string> | undefined)?.[k] ?? _m));
      return createElement(Comp, { ...attrs, href }, children);
    },
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/platform' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: PlatformPage } = await import('../PlatformPage');

/** The page's body: everything before the end panel (which alone carries the satire notice). */
const body = (s: string) => s.slice(0, s.indexOf('<footer'));
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/\s+/g, ' ')
    .trim();

describe('the platform page', () => {
  const out = renderToString(createElement(PlatformPage));
  const main = body(out);

  it('names the page "Our platform" once, with one sentence, at every width', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).not.toContain('rc-pl-lead');
    expect(main.match(/We stay with a company from first funding to its sale\./g)?.length).toBe(1);
    expect(text(main)).toContain('Our platform');
  });

  it('lays the six stages out in order as one list, each linking to its business', () => {
    const list = main.slice(main.indexOf('class="rc-pl-stations"'), main.indexOf('</ol>'));
    expect(list.match(/<li /g)?.length).toBe(6);
    const hrefs = [...list.matchAll(/href="([^"]+)"/g)].map((m) => m[1]);
    expect(hrefs).toEqual(
      [
        'venture-capital',
        'corporate-banking',
        'investment-banking',
        'markets',
        'management-consulting',
        'private-equity',
      ].map((id) => `/rmh-capital/businesses/${id}`),
    );
    const stages = [...list.matchAll(/<h3[^>]*>([^<]+)<\/h3>/g)].map((m) => m[1]);
    expect(stages).toEqual([
      'Funding',
      'Credit',
      'Advice',
      'Listing',
      'Operations',
      'Ownership',
    ]);
    for (const line of list.split('<li ').slice(1)) {
      const p = /<p[^>]*>([^<]+)<\/p>/.exec(line)![1]!;
      expect(p.split(/\s+/).length).toBeLessThanOrEqual(15);
    }
  });

  it('puts the name, the sentence and the six stations in one screen-wide panel', () => {
    const life = main.slice(main.indexOf('id="life"'), main.indexOf('id="one-firm"'));
    expect(life).toContain('rc-panel--screen');
    expect(life).toContain('rc-pl-head');
    expect(life).toContain('We stay with a company from first funding to its sale.');
    expect(life.match(/<li /g)?.length).toBe(6);
  });

  it('holds what makes it one firm and three beliefs', () => {
    const tx = text(main);
    expect(tx).toContain('One client record');
    expect(tx).toContain('One team');
    expect(main.match(/class="[^"]*rc-pl-belief[ "]/g)?.length).toBe(3);
  });

  it('sets the title at the page size and both section openers in ink at the section size', () => {
    expect(main).toMatch(/<h1 [^>]*class="[^"]*rc-t-display[^"]*"/);
    for (const id of ['rc-pl-one-h', 'rc-pl-believe-h'])
      expect(main).toMatch(new RegExp(`<h2 [^>]*id="${id}"[^>]*class="rc-shift rc-ink[^"]*rc-t-section|<h2 [^>]*class="rc-shift rc-ink[^"]*rc-t-section[^"]*"[^>]*id="${id}"`));
    expect(main).not.toContain('rc-t-mega');
  });

  it('keeps the three buttons in one row in the second panel', () => {
    const close = main.slice(main.indexOf('id="believe"'));
    expect(close.match(/<a [^>]*class="[^"]*rc-cta/g)?.length).toBe(3);
    expect(close).toContain('rc-pl-actions');
  });

  it('ends the belief panel with Businesses, Team and the 2026 letter, in no panel of their own', () => {
    expect(main).not.toContain('id="next"');
    expect(main).not.toContain('More about the firm');
    const close = main.slice(main.indexOf('id="believe"'));
    for (const href of [
      '/rmh-capital/businesses"',
      '/rmh-capital/team"',
      '/rmh-capital/insights/letter-to-partners-2026"',
    ]) {
      expect(close).toContain(`href="${href}`);
    }
    expect(text(close)).toContain('See our businesses');
  });

  it('keeps to 250 words and leaves out what moved or went', () => {
    const tx = text(main);
    expect(tx.split(' ').length).toBeLessThanOrEqual(250);
    expect(tx).not.toMatch(/will not do|would be wrong|commits us|risk|incentive|allocat|\d+%/i);
    expect(tx).not.toMatch(/work of (fiction|satire)/i);
    expect(tx).not.toContain('—');
    expect(out).not.toContain('<img');
  });
});
