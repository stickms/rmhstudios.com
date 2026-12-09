// @vitest-environment node
/**
 * The team page: ten committee members (the Chair and CEO first), six business leaders in the Businesses chapter's
 * order, each named once, text only, and the close.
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
  children?: ReactNode;
  search?: { type?: string };
  [attr: string]: unknown;
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, search, hash: _h, viewTransition: _v, activeProps: _a, params, ...rest }: MockLinkProps) =>
      createElement(Comp, {
        ...rest,
        href:
          Object.entries((params as Record<string, string> | undefined) ?? {}).reduce(
            (p, [k, v]) => p.replace(`$${k}`, v),
            to,
          ) + (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
      }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/team' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: TeamPage } = await import('../TeamPage');

const out = renderToString(createElement(Layout, null, createElement(TeamPage)));
const decode = (s: string) =>
  s
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"');
const all = decode(out);
const count = (s: string) => all.split(s).length - 1;

const COMMITTEE = [
  'Adaeze Okpara',
  'Tomas Lindqvist',
  'Miriam Castellanos',
  'Hana Iwasaki',
  'Priya Bhattacharya',
  'Nadia Haddad',
  'Yusuf Barakat',
  'Samuel Mwangi',
  'Giulia Marchetti',
  'Farid Rahimi',
];
const LEADERS = [
  'Mahmoud Said',
  'Ingrid Bergström',
  'Beatriz Quintero',
  'Daniel Halvorsen',
  'Anouk Achterberg',
  'Marco Sandoval',
];
const BUSINESSES = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

const panels = out.match(/<section[^>]*data-rc-panel[^>]*>/g) ?? [];
const screens = panels.filter((p) => p.includes('rc-panel--screen') && !p.includes('data-rc-end-panel'));

describe('the team page', () => {
  it('gives the Chair and CEO a role line that does not repeat her title', () => {
    expect(out).toContain('Leads the firm and its Board.');
    expect(out).not.toContain('Chairs the Operating Committee.');
  });

  it('has one h1, "Team", with its lede directly under it', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toMatch(/<h1 id="rc-team-title"[^>]*>Team<\/h1>\s*<p[^>]*>The people who lead RMH Capital and its six businesses\.<\/p>/);
  });

  it('is two whole-screen panels on a desktop, ticked Operating Committee and Business leaders', () => {
    expect(screens).toHaveLength(2);
    expect(screens[0]).toContain('data-tick="Operating Committee"');
    expect(screens[1]).toContain('data-tick="Business leaders"');
  });

  it.each([...COMMITTEE, ...LEADERS])('names %s once', (name) => {
    expect(count(name)).toBe(1);
  });

  it('lists the committee first, the Chair and CEO at its head, then the leaders in the businesses order', () => {
    const at = [...COMMITTEE, ...LEADERS].map((n) => all.indexOf(n));
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(all).toContain('Chair and CEO');
    expect(all).toContain('Operating Committee');
    expect(all).not.toMatch(/Executive [Cc]ommittee/);
    expect(out.match(/<h2[^>]*>Operating Committee</g)).toHaveLength(1);
    expect(out.match(/<h2[^>]*>Business leaders</g)).toHaveLength(1);
  });

  it('gives each person one role line of 8 words or fewer', () => {
    const roles = [...out.matchAll(/<p class="rc-team-role">([^<]*)</g)].map((m) => decode(m[1]!));
    expect(roles).toHaveLength(16);
    for (const r of roles) expect(r.split(/\s+/).length).toBeLessThanOrEqual(8);
  });

  it('links each business name under its leader, in order, with plain muted titles', () => {
    const hrefs = [...out.matchAll(/href="(\/rmh-capital\/businesses\/[a-z-]+)"/g)].map((m) => m[1]);
    const mine = hrefs.slice(-6);
    expect(mine).toEqual(BUSINESSES.map((b) => `/rmh-capital/businesses/${b}`));
    expect(out).toMatch(/<a [^>]*href="\/rmh-capital\/businesses\/markets"[^>]*>Markets<\/a>/);
    for (const m of out.matchAll(/<p class="rc-team-title">([\s\S]*?)<\/p>/g)) expect(m[1]).not.toContain('<a ');
  });

  it('sets the fifteen people who are not the Chair at one name size and the Chair one step larger', () => {
    expect(out.match(/<h3 class="rc-t-name rc-team-name">/g)).toHaveLength(15);
    expect(out).toMatch(/<h3 class="rc-t-title rc-team-chair-name">Adaeze Okpara<\/h3>/);
    expect(out).toMatch(/<h1 [^>]*class="[^"]*rc-t-display/);
    for (const name of ['Operating Committee', 'Business leaders'])
      expect(out).toMatch(new RegExp(`<h2 [^>]*class="[^"]*rc-t-section[^"]*"[^>]*>${name}<`));
  });

  it('uses one word, cybersecurity', () => {
    expect(all).toContain('cybersecurity');
    expect(all).not.toMatch(/cyber security/i);
  });

  it('has no quotes, no ampersand in a title and none of the old governance material', () => {
    expect(out).not.toContain('<blockquote');
    expect(all).not.toMatch(/ & /);
    expect(all).toContain('President and Chief Operating Officer');
    expect(all).toContain('General Counsel and Chief Legal Officer');
    expect(all).not.toMatch(/Three rules|say no|Audit|Board boxes/);
  });

  it('puts Our platform, History and Contact us in one row of one style under the leaders', () => {
    const row = out.match(/<nav[^>]*rc-team-links[^>]*>.*?<\/nav>/)?.[0] ?? '';
    for (const to of ['/rmh-capital/platform', '/rmh-capital/history', '/rmh-capital/contact']) {
      expect(row).toContain(`href="${to}`);
    }
    expect(row.match(/rc-cta--line/g)).toHaveLength(3);
    expect(out.indexOf('rc-team-links')).toBeGreaterThan(out.indexOf('Marco Sandoval'));
  });
});
