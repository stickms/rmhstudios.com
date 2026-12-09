// @vitest-environment node
import { createElement } from 'react';
import type { ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

const pathname = vi.hoisted(() => ({ value: '/rmh-capital' }));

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
/** The router's link as an anchor: the path's params filled in, the router's own options dropped. */
function linkProps({ to, params, search, hash: _hash, viewTransition: _vt, activeProps: _ap, ...rest }: MockLinkProps) {
  return {
    ...rest,
    href:
      to.replace(/\$(\w+)/g, (_, k: string) => params?.[k] ?? '') +
      (search?.type ? `?type=${encodeURIComponent(search.type)}` : ''),
  };
}
vi.mock('@tanstack/react-router', () => ({
  // The real router marks every link to an ancestor of the address active; the mock marks them all, so a test sees
  // what the anchor does with it.
  createLink:
    (Comp: (p: Record<string, unknown>) => ReactNode) =>
    (p: MockLinkProps) =>
      createElement(Comp, { ...linkProps(p), 'aria-current': 'page', 'data-status': 'active' }),
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({ location: { pathname: pathname.value } }),
  useRouter: () => ({ history: { location: { state: {} } }, subscribe: () => () => {}, navigate: () => {} }),
  useElementScrollRestoration: () => undefined,
  Outlet: () => null,
}));
// Nothing animates on the server: the GSAP context is never created there.
vi.mock('../tape/gsap', () => ({ gsap: { context: vi.fn() } }));

const { default: Layout } = await import('../Layout');
const { BusinessPage } = await import('../BusinessPage');
const { DealPage } = await import('../DealPage');
const { BUSINESS_IDS, DEAL_IDS } = await import('@/lib/rmh-capital/ids');

const html = (node: ReactNode) => renderToString(createElement(Layout, null, node));
const text = (s: string) =>
  s
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;|&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&quot;/g, '"')
    .replace(/\s+/g, ' ');

/** The businesses in the order of the line across the Businesses chapter (Previous and Next follow it, without wrapping). */
const ARC: string[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];
/** The transaction slips on each business page. */
const SLIPS: Record<string, number> = {
  'venture-capital': 1,
  'corporate-banking': 0,
  'investment-banking': 2,
  markets: 1,
  'management-consulting': 2,
  'private-equity': 1,
};

describe('the business page', () => {
  it.each(BUSINESS_IDS)('%s: one h1 in ink with its transition name, its picture, three sections and two neighbours', (id) => {
    pathname.value = `/rmh-capital/businesses/${id}`;
    const out = html(createElement(BusinessPage, { id }));
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toContain(
      `<h1 id="rc-biz-title" style="view-transition-name:rc-biz-${id}" class="rc-shift rc-ink rc-t-display rc-biz-h1">`,
    );
    // The picture is the business's own, loaded at once, and carries no caption.
    expect(out).toMatch(new RegExp(`<img class="rc-plate" src="/rmh-capital/plates/gen-${id}-1024.webp"[^>]*loading="eager"`));
    // No figures row and no scale strip: the old figures were invented statistics.
    expect(out).not.toContain('rc-biz-figs');
    expect(out).not.toContain('rc-scale-note');
    // Plain names for the two sections.
    expect(text(out)).toContain('What we do');
    expect(text(out)).toContain('With the rest of the firm');
    expect(text(out)).not.toContain('How it works');
    expect(text(out)).not.toContain('Hand-offs');
    // "Around this business" is no longer a visible heading; the last screen opens with the section opener.
    expect(text(out)).not.toContain('Around this business');
    expect(out).toMatch(/<h2 [^>]*class="rc-shift rc-ink rc-t-section[^"]*"[^>]*>With the rest of the firm</);
    expect(out).toContain('data-rc-stack="column"');
    // Every business has four to six capabilities, each with its line; the leader's quotation is said once, on the overview, not as a stack item.
    expect(out.match(/class="rc-stack-item/g)?.length).toBeGreaterThanOrEqual(4);
    expect(out.match(/<blockquote/g)?.length).toBe(1);
    // The transactions link to their deal pages, once each.
    const slips = out.match(/<a [^>]*class="rc-ticket[^"]*"[^>]*>/g) ?? [];
    expect(slips.length).toBe(SLIPS[id]);
    // The neighbours: two links, one before and one after, each its own column, never the page itself.
    const prev = /<a [^>]*class="rc-biz-neighbour"[^>]*rel="prev"[^>]*>/.exec(out);
    const next = /<a [^>]*class="rc-biz-neighbour"[^>]*rel="next"[^>]*>/.exec(out);
    // The row does not wrap: the first business has no Previous, the last no Next, and nothing stands in for them.
    const at = ARC.indexOf(id);
    expect(prev === null).toBe(at === 0);
    expect(next === null).toBe(at === ARC.length - 1);
    const href = (a: string) => /href="([^"]+)"/.exec(a)![1];
    if (prev) expect(href(prev[0])).toBe(`/rmh-capital/businesses/${ARC[at - 1]}`);
    if (next) expect(href(next[0])).toBe(`/rmh-capital/businesses/${ARC[at + 1]}`);
    expect(/<nav class="rc-biz-neigh"[\s\S]*?<\/nav>/.exec(out)![0]).not.toMatch(/disabled/);
    expect(out.match(/class="rc-biz-neigh"/g)?.length).toBe(1);
    // One grid for all six: no variant by transaction count; a business with none shows a Contact us block with its line (Corporate Banking has no leader name).
    expect(out).not.toMatch(/rc-biz-around--n/);
    expect(out).toContain('class="rc-biz-deals"');
    if (SLIPS[id] === 0) {
      expect(out).toContain('rc-biz-contact');
      expect(text(out)).toContain('Contact us');
    } else expect(out).not.toContain('rc-biz-contact');
    // Three hand-offs, one line each.
    expect(/class="rc-biz-hand"[\s\S]*?<\/ul>/.exec(out)![0].match(/<li>/g)?.length).toBe(3);
  });

  it.each(BUSINESS_IDS)('%s: no satire notice, no slogan headings, no second picture', (id) => {
    const out = html(createElement(BusinessPage, { id }));
    const body = out.slice(0, out.indexOf('data-rc-end-panel'));
    expect(body).not.toContain('rc-notice');
    expect(body).not.toMatch(/work of (fiction|satire)/i);
    expect(text(body)).not.toContain('Talk to the people who run it');
    expect(body.match(/<img /g)?.length).toBe(1);
  });
});

describe('the deal page', () => {
  it.each(DEAL_IDS)('%s: one h1 in ink, a lede under it, the toy, and every string the engraving carries', (id) => {
    pathname.value = `/rmh-capital/deals/${id}`;
    const out = html(createElement(DealPage, { id }));
    expect(out.match(/<h1[\s>]/g)?.length).toBe(1);
    expect(out).toMatch(/<h1 id="rc-deal-title" class="rc-shift rc-ink rc-t-display rc-deal-h1"/);
    expect(out).toContain('class="rc-tomb ');
    expect(out).toContain('rc-tomb--fit-height');
    // The amount is said once, on the tombstone: the lead's giant figure is gone, and so is its transition name.
    expect(out).not.toContain(`view-transition-name:rc-deal-${id}`);
    // The transaction lead carries no scale strip: the figure says the amount and nothing explains the scale.
    expect(out).not.toContain('rc-scale-note');
    // The page prints what the engraving says: parties, amount, role, date.
    const lead = out.slice(out.indexOf('rc-deal-text'), out.indexOf('rc-deal-toy'));
    expect(lead).toMatch(/<time dateTime="2026-\d\d-\d\d">/);
    // A one-sentence lede sits directly under the h1: role, client, size.
    expect(lead).toMatch(/<\/h1><p class="rc-deal-lede">/);
    expect(out).toContain('aria-hidden="true"');
    // Three stretches: the lead, the transaction stack, the closing screen.
    expect(text(out)).toContain('The transaction');
    expect(text(out)).toContain('Other transactions');
    expect(out.match(/data-rc-stack="column"/g)?.length).toBe(1);
    const slips = out.match(/<a [^>]*class="rc-ticket[^"]*"[^>]*>/g) ?? [];
    expect(slips.length).toBe(DEAL_IDS.length - 1);
  });

  it.each(DEAL_IDS)('%s: no satire notice, no forward-looking statement, no matter-of-record line', (id) => {
    const out = html(createElement(DealPage, { id }));
    const body = out.slice(0, out.indexOf('data-rc-end-panel'));
    expect(body).not.toContain('rc-notice');
    expect(body).not.toMatch(/work of (fiction|satire)/i);
    expect(body).not.toMatch(/matter of (record|karma) only/i);
    expect(body).not.toMatch(/forward-looking/i);
    expect(body).not.toMatch(/not an offer to sell/i);
  });

  it('NvidiAMD alone has the ownership bar, the timetable and each business\'s part', () => {
    const nv = html(createElement(DealPage, { id: 'nvidiamd' }));
    expect(nv).toContain('rc-deal-own-bar');
    expect(nv).toContain('rc-deal-step-list');
    expect(nv).toContain('rc-deal-roles');
    for (const id of DEAL_IDS.filter((x) => x !== 'nvidiamd')) {
      const out = html(createElement(DealPage, { id }));
      expect(out).not.toContain('rc-deal-own-bar');
      expect(out).not.toContain('rc-deal-step-list');
    }
  });

  it('a deal with a quotation sets it beside the lead business; one without leads with the business alone', () => {
    expect(html(createElement(DealPage, { id: 'rmh-studios' }))).toContain('<blockquote');
    const nv = html(createElement(DealPage, { id: 'nvidiamd' }));
    expect(nv).not.toContain('<blockquote');
    expect(nv).toContain('rc-deal-end rc-deal-end--bare');
  });
});

describe('the sources', () => {
  it('write no ink class, no hand-written frame loop and no satire notice of their own', async () => {
    const { readFileSync } = await import('node:fs');
    const { join } = await import('node:path');
    for (const f of ['BusinessPage.tsx', 'DealPage.tsx']) {
      const src = readFileSync(join(__dirname, '..', f), 'utf8');
      expect(src).not.toContain('rc-shift');
      expect(src).not.toContain('requestAnimationFrame');
      expect(src).not.toContain('SatireNotice');
    }
  });
});

describe('the second review fixes', () => {
  it('NvidiAMD gives each business its own stack item and no nested desk grid', () => {
    const nv = html(createElement(DealPage, { id: 'nvidiamd' }));
    expect(nv.match(/id="rc-deal-role-\d"/g)?.length).toBe(4);
    expect(nv).not.toContain('rc-deal-desks');
  });

  it('the aside keeps only figures the lead does not carry', () => {
    const nv = text(html(createElement(DealPage, { id: 'nvidiamd' })));
    const aside = nv.slice(nv.indexOf('The transaction'), nv.indexOf('Summary'));
    expect(aside).not.toContain('$955');
    expect(aside).toContain('$6.4');
  });

  it('the closing panel is a section: Other transactions is the Ink opener, only the list of transactions is a nav', () => {
    const out = html(createElement(DealPage, { id: 'nvidiamd' }));
    expect(out).not.toMatch(/<nav[^>]*rc-deal-end/);
    // The section opener is an Ink h2; the lead business is a one-sentence block with an "Open <business>" button.
    expect(out).toMatch(/<h2 id="rc-deal-others-title" class="rc-shift rc-ink rc-t-section">Other transactions</);
    expect(out).toContain('<p class="rc-deal-biz-short">');
    expect(text(out)).toContain('Open Investment Banking');
    expect(text(out)).not.toContain('Enter ');
    expect(out).toMatch(/<nav class="rc-deal-others" aria-labelledby="rc-deal-others-title"/);
  });

  it('a business page names its neighbours by the same scheme', () => {
    const out = text(html(createElement(BusinessPage, { id: 'venture-capital' })));
    expect(out).not.toContain('Previous');
    expect(out).toContain('Next Corporate Banking');
    const last = text(html(createElement(BusinessPage, { id: 'private-equity' })));
    expect(last).toContain('Previous Management Consulting');
    expect(last).not.toContain('Next');
  });
});
