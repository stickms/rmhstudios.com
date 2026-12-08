// @vitest-environment node
/**
 * The journey's first two chapters (journey/OpeningChapter.tsx, journey/FirmChapter.tsx), read from the server HTML of
 * the whole journey: what each holds, and what each must not repeat from the chapters and pages after it.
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
  [attr: string]: unknown;
}
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, params, search: _s, hash: _h, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) =>
      createElement(Comp, { ...rest, href: to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: Journey } = await import('../Journey');

const out = renderToString(createElement(Layout, null, createElement(Journey, {})));
const between = (from: string, to: string) => out.slice(out.indexOf(from), out.indexOf(to));
const opening = between('data-rc-chapter="opening"', 'data-rc-chapter="firm"');
const firm = between('data-rc-chapter="firm"', 'data-rc-chapter="businesses"');
/** Text a reader sees: tags out, entities decoded enough for the copy we check. */
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');
const count = (s: string, re: RegExp) => s.match(re)?.length ?? 0;
const ticks = (s: string) => [...s.matchAll(/data-tick="([^"]*)"/g)].map((m) => m[1]);

describe('the opening', () => {
  it('is one screen: the only h1 in ink, one sentence, two ways in, a picture and one figure', () => {
    expect(opening.length).toBeGreaterThan(0);
    expect(count(out, /<h1[\s>]/g)).toBe(1);
    expect(opening).toMatch(
      /<h1 id="rc-home-title" class="rc-shift rc-ink[^"]*"[^>]*>Capital, advisory, and intelligence across the full company arc/,
    );
    expect(count(opening, /data-rc-panel=""/g)).toBe(1);
    expect(ticks(opening)).toEqual(['Overview']);
    // The picture of people at work, loaded eagerly, with alt text and no caption.
    expect(opening).toMatch(/<img class="rc-plate"[^>]*src="\/rmh-capital\/plates\/photo-opening-1024.webp"/);
    expect(opening).toMatch(/alt="Two colleagues in silhouette at a tall office window[^"]*"[^>]*loading="eager"/);
    expect(opening).not.toMatch(/<figcaption/);
    // The one firm-level figure: the deals' amounts are said once, in the Deals chapter.
    expect(count(opening, /class="rc-home-fig"/g)).toBe(1);
    const s = text(opening);
    expect(s).toContain('20+');
    for (const f of ['$955 billion', '$35 million']) expect(s).not.toContain(f);
    // Two ways in, along the tape: the firm and the deals.
    expect(opening).toMatch(/href="\/rmh-capital\/firm"[^>]*>(?:(?!<\/a>)[\s\S])*Our firm/);
    expect(opening).toMatch(/href="\/rmh-capital\/deals"[^>]*>(?:(?!<\/a>)[\s\S])*Our deals/);
    expect(count(opening, /<a /g)).toBe(2);
  });

  it('does not tease the chapters and pages that follow', () => {
    const s = text(opening);
    expect(opening).not.toContain('rc-ticket');
    expect(opening).not.toContain('rc-notice');
    expect(opening).not.toContain('rc-arc');
    expect(s).not.toMatch(/work of fiction|matter of record/i);
    expect(s).not.toContain('Six businesses, from the first cheque to the last sale.');
    expect(s).not.toContain('How the firm is run');
    for (const page of ['strategy', 'history', 'governance', 'careers', 'insights', 'contact', 'businesses/'])
      expect(opening).not.toContain(`href="/rmh-capital/${page}`);
  });
});

describe('the firm', () => {
  it('runs in four plainly named screens: the firm, the platform, the principles, how the firm is run', () => {
    expect(firm).toMatch(/<h2 id="rc-firm-title" class="rc-shift rc-ink[^"]*"[^>]*>A firm built around the client\./);
    // The lead, the stack's four items, the principles, people and further reading.
    expect(ticks(firm)).toEqual([
      'The firm',
      'The platform',
      'One client record',
      'One risk framework',
      'One incentive',
      'The three together',
      'Our principles',
      'How the firm is run',
    ]);
    expect(firm).toMatch(/<img class="rc-plate"[^>]*src="\/rmh-capital\/plates\/photo-firm-1024.webp"/);
    expect(firm).toMatch(/alt="Three people in silhouette talking at a high table[^"]*"[^>]*loading="lazy"/);
    const s = text(firm);
    for (const h of ['The platform', 'Our principles', 'How the firm is run']) expect(s).toContain(h);
    // The links to read next are names only: no heading above them.
    expect(s).not.toContain('Further reading');
  });

  it('says the lifecycle line and the platform claims once', () => {
    const s = text(opening + firm);
    expect(s).not.toMatch(/first (funding|venture) round|last sale/);
    expect(count(s, /ethics walls/g)).toBe(1);
    expect(s).not.toContain('guarding territory');
    expect(s).not.toContain('over its lifetime');
  });

  it('says the mission once, in one paragraph', () => {
    const s = text(firm);
    expect(count(s, /federation of product lines/g)).toBe(1);
    expect(s).not.toContain('Our mission is');
    expect(count(s, /the other way around/g)).toBe(1);
    expect(s).not.toContain('Mission, continued');
    expect(s).not.toContain('platform thesis');
    expect(s).not.toContain('How the platform compounds');
  });

  it('ends the platform on the joined wires and one sentence, with no link and no count of the businesses', () => {
    const sum = firm.slice(firm.indexOf('id="connector-sum"'), firm.indexOf('</section>', firm.indexOf('id="connector-sum"')));
    // The one drawing lives in the stack's aside, not in the items: three wires, each joining the one line out.
    const aside = firm.slice(firm.indexOf('rc-stack-aside'), firm.indexOf('rc-stack-window'));
    expect(count(aside, /class="rc-firm-wire-join"/g)).toBe(3);
    expect(count(aside, /class="rc-firm-wire-out"/g)).toBe(1);
    expect(aside).toMatch(/<svg[^>]*aria-hidden="true"/);
    expect(count(firm, /<svg/g)).toBe(1);
    expect(firm).not.toContain('rc-cta-arrow');
    expect(count(sum, /<p[\s>]/g)).toBe(1);
    expect(sum).not.toContain('<a ');
    expect(firm).not.toContain('href="/rmh-capital/businesses');
    expect(text(firm)).not.toMatch(/\bsix businesses\b|one relationship\b/i);
  });

  it('lists the six principles on one screen', () => {
    const values = firm.slice(firm.indexOf('class="rc-firm-vals"'));
    for (const v of ['Clients first', 'Risk discipline', 'Intellectual rigor', 'Integrity', 'One firm', 'The long term'])
      expect(values).toContain(`>${v}</h3>`);
    expect(count(values.slice(0, values.indexOf('</ul>')), /<li /g)).toBe(6);
  });

  it('names each officer once and links each further page once, with no contact call', () => {
    const s = text(firm);
    for (const name of ['Yusuf Barakat', 'Hana Iwasaki', 'Farid Rahimi', 'Adaeze Okpara']) expect(count(s, new RegExp(name, 'g'))).toBe(1);
    const journeyTop = opening + firm;
    for (const page of ['governance', 'history', 'strategy', 'careers', 'insights'])
      expect(count(journeyTop, new RegExp(`href="/rmh-capital/${page}"`, 'g'))).toBe(1);
    expect(firm).not.toContain('href="/rmh-capital/contact"');
  });

  it('writes no em dash, middle dot or satire notice in either chapter', () => {
    for (const part of [opening, firm]) {
      expect(text(part)).not.toMatch(/[—·]/);
      expect(part).not.toContain('rc-notice');
    }
  });
});
