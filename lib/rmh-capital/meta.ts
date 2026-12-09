/**
 * The English `<head>` copy of RMH Capital's `$param` pages. The three routes
 * import this module from their loader with `import()`, so it is a lazy chunk:
 * nothing here enters the entry bundle every page loads (route modules' own
 * top level does; see the note in vite.config.ts). An unknown id throws
 * `notFound()`, which the layout route renders inside the microsite.
 *
 * The pages themselves are translated (components/rmh-capital/content/*).
 */
import { notFound } from '@tanstack/react-router';
import { buildMeta, ogCardPath } from '@/lib/seo';
import { isBusinessId, isDealId, isInsightSlug } from './ids';
import type { BusinessId, DealId, InsightSlug } from './ids';

export interface CapitalHead {
  path: string;
  title: string;
  description: string;
}

const BUSINESSES: Record<BusinessId, [string, string]> = {
  'investment-banking': [
    'Investment Banking (RMHan Stanley)',
    'M&A advisory, equity and debt capital markets and leveraged finance. RMHan Stanley advises and raises for companies at every scale.',
  ],
  markets: [
    'Markets (RMH Street)',
    'Sales, trading, research and liquidity across equities, credit and rates, built for the institutions larger banks overlook.',
  ],
  'corporate-banking': [
    'Corporate Banking',
    'Revolving credit, term lending, structured finance and treasury: a banking relationship that grows into capital markets.',
  ],
  'venture-capital': [
    'Venture Capital (RMHCombinator)',
    'An accelerator, a seed fund and a venture studio. RMHCombinator backs founders from the first round, with the whole firm behind them.',
  ],
  'management-consulting': [
    'Management Consulting (RMHcKinsey)',
    'Strategy, operations, organisation design and transformation, accountable for results and delivered with the firm’s capital at hand.',
  ],
  'private-equity': [
    'Private Equity (RMHstone)',
    'Growth equity, impact housing and co-investment. RMHstone owns alongside the companies and communities the firm knows best.',
  ],
};

const DEALS: Record<DealId, [string, string]> = {
  'rmh-studios': [
    'RMHCombinator leads $50 PIPE in RMH Studios',
    'RMHCombinator leads a $50 private investment in public equity in RMH Studios. RMH Capital is a work of satire; the transaction is fictional.',
  ],
  nvidiamd: [
    'AMD and Nvidia combine as NvidiAMD',
    'RMHan Stanley advises on the $955 billion all-stock combination of AMD and Nvidia. RMH Capital is a work of satire; the transaction is fictional.',
  ],
  'tibetan-buddhism': [
    'Bain Capital acquires Tibetan Buddhism',
    'The $35 million Senior Secured Enlightenment Facility, oversubscribed within one kalpa. RMH Capital is a work of satire; the transaction is fictional.',
  ],
  'university-of-minnesota': [
    'The University of Minnesota cuts $225 million',
    'RMHcKinsey advises on a $225 million two-year operating budget reduction. RMH Capital is a work of satire; the engagement is fictional.',
  ],
};

const INSIGHTS: Record<InsightSlug, [string, string]> = {
  'letter-to-partners-2026': [
    'Letter to our partners, 2026',
    'The Chair’s annual letter: what one firm across six businesses cost us this year, what it earned, and what we will not do next year.',
  ],
  'letter-to-partners-2025': [
    'Letter to our partners, 2025',
    'The Chair’s letter for 2025: the year the client record went live across every business, and why we turned down growth to do it.',
  ],
  'capital-cycle-2026': [
    'The 2026 capital cycle: where conviction meets discipline',
    'How issuance, M&A and private capital behaved this year, and the three questions our clients asked before acting.',
  ],
  'founder-led-targets': [
    'Why founder-led targets are reshaping M&A',
    'The fastest-growing targets are run by their founders. That changes who wins the mandate, and how a sale is run.',
  ],
  'single-client-view': [
    'Building a single client view across six businesses',
    'The engineering behind one shared client record, and why it is the platform’s quietest advantage.',
  ],
  'integrated-platform': [
    'The integrated platform: an old idea, finally workable',
    'From the Medici branch system to the universal bank: why the full-arc firm failed before and what changed.',
  ],
  'mid-market-liquidity': [
    'Liquidity for the mid-market: an underserved opportunity',
    'Below the bulge-bracket threshold, institutions trade in the dark. A case for serving them properly.',
  ],
  'accelerator-to-ipo': [
    'From accelerator to IPO: anatomy of a ten-year relationship',
    'How a first cheque compounds into banking, advisory and capital-markets work over a decade, step by step.',
  ],
  'affordable-housing-cycle': [
    'Underwriting affordable housing through the cycle',
    'What LIHTC and HUD structures look like when you hold them for fifteen years instead of flipping them in three.',
  ],
  'volcker-basel-nimble': [
    'Volcker, Basel, and the art of staying nimble',
    'Compliance as a capability, not a cost: how a disciplined firm reads capital rules without overreacting to them.',
  ],
  'real-time-risk': [
    'What real-time risk infrastructure changes',
    'When the firm sees exposure as it forms, risk discipline stops being a quarterly exercise.',
  ],
  'equity-window': [
    'Equity markets reopen: a window, not a wave',
    'Issuers that prepared during the quiet are the ones moving first. Readiness is the strategy.',
  ],
  'relationship-not-transaction': [
    'How we measure a relationship, not a transaction',
    'Lifetime client value sounds like a slogan. Here is how it changes pay, coverage and the deals we decline.',
  ],
  'patience-premium': [
    'Credit and the patience premium',
    'Why the investors willing to wait are paid for it, and how a firm builds the balance sheet to be one of them.',
  ],
  'founders-first-call': [
    'The case for being a founder’s first call',
    'Pre-institutional relationships are the most exclusive, and the most durable, in finance.',
  ],
};

/** The head copy for a `$param` page, or `notFound()` for an unknown id. */
export function capitalHead(kind: 'business' | 'deal' | 'insight', id: string): CapitalHead {
  if (kind === 'business' && isBusinessId(id)) {
    const [title, description] = BUSINESSES[id];
    return { path: `/rmh-capital/businesses/${id}`, title, description };
  }
  if (kind === 'deal' && isDealId(id)) {
    const [title, description] = DEALS[id];
    return { path: `/rmh-capital/deals/${id}`, title, description };
  }
  if (kind === 'insight' && isInsightSlug(id)) {
    const [title, description] = INSIGHTS[id];
    return { path: `/rmh-capital/insights/${id}`, title, description };
  }
  throw notFound();
}

/**
 * The head of the not-found page: its own title and description, RMH Capital's card, and no canonical link, kept out
 * of the index. The layout route's `head` loads this when its match is the not-found boundary.
 */
export function capitalNotFoundHead() {
  return {
    meta: [
      ...buildMeta({
        title: 'Page not found — RMH Capital',
        description: 'There is no page at this address. Return to the RMH Capital home page or read our insights.',
        path: '/rmh-capital',
        image: ogCardPath('section', 'rmh-capital'),
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
  };
}
