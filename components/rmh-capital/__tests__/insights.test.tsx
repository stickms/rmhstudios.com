// @vitest-environment node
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
vi.mock('@tanstack/react-router', () => ({
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    ({ to, search, hash: _hash, params, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) =>
      createElement(Comp, {
        ...rest,
        href:
          to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
          (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
      }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: '/rmh-capital/insights' } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn(), to: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { default: InsightsPage, columnsOf, PER_COLUMN } = await import('../InsightsPage');
const { ArticlePage, stopsOf } = await import('../ArticlePage');
const { INSIGHT_CATEGORIES, INSIGHT_SLUGS, getInsight } = await import('../content/insights');

const html = (node: ReactNode) => renderToString(createElement(Layout, null, node));
const t = ((_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k) as Parameters<typeof getInsight>[0];
const newestFirst = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((a, b) => b.iso.localeCompare(a.iso));

describe('columnsOf', () => {
  it('sets the pieces after the newest to a column of four, in order', () => {
    expect(PER_COLUMN).toBe(4);
    expect(columnsOf([1, 2, 3, 4, 5, 6, 7])).toEqual([[1, 2, 3, 4], [5, 6, 7]]);
    expect(columnsOf([])).toEqual([]);
  });
});

describe('the insights page', () => {
  const out = html(createElement(InsightsPage));

  it('has one h1, plainly named, and no satire notice in its body', () => {
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toMatch(/<h1 id="rc-ins-title" class="rc-shift rc-ink [^"]*"[^>]*>Insights<\/h1>/);
    // The end panel carries the only notice.
    const track = out.slice(out.indexOf('data-rc-track'), out.indexOf('data-rc-end-panel'));
    expect(track).not.toContain('rc-notice');
    expect(track).not.toMatch(/work of (satire|fiction)/);
  });

  it('offers "All insights" and every subject as glass chips, with counts, none hiding a piece', () => {
    const chips = out.match(/<button [^>]*class="rc-glass rc-glass--chip rc-ins-chip"[^>]*>/g) ?? [];
    expect(chips.length).toBe(INSIGHT_CATEGORIES.length + 1);
    expect(chips.filter((c) => c.includes('aria-pressed="true"')).length).toBe(1);
    expect(chips[0]).toContain('aria-pressed="true"');
    expect(out).toMatch(/All insights<\/span><span class="rc-ins-chip-n">15<\/span>/);
    expect(out).toContain('role="status"');
    // No piece is marked or hidden on the server (the rail's empty chapter name is hidden, and is not a piece).
    expect(out).not.toContain('data-rc-match');
    expect(out).not.toMatch(/<(article|section|div|p)\b[^>]*hidden=""/);
  });

  it('renders every piece once, newest first, the newest large and the rest four to a column', () => {
    let at = -1;
    for (const a of newestFirst) {
      const i = out.indexOf(`id="rc-ins-${a.slug}"`);
      expect(i, a.slug).toBeGreaterThan(at);
      at = i;
      // The title, the timeline's dot, and (for the 2026 letter) the last cell's button.
      expect(out.match(new RegExp(`href="/rmh-capital/insights/${a.slug}"`, 'g'))?.length, a.slug).toBeGreaterThanOrEqual(1);
    }
    expect(out).toMatch(new RegExp(`id="rc-ins-${newestFirst[0]!.slug}" class="rc-ins-card rc-ins-card--lead"`));
    const columns = out.split('rc-ins-col"').slice(1);
    expect(columns.length).toBeGreaterThan(1);
  });

  it('puts the request for the letter in the last column, not a panel of its own', () => {
    const last = out.slice(out.lastIndexOf('rc-ins-col"'));
    expect(last).toContain('class="rc-ins-card rc-ins-letter"');
    expect(last).toContain('href="/rmh-capital/insights/letter-to-partners-2026"');
    expect(last).toContain('Read the letter');
    expect(out.match(/rc-ins-letter"/g)?.length).toBe(1);
  });
});

describe('an article stops', () => {
  it('counts the stops Forward makes: an article that fits one screen is one stop, never Page 1 of 1', () => {
    // Three pages on a screen that shows three: one stop. The rail then reads the date, not a page count.
    expect(stopsOf(3, 3, 2)).toBe(1);
    expect(stopsOf(2, 2, 1)).toBe(1);
    // Four pages, two to a screen, a hop of one page: three stops. A phone (one page, one hop) has one stop a page.
    expect(stopsOf(4, 2, 1)).toBe(3);
    expect(stopsOf(4, 1, 1)).toBe(4);
    // A hop of two pages reaches the last two in two moves from five pages on a screen of three.
    expect(stopsOf(5, 3, 2)).toBe(2);
  });

  it('prints no page count on the server, before the columns are measured', () => {
    const out = html(createElement(ArticlePage, { slug: INSIGHT_SLUGS[0]! }));
    expect(out).not.toMatch(/Page [0-9]+ of [0-9]+/);
  });
});

describe('an article', () => {
  it.each(INSIGHT_SLUGS)('%s: one page of columns, the next article at its end, no notice in the body', (slug) => {
    const out = html(createElement(ArticlePage, { slug }));
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    const body = out.slice(out.indexOf('<article'), out.indexOf('</article>'));
    // Title, dek and byline open the first column; the author is named once.
    const a = getInsight(t, slug);
    // The signed letters name the author again in the signature line.
    expect(body.split(a.author.name).length - 1).toBe(a.signature ? 2 : 1);
    // The next article closes the text, inside the columns.
    expect(body).toMatch(/<nav class="rc-art-next"/);
    expect(body.indexOf('rc-art-next')).toBeGreaterThan(body.lastIndexOf('rc-art-section'));
    expect(body).toContain('href="/rmh-capital/insights"');
    expect(out.match(/rc-art-next"/g)?.length).toBe(1);
    // Every subhead travels with its first paragraph.
    const heads = body.match(/<h2 class="rc-art-h2">/g)?.length ?? 0;
    expect(body.match(/<div class="rc-art-opening"><h2 class="rc-art-h2">[^<]*<\/h2><p>/g)?.length ?? 0).toBe(heads);
    expect(body).not.toContain('rc-notice');
    expect(body).not.toMatch(/work of (satire|fiction)/);
  });
});

describe('read times and the pull quote', () => {
  it('works the read time out from the real word count at about 230 words a minute, at least one', async () => {
    const { readMinutes, getInsight, INSIGHT_SLUGS } = await import('../content/insights');
    const words = (n: number) => Array.from({ length: n }, () => 'word').join(' ');
    expect(readMinutes([{ paras: [words(10)] }])).toBe(1);
    expect(readMinutes([{ paras: [words(230)] }, { heading: 'Two words', paras: [words(228)] }])).toBe(2);
    const t = ((_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k) as Parameters<typeof getInsight>[0];
    for (const s of INSIGHT_SLUGS) {
      const a = getInsight(t, s);
      expect(a.minutes).toBe(readMinutes(a.sections));
      expect(a.minutes).toBeLessThanOrEqual(3);
    }
  });

  it('has no pull quote in the 2026 letter, so says nothing twice', async () => {
    const { getInsight } = await import('../content/insights');
    const t = ((_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k) as Parameters<typeof getInsight>[0];
    const a = getInsight(t, 'letter-to-partners-2026');
    const body = a.sections.flatMap((s) => s.paras).join(' ');
    // The letter has no pull quote: its one claim is said once, in the text.
    expect(a.pull).toBeUndefined();
    expect(body.length).toBeGreaterThan(0);
  });
});
