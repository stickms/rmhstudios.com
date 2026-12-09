// @vitest-environment node
/**
 * The journey's first and last chapters (journey/OpeningChapter.tsx, journey/FirmChapter.tsx), read from the server HTML
 * of the whole journey: what each holds, and what the journey says about risk.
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
const opening = out.slice(out.indexOf('data-rc-chapter="opening"'), out.indexOf('data-rc-chapter="businesses"'));
const endAt = out.lastIndexOf('<footer', out.indexOf('data-rc-end-panel'));
const firm = out.slice(out.indexOf('data-rc-chapter="firm"'), endAt);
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

describe('the journey order', () => {
  it('runs Opening, Businesses, Transactions, Our firm, then the end panel', () => {
    const order = ['opening', 'businesses', 'deals', 'firm'].map((id) => out.indexOf(`data-rc-chapter="${id}"`));
    expect(order.every((i) => i > -1)).toBe(true);
    expect([...order].sort((a, b) => a - b)).toEqual(order);
    expect(out.indexOf('data-rc-end-panel')).toBeGreaterThan(order[3]!);
  });
});

describe('the opening', () => {
  it("is the first site's line over three screens: the only h1 in ink, one sentence, two ways in, a picture, three figures", () => {
    expect(opening.length).toBeGreaterThan(0);
    expect(count(out, /<h1[\s>]/g)).toBe(1);
    // The old opening line, exactly, as one heading.
    expect(opening).toMatch(
      /<h1 id="rc-home-title" class="rc-shift rc-ink rc-home-h1"[^>]*>Capital, advisory, and intelligence across the full company arc<\/h1>/,
    );
    // Three panels, each a rest of the tape (the sentence, the picture, the figures): Overview, At a glance, In numbers.
    expect(count(opening, /data-rc-panel=""/g)).toBe(3);
    expect(count(opening, /data-stop="1"/g)).toBe(3);
    expect(ticks(opening)).toEqual(['Overview', 'At a glance', 'In numbers']);
    expect(opening).toMatch(/<img class="rc-plate"[^>]*src="\/rmh-capital\/plates\/photo-opening-1024.webp"/);
    expect(opening).toMatch(/alt="Two colleagues in silhouette at a tall office window[^"]*"[^>]*loading="eager"/);
    expect(opening).not.toMatch(/<figcaption/);
    // Figures the site itself proves: six businesses, twelve offices, the largest transaction.
    expect(count(opening, /class="rc-home-fig"/g)).toBe(3);
    const s = text(opening);
    expect(s).toContain(
      'RMH Capital is an integrated advisory and financial services platform for founders, boards and investors.',
    );
    expect(s).not.toContain('investment bank');
    expect(s).not.toContain('20+');
    expect(s).toContain('$955');
    expect(s).toContain('Largest transaction advised');
    // Two ways in, along the tape: the businesses and the transactions.
    expect(opening).toMatch(/href="\/rmh-capital\/businesses"[^>]*>(?:(?!<\/a>)[\s\S])*See our businesses/);
    expect(opening).toMatch(/href="\/rmh-capital\/deals"[^>]*>(?:(?!<\/a>)[\s\S])*See transactions/);
    expect(count(opening, /<a /g)).toBe(2);
  });

  it('keys its two buttons anew, so the catalog cannot keep their old text', async () => {
    const { readFileSync } = await import('node:fs');
    const src = readFileSync(new URL('../journey/OpeningChapter.tsx', import.meta.url), 'utf8');
    expect(src).toContain("'ax-home-cta-businesses-r3'");
    expect(src).toContain("'ax-home-cta-transactions-r3'");
    expect(src).not.toMatch(/'ax-home-cta-(businesses|transactions)'/);
    expect(src).toContain("'ax-home-title-r4'");
    expect(src).not.toContain("'ax-home-title-r3'");
  });

  it('does not tease the chapters and pages that follow', () => {
    expect(opening).not.toContain('rc-ticket');
    expect(opening).not.toContain('rc-notice');
    expect(opening).not.toContain('rc-arc');
    expect(text(opening)).not.toMatch(/work of fiction|matter of record|risk/i);
    for (const page of ['platform', 'team', 'history', 'careers', 'insights', 'contact', 'firm'])
      expect(opening).not.toContain(`href="/rmh-capital/${page}`);
  });
});

describe('our firm', () => {
  it('runs in three plainly named screens, the last in two panels, on paper, after the transactions', () => {
    expect(firm).toMatch(/^data-rc-chapter="firm"/);
    expect(out).toMatch(/<div class="rc-chapter rc-tone-paper rc-firm" data-rc-chapter="firm"/);
    // The plain section name at the section-opener size, in ink.
    expect(firm).toMatch(/<h2 id="rc-firm-title" class="rc-shift rc-ink rc-t-section"[^>]*>Who we are</);
    // The stack's tick, then its twelve offices (west to east), then the three panels after it.
    expect(ticks(firm)).toEqual([
      'Who we are',
      'Los Angeles',
      'Chicago',
      'New York',
      'London',
      'Zurich',
      'Tel Aviv',
      'Riyadh',
      'Dubai',
      'Singapore',
      'Hong Kong',
      'Shanghai',
      'Tokyo',
      'Our principles',
      'How the firm is run',
      'Talk to us',
    ]);
    // The pinned side shows the current city's picture: the twelve stand in one box, the first one on (the phone's
    // picture of people at work is not on a desktop).
    expect(firm).not.toContain('photo-firm');
    expect(count(firm, /<img /g)).toBe(12);
    expect(count(firm, /rc-firm-city-plate--on/g)).toBe(1);
    expect(firm).toMatch(
      /<img class="rc-plate rc-firm-city-plate rc-firm-city-plate--on"[^>]*src="\/rmh-capital\/plates\/office-los-angeles-960.webp"[^>]*alt="Downtown Los Angeles at dusk, seen across the city"/,
    );
    expect(firm).toMatch(/<img class="rc-plate rc-firm-city-plate"[^>]*office-tokyo-960.webp"[^>]*alt=""/);
    // On a desktop (what the server renders) "Who we are" is a pinned stack of the twelve offices, west to east, each a
    // row with its name, local time and role; none is told in a sentence, and the globe stands in the stack's head.
    expect(text(firm)).not.toContain('Offices in New York');
    const offices = firm.slice(firm.indexOf('data-rc-stack="scenes"'), firm.indexOf('rc-firm-values'));
    expect(firm).toContain('id="firm-offices"');
    expect(count(offices, /data-rc-item=""/g)).toBe(12);
    expect(count(offices, /<button /g)).toBe(0);
    const cities = ['Los Angeles', 'Chicago', 'New York', 'London', 'Zurich', 'Tel Aviv', 'Riyadh', 'Dubai', 'Singapore', 'Hong Kong', 'Shanghai', 'Tokyo'];
    const roles = ['West Coast', 'Midwest', 'Global headquarters', 'United Kingdom', 'Switzerland', 'Israel', 'Saudi Arabia', 'Gulf', 'Southeast Asia', 'Greater China', 'Mainland China', 'Japan'];
    cities.forEach((city, i) => {
      expect(offices).toMatch(new RegExp(`rc-firm-office-name">${city}<`));
      expect(offices).toMatch(new RegExp(`rc-firm-office-role">${roles[i]}<`));
    });
    expect([...offices.matchAll(/rc-firm-office-name">([^<]*)</g)].map((m) => m[1])).toEqual(cities);
    expect(count(offices, /data-rc-scene="globe"/g)).toBe(1);
    expect(offices.indexOf('data-rc-scene="globe"')).toBeLessThan(offices.indexOf('class="rc-stack-window"'));
    expect(text(firm)).not.toMatch(/whole life|first funding/i);
    // The chapter neither lists nor counts the businesses; the one mention is the plain line under Our platform.
    expect(text(firm).match(/six businesses/gi)).toEqual(['six businesses']);
    expect(text(firm)).toContain('How the six businesses work together.');
    expect(text(firm)).toContain('The firm since 1397.');
    expect(text(firm)).not.toMatch(/Six centuries|One firm, every stage/);
  });

  it('has no careers band and no link to Careers on the first panel', () => {
    const lead = firm.slice(0, firm.indexOf('rc-firm-values'));
    expect(count(firm, /data-rc-panel=""/g)).toBe(4);
    expect(count(firm, /data-rc-stack="scenes"/g)).toBe(1);
    expect(lead).not.toContain('rc-firm-careers');
    expect(text(lead)).not.toMatch(/Careers|Start in one business/);
    // The only links are the stack's own index of the twelve offices (hidden in this stack; the rows are the list).
    expect(count(lead, /<a /g)).toBe(12);
    expect(lead).not.toMatch(/<a [^>]*href="(?!#firm-office-)/);
    expect(firm).not.toContain('href="/rmh-capital/careers"');
  });

  it('lists the six principles, each in fifteen words or fewer, with risk said once', () => {
    const values = firm.slice(firm.indexOf('class="rc-firm-vals"'));
    const list = values.slice(0, values.indexOf('</ul>'));
    for (const v of [
      'Clients first',
      'Risk discipline',
      'Intellectual rigor',
      'Integrity',
      'One firm',
      'The long term',
    ])
      expect(list).toContain(`>${v}</h3>`);
    expect(count(list, /<li /g)).toBe(6);
    for (const m of list.matchAll(/<p class="rc-firm-para">([^<]*)<\/p>/g))
      expect(text(m[1]!).trim().split(' ').length).toBeLessThanOrEqual(15);
    expect(text(list)).toContain('We understand a risk before we take it.');
    // The site's apostrophe is the curly one.
    expect(text(list)).toContain('We measure ourselves by our clients’ results.');
    expect(text(list)).toContain('We keep our clients’ confidences.');
    expect(list).not.toContain("clients'");
    expect(count(text(out), /\brisk/gi)).toBe(2);
  });

  it('says how the firm is run in one paragraph, with four links and no machinery', () => {
    const run = firm.slice(firm.indexOf('rc-firm-people-text'), firm.indexOf('class="rc-firm-close"'));
    expect(text(run)).toContain('Adaeze Okpara chairs the Operating Committee.');
    expect(text(run)).not.toContain('Each business has its own leader');
    // Each row is one link: its name, underlined at rest, and one muted line of six words or fewer.
    const lines = [...run.matchAll(/class="rc-firm-link-line">([^<]*)</g)].map((m) => text(m[1]!).trim());
    expect(lines).toHaveLength(4);
    for (const l of lines) expect(l.split(' ').length).toBeLessThanOrEqual(6);
    for (const page of ['team', 'platform', 'history', 'insights'])
      expect(count(run, new RegExp(`href="/rmh-capital/${page}"`, 'g'))).toBe(1);
    expect(count(run, /<a /g)).toBe(4);
    const s = text(firm);
    expect(s).not.toMatch(/Legal|Compliance|incentive|overrule|ethics walls|Chief Risk|Executive Committee/);
  });

  it('has none of the platform stack, its wires or its officers', () => {
    // The one drawing is the globe's still, in the offices on the first screen.
    expect(count(firm, /<svg/g)).toBe(1);
    expect(firm.indexOf('<svg')).toBeGreaterThan(firm.indexOf('data-rc-stack="scenes"'));
    expect(firm.indexOf('<svg')).toBeLessThan(firm.indexOf('rc-firm-values'));
    for (const gone of ['rc-firm-wire', 'One client record', 'One risk framework', 'One incentive'])
      expect(firm).not.toContain(gone);
    for (const name of ['Yusuf Barakat', 'Hana Iwasaki', 'Farid Rahimi']) expect(text(firm)).not.toContain(name);
  });

  it('closes on the one contact call, and the platform and the strategy have no link to it from the opening', () => {
    const close = firm.slice(firm.indexOf('class="rc-firm-close"'));
    expect(text(close)).toContain('Talk to us.');
    expect(text(close)).toContain('One call reaches every business.');
    expect(close).toMatch(/href="\/rmh-capital\/contact"[^>]*>(?:(?!<\/a>)[\s\S])*Contact us/);
    expect(count(out, /href="\/rmh-capital\/contact"/g)).toBeGreaterThanOrEqual(1);
    expect(count(firm, /href="\/rmh-capital\/contact"/g)).toBe(1);
  });

  it('writes no em dash, middle dot or satire notice in either chapter', () => {
    for (const part of [opening, firm]) {
      expect(text(part)).not.toMatch(/[—·]/);
      expect(part).not.toContain('rc-notice');
    }
  });
});
