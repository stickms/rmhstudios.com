/**
 * RMH Capital's letters and insights: the index at `/rmh-capital/insights` and
 * each article at `/rmh-capital/insights/$slug`. Every string is a literal
 * `t()` call. House rule from `docs/people.md`: nobody at the firm forecasts a
 * market, a rate or a return; the articles are about how the firm works.
 */
import type { InsightSlug } from '@/lib/rmh-capital/ids';
import type { CapT } from './t';

export { INSIGHT_SLUGS, isInsightSlug, type InsightSlug } from '@/lib/rmh-capital/ids';

export type InsightCategory =
  | 'letters'
  | 'markets'
  | 'investment-banking'
  | 'venture-capital'
  | 'private-equity'
  | 'technology'
  | 'strategy'
  | 'risk';

export const INSIGHT_CATEGORIES: readonly InsightCategory[] = [
  'letters',
  'markets',
  'investment-banking',
  'venture-capital',
  'private-equity',
  'technology',
  'strategy',
  'risk',
];

export function categoryLabel(t: CapT, c: InsightCategory): string {
  switch (c) {
    case 'letters':
      return t('cat-letters', { ns: 'c-rmh-capital', defaultValue: 'Letters' });
    case 'markets':
      return t('cat-markets', { ns: 'c-rmh-capital', defaultValue: 'Markets' });
    case 'investment-banking':
      return t('cat-investment-banking', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' });
    case 'venture-capital':
      return t('cat-venture-capital', { ns: 'c-rmh-capital', defaultValue: 'Venture Capital' });
    case 'private-equity':
      return t('cat-private-equity', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' });
    case 'technology':
      return t('cat-technology', { ns: 'c-rmh-capital', defaultValue: 'Technology' });
    case 'strategy':
      return t('cat-strategy', { ns: 'c-rmh-capital', defaultValue: 'Strategy' });
    case 'risk':
      return t('ax-cat-risk-r3', { ns: 'c-rmh-capital', defaultValue: 'Risk and regulation' });
  }
}

export interface InsightSection {
  heading?: string;
  paras: string[];
}

export interface Insight {
  slug: InsightSlug;
  category: InsightCategory;
  date: string;
  /** ISO date, for sorting and `<time>`. */
  iso: string;
  minutes: number;
  title: string;
  /** Two or three words that name the article in the rail's readout (the title is too long for it). */
  short: string;
  dek: string;
  author: { name: string; title: string };
  sections: InsightSection[];
  /** The line that signs a letter, set apart after its last paragraph. */
  signature?: string;
  pull?: string;
  /** A transaction or business this article is about. */
  related?: { kind: 'deal' | 'business'; id: string; label: string };
}

const OKPARA = (t: CapT) => ({
  name: t('person-okpara', { ns: 'c-rmh-capital', defaultValue: 'Adaeze Okpara' }),
  title: t('ax-title-ceo-r3', { ns: 'c-rmh-capital', defaultValue: 'Chair and CEO' }),
});

/** The line that signs a letter: the Chair's name and title. */
const SIGNED = (t: CapT) => {
  const o = OKPARA(t);
  return t('ax-ins-sign-r4', { ns: 'c-rmh-capital', defaultValue: '{{name}}, {{title}}', name: o.name, title: o.title });
};

/** Words a careful reader gets through in a minute. */
const WORDS_PER_MINUTE = 230;

/** Whole minutes to read an article's text at a careful pace, at least one. */
export function readMinutes(sections: readonly InsightSection[]): number {
  const words = sections.reduce(
    (n, s) => n + [s.heading ?? '', ...s.paras].join(' ').split(/\s+/).filter(Boolean).length,
    0,
  );
  return Math.max(1, Math.round(words / WORDS_PER_MINUTE));
}

/** The short name of an article, for the rail's readout. */
function shortName(t: CapT, slug: InsightSlug): string {
  switch (slug) {
    case 'letter-to-partners-2026':
      return t('ax-ins-l26-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Letter, 2026' });
    case 'letter-to-partners-2025':
      return t('ax-ins-l25-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Letter, 2025' });
    case 'capital-cycle-2026':
      return t('ax-ins-cc-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Capital cycle' });
    case 'founder-led-targets':
      return t('ax-ins-fl-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Founder-led targets' });
    case 'single-client-view':
      return t('ax-ins-sc-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Single client view' });
    case 'integrated-platform':
      return t('ax-ins-ip-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Integrated platform' });
    case 'mid-market-liquidity':
      return t('ax-ins-mm-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Mid-market liquidity' });
    case 'accelerator-to-ipo':
      return t('ax-ins-ai-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Accelerator to IPO' });
    case 'affordable-housing-cycle':
      return t('ax-ins-ah-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Affordable housing' });
    case 'volcker-basel-nimble':
      return t('ax-ins-vb-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Volcker and Basel' });
    case 'real-time-risk':
      return t('ax-ins-rt-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Real-time risk' });
    case 'equity-window':
      return t('ax-ins-ew-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Equity window' });
    case 'relationship-not-transaction':
      return t('ax-ins-rn-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Relationships' });
    case 'patience-premium':
      return t('ax-ins-pp-short-r5', { ns: 'c-rmh-capital', defaultValue: 'Patience premium' });
    case 'founders-first-call':
      return t('ax-ins-ff-short-r5', { ns: 'c-rmh-capital', defaultValue: 'First call' });
  }
}

/** The article, with its read time worked out from its real length. */
export function getInsight(t: CapT, slug: InsightSlug): Insight {
  const a = buildInsight(t, slug);
  return { ...a, short: shortName(t, slug), minutes: readMinutes(a.sections) };
}

function buildInsight(t: CapT, slug: InsightSlug): Omit<Insight, 'short'> {
  switch (slug) {
    case 'letter-to-partners-2026':
      return {
        slug,
        category: 'letters',
        date: t('ins-l26-date', { ns: 'c-rmh-capital', defaultValue: 'December 1, 2026' }),
        iso: '2026-12-01',
        minutes: 1,
        title: t('ins-l26-title', { ns: 'c-rmh-capital', defaultValue: 'Letter to our partners, 2026' }),
        dek: t('ax-ins-l26-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The four transactions of 2026, and what the firm will do next.',
        }),
        author: OKPARA(t),
        sections: [
          {
            paras: [
              t('ax-ins-l26-p1-r4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'To our partners. This was the year all six businesses worked on one transaction.',
              }),
            ],
          },
          {
            heading: t('ax-ins-l26-h1-r3', { ns: 'c-rmh-capital', defaultValue: 'The year' }),
            paras: [
              t('ax-ins-l26-p2-r4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'In the $955 billion NvidiAMD combination, RMHan Stanley advised both boards and RMHcKinsey planned the integration. RMH Street arranged the hedging, and RMHstone agreed to buy the business the regulators will ask the combined company to sell.',
              }),
              t('ax-ins-l26-p3-r4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHcKinsey advised the University of Minnesota on a $225 million reduction of its operating budget. RMH Capital was lead left bookrunner on the $35 million facility for Bain Capital’s acquisition of Tibetan Buddhism. RMHCombinator led a $50 private investment in RMH Studios.',
              }),
            ],
          },
          {
            heading: t('ax-ins-l26-h2-r3', { ns: 'c-rmh-capital', defaultValue: 'The year ahead' }),
            paras: [
              t('ax-ins-l26-p4-r4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Next year we will take more clients through all six businesses. We will hire analysts in New York, London and Singapore.',
              }),
              t('ax-ins-l26-p6-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Thank you for your trust.',
              }),
            ],
          },
        ],
        signature: SIGNED(t),
      };
    case 'letter-to-partners-2025':
      return {
        slug,
        category: 'letters',
        date: t('ins-l25-date', { ns: 'c-rmh-capital', defaultValue: 'December 2, 2025' }),
        iso: '2025-12-02',
        minutes: 1,
        title: t('ins-l25-title', { ns: 'c-rmh-capital', defaultValue: 'Letter to our partners, 2025' }),
        dek: t('ax-ins-l25-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The year the client record went live in all six businesses.',
        }),
        author: OKPARA(t),
        sections: [
          {
            paras: [
              t('ax-ins-l25-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'To our partners. In March the client record went live in all six businesses. For the first time a banker in New York, a trader in London and a consultant in Singapore saw the same client and the same open mandates at the same moment.',
              }),
              t('ax-ins-l25-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Samuel Mwangi’s team took nineteen months to build the record and nine to migrate it. We froze new client onboarding for six weeks in the spring to finish the migration.',
              }),
            ],
          },
          {
            heading: t('ins-l25-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it mattered' }),
            paras: [
              t('ax-ins-l25-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A firm that serves one client in six ways has to see that client whole. Yusuf Barakat’s coverage teams now work from one picture, and a conflict check runs in minutes.',
              }),
            ],
          },
          {
            heading: t('ins-l25-h2', { ns: 'c-rmh-capital', defaultValue: 'Next year' }),
            paras: [
              t('ax-ins-l25-p5-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHstone raises its first long-dated fund, with the partners as its largest investors. RMHCombinator moves to two batches a year.',
              }),
            ],
          },
        ],
        signature: SIGNED(t),
      };
    case 'capital-cycle-2026':
      return {
        slug,
        category: 'markets',
        date: t('ins-cc-date', { ns: 'c-rmh-capital', defaultValue: 'November 24, 2026' }),
        iso: '2026-11-24',
        minutes: 1,
        title: t('ax-ins-cc-title', { ns: 'c-rmh-capital', defaultValue: 'The 2026 capital cycle' }),
        dek: t('ax-ins-cc-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The questions our clients asked this year before they raised, bought or waited.',
        }),
        author: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets', { ns: 'c-rmh-capital', defaultValue: 'Head of Markets' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-cc-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'This is a record of what clients asked us this year as they decided whether to raise, buy or wait. The questions were more consistent than the markets.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h1', { ns: 'c-rmh-capital', defaultValue: 'Can we do this twice?' }),
            paras: [
              t('ax-ins-cc-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Boards that raised capital wanted to know whether they could raise it again on similar terms in eighteen months. The issuers who moved had a credit history and a lender who already knew them.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h2', { ns: 'c-rmh-capital', defaultValue: 'Who else is at the table?' }),
            paras: [
              t('ax-ins-cc-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'In M&A, the first question was who else would bid. Several sell-side clients ran a narrower process to keep the buyer they wanted.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h3', { ns: 'c-rmh-capital', defaultValue: 'What happens if we are wrong?' }),
            paras: [
              t('ax-ins-cc-p4-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The best decisions came from clients who had written down, before acting, what they would do if the decision turned out badly.',
              }),
              t('ax-ins-cc-p5-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Our job is to have an answer to each question before the client needs it.',
              }),
            ],
          },
        ],
      };
    case 'founder-led-targets':
      return {
        slug,
        category: 'investment-banking',
        date: t('ins-fl-date', { ns: 'c-rmh-capital', defaultValue: 'October 30, 2026' }),
        iso: '2026-10-30',
        minutes: 1,
        title: t('ins-fl-title', { ns: 'c-rmh-capital', defaultValue: 'Why founder-led targets are reshaping M&A' }),
        dek: t('ax-ins-fl-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Founder-led targets change who wins the mandate and how a sale is run.',
        }),
        author: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib', { ns: 'c-rmh-capital', defaultValue: 'Head of Investment Banking' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-fl-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A founder selling a company is selling the only company they have ever run. They want the person they trust to tell them whether to sell at all.',
              }),
              t('ax-ins-fl-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'That person is often whoever wrote the first check. The banker who advises on the sale is introduced by the partner who backed the seed round, and the founder has known both for years.',
              }),
            ],
          },
          {
            heading: t('ins-fl-h1', { ns: 'c-rmh-capital', defaultValue: 'How the sale changes' }),
            paras: [
              t('ax-ins-fl-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Founder-led sales run on more than price: the team, the name and the product all matter. We put those terms in the first draft of the process letter, so bidders compete on them from the start.',
              }),
              t('ax-ins-fl-p4-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We also tell founders when to wait. Some companies will be worth more, to the founder and to a buyer, in two years.',
              }),
            ],
          },
        ],
      };
    case 'single-client-view':
      return {
        slug,
        category: 'technology',
        date: t('ins-sc-date', { ns: 'c-rmh-capital', defaultValue: 'October 9, 2026' }),
        iso: '2026-10-09',
        minutes: 1,
        title: t('ins-sc-title', { ns: 'c-rmh-capital', defaultValue: 'Building a single client view across six businesses' }),
        dek: t('ax-ins-sc-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The engineering behind one shared client record.',
        }),
        author: {
          name: t('person-mwangi', { ns: 'c-rmh-capital', defaultValue: 'Samuel Mwangi' }),
          title: t('title-cto', { ns: 'c-rmh-capital', defaultValue: 'Chief Technology Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-sc-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The client record is a ledger. Every fact is an entry with a date, a source and the business that wrote it. Banks have kept books this way since Venice.',
              }),
            ],
          },
          {
            heading: t('ins-sc-h1', { ns: 'c-rmh-capital', defaultValue: 'Walls in the schema' }),
            paras: [
              t('ax-ins-sc-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Ethics walls are enforced by the record. An entry made inside a walled mandate is visible to the mandate team and to Compliance only. A banker can see that a wall exists around a client, and nothing behind it.',
              }),
              t('ax-ins-sc-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Conflict checks read the whole record in one query. A check that took days of email between businesses now takes minutes, and every one is logged.',
              }),
            ],
          },
          {
            heading: t('ax-ins-sc-h2-r3', { ns: 'c-rmh-capital', defaultValue: 'Judgment stays with people' }),
            paras: [
              t('ax-ins-sc-p4-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The record tells a banker what the firm knows. Judgment about what to do with it stays with people.',
              }),
            ],
          },
        ],
        pull: t('ins-sc-pull', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Nothing is ever overwritten. A correction is a new entry that points at the old one.',
        }),
      };
    case 'integrated-platform':
      return {
        slug,
        category: 'strategy',
        date: t('ins-ip-date', { ns: 'c-rmh-capital', defaultValue: 'September 18, 2026' }),
        iso: '2026-09-18',
        minutes: 1,
        title: t('ax-ins-ip-title-r3', { ns: 'c-rmh-capital', defaultValue: 'The integrated platform' }),
        dek: t('ax-ins-ip-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Why a bank that serves a client in everything failed before, and what changed.',
        }),
        author: {
          name: t('person-marchetti', { ns: 'c-rmh-capital', defaultValue: 'Giulia Marchetti' }),
          title: t('title-cso', { ns: 'c-rmh-capital', defaultValue: 'Chief Strategy Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-ip-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Medici bank of the fifteenth century was a set of partnerships, one per branch, each with its own capital and books, held together by a controlling partner in Florence. When the London branch failed, Florence did not fail with it. No branch saw the whole client.',
              }),
              t('ax-ins-ip-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Every full-service bank since has faced the same trade. Integrate, and you see the client whole but concentrate the risk and the conflicts. Separate, and you contain both but serve the client in pieces.',
              }),
            ],
          },
          {
            heading: t('ins-ip-h1', { ns: 'c-rmh-capital', defaultValue: 'What changed' }),
            paras: [
              t('ax-ins-ip-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A shared ledger of the client now enforces walls in software, so integration no longer means everyone knowing everything. Capital rules make each business hold capital for its own risk, so no business quietly funds another.',
              }),
              t('ax-ins-ip-p4-r4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A firm can share a record and still run as six fiefdoms if each business head is paid only on their own revenue. At RMH Capital each head is paid partly on the firm’s results, so each has a reason to bring in the other five.',
              }),
            ],
          },
        ],
      };
    case 'mid-market-liquidity':
      return {
        slug,
        category: 'markets',
        date: t('ins-mm-date', { ns: 'c-rmh-capital', defaultValue: 'August 27, 2026' }),
        iso: '2026-08-27',
        minutes: 1,
        title: t('ax-ins-mm-title', { ns: 'c-rmh-capital', defaultValue: 'Liquidity for the mid-market' }),
        dek: t('ax-ins-mm-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Mid-sized institutions are the core clients of RMH Street.',
        }),
        author: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets', { ns: 'c-rmh-capital', defaultValue: 'Head of Markets' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-mm-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A regional pension fund with four billion under management trades often enough to need a real desk. It should get research it asked for and execution that is measured.',
              }),
              t('ax-ins-mm-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMH Street was built for that client. Every order is measured against arrival price and reported monthly, and a senior trader takes the call.',
              }),
            ],
          },
          {
            heading: t('ins-mm-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it pays' }),
            paras: [
              t('ax-ins-mm-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Mid-sized institutions stay loyal when they are served well. They also sit next to the companies the rest of the firm banks, such as the endowment of a university we advise or the pension fund of a company we lend to.',
              }),
            ],
          },
        ],
      };
    case 'accelerator-to-ipo':
      return {
        slug,
        category: 'venture-capital',
        date: t('ins-ai-date', { ns: 'c-rmh-capital', defaultValue: 'July 22, 2026' }),
        iso: '2026-07-22',
        minutes: 1,
        title: t('ax-ins-ai-title-r3', { ns: 'c-rmh-capital', defaultValue: 'From accelerator to IPO' }),
        dek: t('ax-ins-ai-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'How a first check grows into banking and advisory work over a decade.',
        }),
        author: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-ai-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'This is how a company that joins an RMHCombinator batch might move through the firm, year by year. Few will follow it exactly.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h1', { ns: 'c-rmh-capital', defaultValue: 'Years one to three' }),
            paras: [
              t('ax-ins-ai-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The batch lasts twelve weeks, with standard terms and a partner’s office hours. Corporate Banking opens the operating account on day one, and the seed fund follows once the company finds its first customers.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h2', { ns: 'c-rmh-capital', defaultValue: 'Years four to seven' }),
            paras: [
              t('ax-ins-ai-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A first credit facility, small and secured, grows as the company reports its numbers. RMH Street hedges its first foreign-currency contracts, and RMHcKinsey helps it open a second market. If it buys a competitor, RMHan Stanley advises.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h3', { ns: 'c-rmh-capital', defaultValue: 'Years eight to ten' }),
            paras: [
              t('ax-ins-ai-p4-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHstone can buy a minority stake if the founders want liquidity and wish to keep control. If they list, Equity Capital Markets runs the offering for a company whose credit history the firm has watched for a decade.',
              }),
              t('ax-ins-ai-p5-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Each step is a mandate we have to win. The advantage is that we have been in the room for the others.',
              }),
            ],
          },
        ],
        related: { kind: 'business', id: 'venture-capital', label: 'RMHCombinator' },
      };
    case 'affordable-housing-cycle':
      return {
        slug,
        category: 'private-equity',
        date: t('ins-ah-date', { ns: 'c-rmh-capital', defaultValue: 'June 12, 2026' }),
        iso: '2026-06-12',
        minutes: 1,
        title: t('ins-ah-title', { ns: 'c-rmh-capital', defaultValue: 'Underwriting affordable housing through the cycle' }),
        dek: t('ax-ins-ah-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'What LIHTC and HUD structures look like when held for fifteen years.',
        }),
        author: {
          name: t('person-sandoval', { ns: 'c-rmh-capital', defaultValue: 'Marco Sandoval' }),
          title: t('title-mp-pe', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHstone' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-ah-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The federal Low-Income Housing Tax Credit requires a property to stay affordable for a fifteen-year compliance period, and longer under an extended-use agreement. Many owners plan to sell at year fifteen, when the credits are spent and the rents can be reset.',
              }),
              t('ax-ins-ah-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHstone underwrites to hold past that point. We price a property on its rents as affordable housing indefinitely, and we commit to tenants in writing that rents stay affordable on our watch.',
              }),
            ],
          },
          {
            heading: t('ins-ah-h1', { ns: 'c-rmh-capital', defaultValue: 'What that changes' }),
            paras: [
              t('ax-ins-ah-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A long hold changes what we spend on maintenance, because we will own the roof when it needs replacing. It changes the financing, which is long, fixed and often insured under HUD programs, and it draws pension funds and endowments with obligations as long as ours.',
              }),
            ],
          },
        ],
      };
    case 'volcker-basel-nimble':
      return {
        slug,
        category: 'risk',
        date: t('ins-vb-date', { ns: 'c-rmh-capital', defaultValue: 'May 14, 2026' }),
        iso: '2026-05-14',
        minutes: 1,
        title: t('ax-ins-vb-title', { ns: 'c-rmh-capital', defaultValue: 'Reading Volcker and Basel' }),
        dek: t('ax-ins-vb-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'How a disciplined firm reads capital rules without overreacting to them.',
        }),
        author: {
          name: t('person-haddad', { ns: 'c-rmh-capital', defaultValue: 'Nadia Haddad' }),
          title: t('title-cco-compliance', { ns: 'c-rmh-capital', defaultValue: 'Chief Compliance Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-vb-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Volcker Rule keeps a bank that takes insured deposits from trading for its own account. Basel III changes how much capital a bank must hold against the risks it takes. We read both as a specification.',
              }),
            ],
          },
          {
            heading: t('ax-ins-vb-h1-r3', { ns: 'c-rmh-capital', defaultValue: 'Reading the rule' }),
            paras: [
              t('ax-ins-vb-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'When a proposal is published, Compliance and Risk write one note for the Operating Committee on what the rule requires, what it would cost each business in capital and what we would change. Twice this year the note concluded that a widely reported change did not affect us.',
              }),
              t('ax-ins-vb-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Each business holds capital for its own risk, so a rule change shows up as a number in one business’s plan. That is what we mean by staying nimble.',
              }),
            ],
          },
          {
            heading: t('ins-vb-h2', { ns: 'c-rmh-capital', defaultValue: 'Independence' }),
            paras: [
              t('ax-ins-vb-p4-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Chief Compliance Officer reports to the Chair and CEO and has a direct line to the Board’s Audit and Risk Committee. No business head can overrule her.',
              }),
            ],
          },
        ],
      };
    case 'real-time-risk':
      return {
        slug,
        category: 'technology',
        date: t('ins-rt-date', { ns: 'c-rmh-capital', defaultValue: 'April 2, 2026' }),
        iso: '2026-04-02',
        minutes: 1,
        title: t('ax-ins-rt-title-r4', { ns: 'c-rmh-capital', defaultValue: 'Real-time risk' }),
        dek: t('ax-ins-rt-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Exposure is now computed as each commitment is entered.',
        }),
        author: {
          name: t('person-iwasaki', { ns: 'c-rmh-capital', defaultValue: 'Hana Iwasaki' }),
          title: t('title-cro', { ns: 'c-rmh-capital', defaultValue: 'Chief Risk Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-rt-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Until last year the firm’s exposure to a single client was assembled overnight from six systems. A loan, a hedge and an underwriting commitment to the same company could be agreed in one afternoon and totaled the next morning.',
              }),
              t('ax-ins-rt-p2-r5', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The limits are ones every banker and trader can see. A commitment that would breach a limit is stopped before it is made.',
              }),
            ],
          },
          {
            heading: t('ins-rt-h1', { ns: 'c-rmh-capital', defaultValue: 'The cultural part' }),
            paras: [
              t('ax-ins-rt-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Risk used to be the function that said no at the end. With the limit visible from the start, the conversation with Risk happens at the start, and most transactions are shaped to fit before they reach a committee.',
              }),
            ],
          },
        ],
      };
    case 'equity-window':
      return {
        slug,
        category: 'investment-banking',
        date: t('ins-ew-date', { ns: 'c-rmh-capital', defaultValue: 'March 5, 2026' }),
        iso: '2026-03-05',
        minutes: 1,
        title: t('ax-ins-ew-title', { ns: 'c-rmh-capital', defaultValue: 'Equity markets reopen' }),
        dek: t('ax-ins-ew-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Issuers that prepared during the quiet are the ones moving first.',
        }),
        author: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib', { ns: 'c-rmh-capital', defaultValue: 'Head of Investment Banking' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-ew-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A listing takes months to prepare and days to price. The companies that list when conditions allow did the months of work before anyone knew when that would be, with audited accounts on a public-company timetable and a board with independent directors.',
              }),
            ],
          },
          {
            heading: t('ins-ew-h1', { ns: 'c-rmh-capital', defaultValue: 'What readiness means' }),
            paras: [
              t('ax-ins-ew-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We ask clients considering a listing to run as a public company for four quarters first. They close the books on the same schedule and hold a mock earnings call. Most find something to fix, and all are glad they found it in private.',
              }),
              t('ax-ins-ew-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We tell clients whether they are ready to list, and we keep telling them until they are.',
              }),
            ],
          },
        ],
      };
    case 'relationship-not-transaction':
      return {
        slug,
        category: 'strategy',
        date: t('ins-rn-date', { ns: 'c-rmh-capital', defaultValue: 'February 10, 2026' }),
        iso: '2026-02-10',
        minutes: 1,
        title: t('ax-ins-rn-title', { ns: 'c-rmh-capital', defaultValue: 'How we measure a relationship' }),
        dek: t('ax-ins-rn-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'How we credit bankers for the whole of a client relationship.',
        }),
        author: {
          name: t('person-rahimi', { ns: 'c-rmh-capital', defaultValue: 'Farid Rahimi' }),
          title: t('title-cpo', { ns: 'c-rmh-capital', defaultValue: 'Chief People Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-rn-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Every banker at RMH Capital is credited with the revenue of the relationships they cover, across all six businesses, over a rolling five years. A coverage banker whose client takes a credit facility from Corporate Banking and a hedge from RMH Street is credited with both.',
              }),
              t('ax-ins-rn-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Double-counting is deliberate. We count the relationship fully for everyone who served it, and we pay from a pool set by the firm’s result.',
              }),
            ],
          },
          {
            heading: t('ins-rn-h1', { ns: 'c-rmh-capital', defaultValue: 'The three measures' }),
            paras: [
              t('ax-ins-rn-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Performance against plan, the strength of client relationships and a clean compliance record carry equal weight. A compliance breach outweighs an excellent year. The Operating Committee is measured the same way.',
              }),
            ],
          },
        ],
      };
    case 'patience-premium':
      return {
        slug,
        category: 'markets',
        date: t('ins-pp-date', { ns: 'c-rmh-capital', defaultValue: 'January 15, 2026' }),
        iso: '2026-01-15',
        minutes: 1,
        title: t('ins-pp-title', { ns: 'c-rmh-capital', defaultValue: 'Credit and the patience premium' }),
        dek: t('ax-ins-pp-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Investors who can wait are paid for it, and the balance sheet decides who can.',
        }),
        author: {
          name: t('person-castellanos', { ns: 'c-rmh-capital', defaultValue: 'Miriam Castellanos' }),
          title: t('title-cfo', { ns: 'c-rmh-capital', defaultValue: 'Chief Financial Officer' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-pp-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Most of the return on lending pays for bearing time and illiquidity. The money cannot be called back early, and the borrower’s circumstances change before it is repaid. The lenders who capture the return can afford to hold.',
              }),
              t('ax-ins-pp-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'That is a property of the lender’s balance sheet. A firm funded with short-term money must sell when its funding runs, and a firm funded long can wait.',
              }),
            ],
          },
          {
            heading: t('ins-pp-h1', { ns: 'c-rmh-capital', defaultValue: 'How we fund' }),
            paras: [
              t('ax-ins-pp-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We match the term of our funding to the term of our lending, hold more liquidity than the rules require and keep the firm’s own capital in the businesses that take the longest risks. It is the old Venetian practice of never lending what you might need back tomorrow.',
              }),
            ],
          },
        ],
      };
    case 'founders-first-call':
      return {
        slug,
        category: 'venture-capital',
        date: t('ins-ff-date', { ns: 'c-rmh-capital', defaultValue: 'December 3, 2025' }),
        iso: '2025-12-03',
        minutes: 1,
        title: t('ins-ff-title', { ns: 'c-rmh-capital', defaultValue: 'The case for being a founder’s first call' }),
        dek: t('ax-ins-ff-dek-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'A founder calls first the person who is useful when almost nobody else is.',
        }),
        author: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
        },
        sections: [
          {
            paras: [
              t('ax-ins-ff-p1-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The first person a founder calls with bad news is the person they call with good news too. Being that person depends on being useful when almost nobody else is.',
              }),
              t('ax-ins-ff-p2-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'In practice that means answering the phone for payroll that will not clear on Friday or a contract that needs reading tonight. RMHCombinator partners carry the numbers of a banker and a consultant in the firm for these calls.',
              }),
            ],
          },
          {
            heading: t('ins-ff-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it lasts' }),
            paras: [
              t('ax-ins-ff-p3-r3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A relationship formed before there was anything to sell lasts, because it was never about selling. Our terms give the firm no right to a founder’s later rounds or sale, and the calls keep coming.',
              }),
            ],
          },
        ],
      };
  }
}
