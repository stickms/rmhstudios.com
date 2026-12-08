// @vitest-environment node
/**
 * The governance page names each person exactly once (the owner: "names are constantly repeated"), keeps its
 * structure drawing to roles and bodies, and makes the roster's index a drawing whose seats link to the items in
 * order (useTape lights the seat of the item on the reading line through `.rc-stack-index a`).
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
    ({ to, search, hash: _h, viewTransition: _v, activeProps: _a, params: _p, ...rest }: MockLinkProps) =>
      createElement(Comp, { ...rest, href: to + (search?.type ? `?type=${encodeURIComponent(search.type)}` : '') }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/governance' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: GovernancePage } = await import('../GovernancePage');

const out = renderToString(createElement(Layout, null, createElement(GovernancePage)));
const decode = (s: string) =>
  s
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"');
/** Everything in the HTML, attributes included: a name in a tick, a label or a title counts as a repeat. */
const all = decode(out);
const count = (s: string) => all.split(s).length - 1;

const OFFICERS = [
  'Adaeze Okpara',
  'Tomas Lindqvist',
  'Miriam Castellanos',
  'Hana Iwasaki',
  'Yusuf Barakat',
  'Priya Bhattacharya',
  'Nadia Haddad',
  'Samuel Mwangi',
  'Giulia Marchetti',
  'Farid Rahimi',
];
const HEADS = [
  'Beatriz Quintero',
  'Daniel Halvorsen',
  'Ingrid Bergström',
  'Mahmoud Said',
  'Anouk Achterberg',
  'Marco Sandoval',
];

describe('the governance page', () => {
  it.each([...OFFICERS, ...HEADS])('names %s exactly once, in an item heading', (name) => {
    expect(count(name)).toBe(1);
    expect(all).toMatch(new RegExp(`<h3 id="gov-[a-z-]+-name" class="rc-gov-name">${name}</h3>`));
    // The surname alone does not come back either (no "Okpara chairs…" in a rule or a note).
    const surname = name.split(' ').at(-1)!;
    expect(count(surname)).toBe(1);
  });

  it('has one h1, "Governance", and the plain section names', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toMatch(/<h1 id="rc-gov-title"[^>]*>Governance</);
    for (const s of ['Three rules', 'Leadership', 'Executive committee', 'Business heads']) {
      expect(all).toContain(s);
    }
    expect(all).not.toMatch(/Who decides, in order|work of fiction/);
  });

  it('draws the structure once, as roles and bodies, with the control line to the Board', () => {
    expect(count('class="rc-gov-org ')).toBe(1);
    expect(all).not.toContain('rc-gov-figure');
    const drawn = all.slice(all.indexOf('class="rc-gov-org '), all.indexOf('</nav>', all.indexOf('class="rc-gov-org ')));
    for (const s of ['The Board', 'Audit & Risk Committee', 'Chief Executive', 'Risk', 'Legal', 'Compliance']) {
      expect(drawn).toContain(s);
    }
    expect(drawn).toContain('rc-gov-ln--control');
    for (const name of [...OFFICERS, ...HEADS]) expect(drawn).not.toContain(name);
  });

  it('shows the lines of report in the drawing only, not again in the list', () => {
    expect(count('Reports to the Board')).toBe(0);
    expect(count('Risk, Legal and Compliance report to the Chief Executive')).toBe(0);
    expect(count('Everyone from here on reports to the Chief Executive')).toBe(0);
    expect(count('class="rc-gov-to"')).toBe(0);
  });

  it('makes the roster one stack whose index seats link to its sixteen items, in order', () => {
    expect(out).toMatch(/<section id="leadership" class="rc-panel rc-stack rc-stack--column[^"]*rc-gov-roster/);
    const nav = out.slice(out.indexOf('class="rc-stack-index rc-gov-index"'));
    const seats = [...nav.slice(0, nav.indexOf('</nav>')).matchAll(/<a href="#(gov-[a-z-]+)" class="rc-gov-seat/g)].map((m) => m[1]);
    const items = [...out.matchAll(/<article id="(gov-[a-z-]+)" class="rc-stack-item/g)].map((m) => m[1]);
    expect(items).toHaveLength(16);
    expect(seats).toEqual(items);
    // The page's index comes before the stack's generated one, so useTape's index links are the seats.
    expect(out.indexOf('rc-gov-index')).toBeLessThan(out.indexOf('<nav class="rc-stack-index" '));
  });
});
