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
import { isApplyTrack, isBusinessId, isDealId, isInsightSlug } from './ids';
import type { ApplyTrack, BusinessId, DealId, InsightSlug } from './ids';

export interface CapitalHead {
  path: string;
  title: string;
  description: string;
}

const BUSINESSES: Record<BusinessId, [string, string]> = {
  'investment-banking': [
    'Investment Banking',
    'RMHan Stanley advises companies on mergers, acquisitions, listings and financings.',
  ],
  markets: [
    'Markets',
    'RMH Street trades equities, credit and rates for institutional investors.',
  ],
  'corporate-banking': [
    'Corporate Banking',
    'Credit lines, term loans and treasury services for growing companies.',
  ],
  'venture-capital': [
    'Venture Capital',
    'RMHCombinator backs founders with an accelerator, seed fund and venture studio.',
  ],
  'management-consulting': [
    'Management Consulting',
    'RMHcKinsey advises on strategy, operations and organization through implementation.',
  ],
  'private-equity': [
    'Private Equity',
    'RMHstone invests in growth equity and affordable housing.',
  ],
};

const DEALS: Record<DealId, [string, string]> = {
  'rmh-pmc': [
    'RMHstone and the Arasaka Corporation invest $300 million in RMH PMC',
    'RMHstone and the Arasaka Corporation invest $300 million in RMH PMC at a $1.2 billion equity value. RMHan Stanley is lead financial advisor.',
  ],
  'rmh-studios': [
    'RMHCombinator leads $50 PIPE in RMH Studios',
    'RMHCombinator leads a $50 private investment in public equity in RMH Studios.',
  ],
  nvidiamd: [
    'RMHan Stanley advises on $955 billion NvidiAMD combination',
    'RMHan Stanley is lead financial advisor on the $955 billion combination of AMD and Nvidia.',
  ],
  'tibetan-buddhism': [
    'RMH Capital leads $35 million Tibetan Buddhism facility',
    'RMH Capital is lead left bookrunner on Bain Capital’s $35 million facility.',
  ],
  'university-of-minnesota': [
    'RMHcKinsey advises University of Minnesota on $225 million budget reduction',
    'RMHcKinsey is strategic advisor to the University of Minnesota on its $225 million budget reduction.',
  ],
};

const APPLY: Record<ApplyTrack, [string, string]> = {
  students: [
    'Apply as a student or graduate',
    'Apply to the RMH Capital summer internship and two-year analyst program, or to Engineering as a graduate.',
  ],
  experienced: [
    'Apply as an experienced hire',
    'Apply to join a team in one of the six businesses of RMH Capital. Roles are open all year.',
  ],
};

const INSIGHTS: Record<InsightSlug, [string, string]> = {
  'letter-to-partners-2026': [
    'Letter to our partners, 2026',
    'The transactions of 2026, and what the firm will do next.',
  ],
  'letter-to-partners-2025': [
    'Letter to our partners, 2025',
    'The year the client record went live in all six businesses.',
  ],
  'capital-cycle-2026': [
    'The 2026 capital cycle',
    'The questions our clients asked this year before they raised, bought or waited.',
  ],
  'founder-led-targets': [
    'Why founder-led targets are reshaping M&A',
    'Founder-led targets change who wins the mandate and how a sale is run.',
  ],
  'single-client-view': [
    'Building a single client view across six businesses',
    'The engineering behind one shared client record.',
  ],
  'integrated-platform': [
    'The integrated platform',
    'Why a bank that serves a client in everything failed before, and what changed.',
  ],
  'mid-market-liquidity': [
    'Liquidity for the mid-market',
    'Mid-sized institutions are the core clients of RMH Street.',
  ],
  'accelerator-to-ipo': [
    'From accelerator to IPO',
    'How a first check grows into banking and advisory work over a decade.',
  ],
  'affordable-housing-cycle': [
    'Underwriting affordable housing through the cycle',
    'What LIHTC and HUD structures look like when held for fifteen years.',
  ],
  'volcker-basel-nimble': [
    'Reading Volcker and Basel',
    'How a disciplined firm reads capital rules without overreacting to them.',
  ],
  'real-time-risk': [
    'Real-time risk',
    'Exposure is now computed as each commitment is entered.',
  ],
  'equity-window': [
    'Equity markets reopen',
    'Issuers that prepared during the quiet are the ones moving first.',
  ],
  'relationship-not-transaction': [
    'How we measure a relationship',
    'How we credit bankers for the whole of a client relationship.',
  ],
  'patience-premium': [
    'Credit and the patience premium',
    'Investors who can wait are paid for it, and the balance sheet decides who can.',
  ],
  'founders-first-call': [
    'The case for being a founder’s first call',
    'A founder calls first the person who is useful when almost nobody else is.',
  ],
};

/** The head copy for a `$param` page, or `notFound()` for an unknown id. */
export function capitalHead(kind: 'business' | 'deal' | 'insight' | 'apply', id: string): CapitalHead {
  if (kind === 'business' && isBusinessId(id)) {
    const [title, description] = BUSINESSES[id];
    return { path: `/rmh-capital/businesses/${id}`, title, description };
  }
  if (kind === 'deal' && isDealId(id)) {
    const [title, description] = DEALS[id];
    return { path: `/rmh-capital/deals/${id}`, title, description };
  }
  if (kind === 'apply' && isApplyTrack(id)) {
    const [title, description] = APPLY[id];
    return { path: `/rmh-capital/careers/apply/${id}`, title, description };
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
        description: 'Return to the RMH Capital home page or read our insights.',
        path: '/rmh-capital',
        image: ogCardPath('section', 'rmh-capital'),
      }),
      { name: 'robots', content: 'noindex, follow' },
    ],
  };
}
