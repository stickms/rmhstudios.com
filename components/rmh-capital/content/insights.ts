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
      return t('ax-cat-risk', { ns: 'c-rmh-capital', defaultValue: 'Risk & regulation' });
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
  dek: string;
  author: { name: string; title: string };
  sections: InsightSection[];
  pull?: string;
  /** A transaction or business this article is about. */
  related?: { kind: 'deal' | 'business'; id: string; label: string };
}

const OKPARA = (t: CapT) => ({
  name: t('person-okpara', { ns: 'c-rmh-capital', defaultValue: 'Adaeze Okpara' }),
  title: t('title-ceo', { ns: 'c-rmh-capital', defaultValue: 'Chair & Chief Executive Officer' }),
});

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

/** The article, with its read time worked out from its real length. */
export function getInsight(t: CapT, slug: InsightSlug): Insight {
  const a = buildInsight(t, slug);
  return { ...a, minutes: readMinutes(a.sections) };
}

function buildInsight(t: CapT, slug: InsightSlug): Insight {
  switch (slug) {
    case 'letter-to-partners-2026':
      return {
        slug,
        category: 'letters',
        date: t('ins-l26-date', { ns: 'c-rmh-capital', defaultValue: 'December 1, 2026' }),
        iso: '2026-12-01',
        minutes: 9,
        title: t('ins-l26-title', { ns: 'c-rmh-capital', defaultValue: 'Letter to our partners, 2026' }),
        dek: t('ins-l26-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'What one firm across six businesses cost us this year, what it earned, and what we will not do next year.',
        }),
        author: OKPARA(t),
        sections: [
          {
            paras: [
              t('ins-l26-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'To our partners. Every year I write down what the firm promised, and then whether it kept the promise. The promise has not changed since the first letter: one firm that follows a client across the whole arc of its life, from the first cheque to the last sale, instead of six businesses that happen to share a logo.',
              }),
              t('ins-l26-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'This was the first year all six businesses acted on a single mandate. In the NvidiAMD combination, RMHan Stanley advised the boards, RMH Street hedged the financing and kept the index funds supplied, RMHcKinsey planned the integration from the first board discussion, and RMHstone agreed to buy the business the regulators will ask the combined company to sell. Nobody had to be introduced to anybody. That is what the client record is for.',
              }),
            ],
          },
          {
            heading: t('ins-l26-h1', { ns: 'c-rmh-capital', defaultValue: 'What it cost' }),
            paras: [
              t('ins-l26-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Integration is not free. We declined about a third of the mandates we were offered, most because a second business already had a relationship that the mandate would have put at risk. We kept two ethics walls that cost us fees we could see, and research that was restricted for most of the autumn. A federation of product lines would have taken those fees. We did not.',
              }),
              t('ins-l26-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We also paid our people on the value of the relationship rather than the size of their own deals, which meant paying some bankers more for work that showed up in another business’s revenue. Farid Rahimi and Miriam Castellanos rebuilt the compensation framework to make that arithmetic visible to everyone it touches. Several senior people left over it. The ones who stayed asked for it.',
              }),
            ],
          },
          {
            heading: t('ins-l26-h2', { ns: 'c-rmh-capital', defaultValue: 'What we will not do' }),
            paras: [
              t('ins-l26-p5', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We will not open a seventh business next year, though we have been asked to. We will not add a regional chief executive before we know what the seat is for. And we will not let any business head win an argument against Risk, Legal or Compliance; Hana Iwasaki, Priya Bhattacharya and Nadia Haddad keep their direct line to the Board’s Audit & Risk Committee, and I will keep defending it.',
              }),
              t('ax-insights-l26-p6', {
                ns: 'c-rmh-capital',
                defaultValue: 'Thank you for the patience you have shown us, and for the trust behind it.',
              }),
            ],
          },
        ],
        pull: t('ins-l26-pull', {
          ns: 'c-rmh-capital',
          defaultValue: 'Patience is not a strategy on its own. It is the condition that lets a strategy work.',
        }),
      };
    case 'letter-to-partners-2025':
      return {
        slug,
        category: 'letters',
        date: t('ins-l25-date', { ns: 'c-rmh-capital', defaultValue: 'December 2, 2025' }),
        iso: '2025-12-02',
        minutes: 7,
        title: t('ins-l25-title', { ns: 'c-rmh-capital', defaultValue: 'Letter to our partners, 2025' }),
        dek: t('ins-l25-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The year the client record went live across every business, and why we turned down growth to do it.',
        }),
        author: OKPARA(t),
        sections: [
          {
            paras: [
              t('ins-l25-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'To our partners. In March the single client record went live in all six businesses. For the first time a banker in New York, a trader in London and a consultant in Singapore saw the same client, the same open mandates and the same restrictions, at the same moment.',
              }),
              t('ins-l25-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Samuel Mwangi’s team took nineteen months to build it and nine to migrate it. We froze new client onboarding for six weeks in the spring to finish the migration rather than run two records side by side. It was the right decision and an expensive one: six weeks of clients we did not take on.',
              }),
            ],
          },
          {
            heading: t('ins-l25-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it mattered' }),
            paras: [
              t('ins-l25-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A firm that claims to be one relationship has to be able to see the relationship. Before March, Yusuf Barakat’s coverage teams kept the picture in their heads and in spreadsheets that disagreed with each other. Now a conflict check runs in minutes rather than days, and the Chief Compliance Officer sees every wall the moment it goes up.',
              }),
              t('ins-l25-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The record is not a sales tool. Nobody is paid for cross-selling, and the record will not tell a banker what to pitch. It tells them what the firm already knows, and what it is not allowed to use.',
              }),
            ],
          },
          {
            heading: t('ins-l25-h2', { ns: 'c-rmh-capital', defaultValue: 'Next year' }),
            paras: [
              t('ins-l25-p5', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHstone raises its first long-dated fund, with the partners as its largest investor. RMHCombinator moves to two batches a year. And we will measure every leader in the firm on the same three things, in equal measure: performance against plan, the strength of client relationships, and a compliance record without a blemish. Get one without the others, and you have not done the job.',
              }),
            ],
          },
        ],
      };
    case 'capital-cycle-2026':
      return {
        slug,
        category: 'markets',
        date: t('ins-cc-date', { ns: 'c-rmh-capital', defaultValue: 'November 24, 2026' }),
        iso: '2026-11-24',
        minutes: 6,
        title: t('ax-ins-cc-title', { ns: 'c-rmh-capital', defaultValue: 'The 2026 capital cycle' }),
        dek: t('ins-cc-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'How issuance, M&A and private capital behaved this year, and the three questions our clients asked before acting.',
        }),
        author: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets', { ns: 'c-rmh-capital', defaultValue: 'Head of Markets' }),
        },
        sections: [
          {
            paras: [
              t('ins-cc-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We do not publish forecasts, and this is not one. It is a record of what our clients asked us this year when they were deciding whether to raise, buy or wait, because the questions were more consistent than the markets were.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h1', { ns: 'c-rmh-capital', defaultValue: 'Can we do this twice?' }),
            paras: [
              t('ins-cc-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Boards that raised capital this year wanted to know whether they could raise it again on similar terms in eighteen months if they had to. The issuers who moved were the ones whose answer did not depend on the window staying open: a credit history, a reporting record, and a lender who already knew them.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h2', { ns: 'c-rmh-capital', defaultValue: 'Who else is at the table?' }),
            paras: [
              t('ins-cc-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'In M&A, the first question was not price but who else would bid, and whether a private buyer with patient money could outlast a strategic one. Several of our sell-side clients ran a narrower process than they could have, to keep the buyer they wanted.',
              }),
            ],
          },
          {
            heading: t('ins-cc-h3', { ns: 'c-rmh-capital', defaultValue: 'What happens if we are wrong?' }),
            paras: [
              t('ins-cc-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The best decisions we saw were made by clients who had written down, before acting, what they would do if the decision turned out badly. That is not caution. It is what lets conviction survive contact with a bad quarter.',
              }),
              t('ins-cc-p5', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Our job is to make sure each of those questions has an answer before the client needs it. That is most of what we mean by discipline.',
              }),
            ],
          },
        ],
        pull: t('ins-cc-pull', {
          ns: 'c-rmh-capital',
          defaultValue: 'Write down what you will do if you are wrong. Then act.',
        }),
      };
    case 'founder-led-targets':
      return {
        slug,
        category: 'investment-banking',
        date: t('ins-fl-date', { ns: 'c-rmh-capital', defaultValue: 'October 30, 2026' }),
        iso: '2026-10-30',
        minutes: 6,
        title: t('ins-fl-title', { ns: 'c-rmh-capital', defaultValue: 'Why founder-led targets are reshaping M&A' }),
        dek: t('ins-fl-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'The fastest-growing targets are run by their founders. That changes who wins the mandate, and how a sale is run.',
        }),
        author: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib', { ns: 'c-rmh-capital', defaultValue: 'Head of Investment Banking' }),
        },
        sections: [
          {
            paras: [
              t('ins-fl-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A founder selling a company is selling something they built with their own hands, and usually the only company they have ever run. They do not want a beauty parade of banks. They want the person they already trust to tell them whether to sell at all.',
              }),
              t('ins-fl-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'That person is often whoever wrote the first cheque or opened the first bank account. It is one reason we built the firm the way we did: the banker who advises on the sale is introduced by the partner who backed the seed round, and the founder has known both for years.',
              }),
            ],
          },
          {
            heading: t('ins-fl-h1', { ns: 'c-rmh-capital', defaultValue: 'How the sale changes' }),
            paras: [
              t('ins-fl-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Founder-led sales run on terms other than price: what happens to the team, the name, the product the founder still cares about. We put those terms in the first draft of the process letter, not the last, so bidders compete on them from the start.',
              }),
              t('ins-fl-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'And we tell founders when not to sell. About a third of the sale mandates we were offered this year we declined or deferred, most because the company would be worth more, to its founder and to a buyer, in two years.',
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
        minutes: 5,
        title: t('ins-sc-title', {
          ns: 'c-rmh-capital',
          defaultValue: 'Building a single client view across six businesses',
        }),
        dek: t('ax-ins-sc-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'The engineering behind one shared client record.',
        }),
        author: {
          name: t('person-mwangi', { ns: 'c-rmh-capital', defaultValue: 'Samuel Mwangi' }),
          title: t('title-cto', { ns: 'c-rmh-capital', defaultValue: 'Chief Technology Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-sc-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The client record is a ledger, not a database of contacts. Every fact in it is an entry with a date, a source and the business that wrote it, and nothing is ever overwritten; a correction is a new entry that points at the old one. That is how a bank has kept books since Venice, and it turns out to be how you keep six businesses honest with each other too.',
              }),
            ],
          },
          {
            heading: t('ins-sc-h1', { ns: 'c-rmh-capital', defaultValue: 'Walls in the schema' }),
            paras: [
              t('ins-sc-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Ethics walls are enforced by the record itself. An entry made inside a walled mandate is visible to the mandate team and to Compliance, and to nobody else, whatever their seniority. A banker can see that a wall exists around a client; they cannot see what is behind it.',
              }),
              t('ins-sc-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Conflict checks read the whole record in one query. Before March 2025 a check took two to four days of emails between businesses; it now takes under five minutes, and every one is logged.',
              }),
            ],
          },
          {
            heading: t('ins-sc-h2', { ns: 'c-rmh-capital', defaultValue: 'What it will not do' }),
            paras: [
              t('ins-sc-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The record makes no recommendations. We were asked many times to add a list of “next best products” for each client and declined every time. The record tells a banker what the firm knows. Judgement about what to do with it stays with people.',
              }),
            ],
          },
        ],
        pull: t('ins-sc-pull', {
          ns: 'c-rmh-capital',
          defaultValue: 'Nothing is ever overwritten. A correction is a new entry that points at the old one.',
        }),
      };
    case 'integrated-platform':
      return {
        slug,
        category: 'strategy',
        date: t('ins-ip-date', { ns: 'c-rmh-capital', defaultValue: 'September 18, 2026' }),
        iso: '2026-09-18',
        minutes: 7,
        title: t('ins-ip-title', {
          ns: 'c-rmh-capital',
          defaultValue: 'The integrated platform: an old idea, finally workable',
        }),
        dek: t('ins-ip-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'From the Medici branch system to the universal bank: why the full-arc firm failed before and what changed.',
        }),
        author: {
          name: t('person-marchetti', { ns: 'c-rmh-capital', defaultValue: 'Giulia Marchetti' }),
          title: t('title-cso', { ns: 'c-rmh-capital', defaultValue: 'Chief Strategy Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-ip-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Medici bank of the fifteenth century was not one bank. It was a set of partnerships, one per branch, each with its own capital and its own books, held together by a controlling partner in Florence. The structure contained losses; when the London branch failed, Florence did not have to fail with it. It also meant no branch ever saw the whole client.',
              }),
              t('ins-ip-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Every attempt at a full-service bank since has run into the same trade. Integrate, and you see the client whole but concentrate the risk and the conflicts. Separate, and you contain both but serve the client in pieces.',
              }),
            ],
          },
          {
            heading: t('ins-ip-h1', { ns: 'c-rmh-capital', defaultValue: 'What changed' }),
            paras: [
              t('ins-ip-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Two things. First, the record: a shared ledger of the client that enforces walls in software rather than in corridors, so integration no longer means everyone knowing everything. Second, capital rules that make each business hold capital for its own risk, so integration no longer means one business quietly funding another.',
              }),
              t('ins-ip-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'What has not changed is incentives. A firm can share a record and still be six fiefdoms if each business head is paid for their own revenue. That is the part we spend most of our time on.',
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
        minutes: 5,
        title: t('ax-ins-mm-title', { ns: 'c-rmh-capital', defaultValue: 'Liquidity for the mid-market' }),
        dek: t('ins-mm-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Below the bulge-bracket threshold, institutions trade in the dark. A case for serving them properly.',
        }),
        author: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets', { ns: 'c-rmh-capital', defaultValue: 'Head of Markets' }),
        },
        sections: [
          {
            paras: [
              t('ins-mm-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A regional pension fund with four billion under management trades often enough to need a real desk, and rarely enough that the largest banks route its calls to whoever is free. It gets research it did not ask for and execution nobody measures.',
              }),
              t('ins-mm-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMH Street was built for that client. Every order is measured against arrival price and reported back monthly, including the bad fills. Research is unbundled and published on a calendar. A senior trader takes the call.',
              }),
            ],
          },
          {
            heading: t('ins-mm-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it pays' }),
            paras: [
              t('ins-mm-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Mid-market institutions are loyal when they are served well, because so few are. They also sit next to the companies the rest of the firm banks: the endowment of the university we advise, the pension fund of the company we lend to. Serving them is part of serving the arc.',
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
        minutes: 9,
        title: t('ins-ai-title', {
          ns: 'c-rmh-capital',
          defaultValue: 'From accelerator to IPO: anatomy of a ten-year relationship',
        }),
        dek: t('ax-ins-ai-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'How a first cheque compounds into banking, advisory and capital-markets work over a decade.',
        }),
        author: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
        },
        sections: [
          {
            paras: [
              t('ins-ai-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'This is the arc as we hope it runs, year by year, for a company that joins an RMHCombinator batch. Few companies will follow it exactly. It is the shape we build the firm around.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h1', { ns: 'c-rmh-capital', defaultValue: 'Years one to three' }),
            paras: [
              t('ins-ai-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The batch: twelve weeks, standard terms, a partner’s office hours. Corporate Banking opens the operating account on day one. The seed fund follows on if the company finds its first customers. The founders meet a coverage banker once a year, for coffee, with nothing to sell.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h2', { ns: 'c-rmh-capital', defaultValue: 'Years four to seven' }),
            paras: [
              t('ins-ai-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A first credit facility, small and secured, which grows as the company reports its numbers. RMH Street hedges its first foreign-currency contracts. RMHcKinsey may help it open a second market. If it buys a competitor, RMHan Stanley advises.',
              }),
            ],
          },
          {
            heading: t('ins-ai-h3', { ns: 'c-rmh-capital', defaultValue: 'Years eight to ten' }),
            paras: [
              t('ins-ai-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A listing, or a sale, or neither. If the founders want liquidity without giving up control, RMHstone can buy a minority stake. If they list, Equity Capital Markets runs the offering with a credit history the firm has watched for a decade.',
              }),
              t('ins-ai-p5', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'At no point is the company obliged to use us. Each step is a mandate we have to win. The advantage is only that we have been in the room for all the others.',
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
        minutes: 6,
        title: t('ins-ah-title', {
          ns: 'c-rmh-capital',
          defaultValue: 'Underwriting affordable housing through the cycle',
        }),
        dek: t('ins-ah-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'What LIHTC and HUD structures look like when you hold them for fifteen years instead of flipping them in three.',
        }),
        author: {
          name: t('person-sandoval', { ns: 'c-rmh-capital', defaultValue: 'Marco Sandoval' }),
          title: t('title-mp-pe', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHstone' }),
        },
        sections: [
          {
            paras: [
              t('ins-ah-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The federal Low-Income Housing Tax Credit requires a property to stay affordable for a fifteen-year compliance period, and usually longer under an extended-use agreement. Many owners plan from the start to sell at year fifteen, when the credits are spent and the rents can be reset.',
              }),
              t('ins-ah-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHstone underwrites to hold past that point. We price a property on its rents as affordable housing indefinitely, not on what it might fetch as market-rate housing later, and we commit to tenants in writing that the rents will not reset on our watch.',
              }),
            ],
          },
          {
            heading: t('ins-ah-h1', { ns: 'c-rmh-capital', defaultValue: 'What that changes' }),
            paras: [
              t('ins-ah-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'It changes what we spend on maintenance, because we will own the roof when it needs replacing. It changes the financing, which is long, fixed and often insured under HUD programmes. And it changes who wants to invest alongside us: pension funds and endowments with obligations that run as long as ours.',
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
        minutes: 8,
        title: t('ax-ins-vb-title', { ns: 'c-rmh-capital', defaultValue: 'Reading Volcker and Basel' }),
        dek: t('ax-ins-vb-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'How a disciplined firm reads capital rules without overreacting to them.',
        }),
        author: {
          name: t('person-haddad', { ns: 'c-rmh-capital', defaultValue: 'Nadia Haddad' }),
          title: t('title-cco-compliance', { ns: 'c-rmh-capital', defaultValue: 'Chief Compliance Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-vb-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Volcker Rule keeps a bank that takes insured deposits from trading for its own account. The Basel III framework, in its latest revision, changes how much capital a bank must hold against the risks it does take. Both are often described as costs. We find it more useful to read them as a specification.',
              }),
            ],
          },
          {
            heading: t('ins-vb-h1', { ns: 'c-rmh-capital', defaultValue: 'Reading the rule, not the headline' }),
            paras: [
              t('ins-vb-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'When a proposal is published, Compliance and Risk write a single note for the Executive Committee: what the rule requires, what it would cost each business in capital, and what we would change. Nobody acts on the headline. Twice this year that note concluded that a widely reported change did not affect us at all.',
              }),
              t('ins-vb-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Because each business holds capital for its own risk, a rule change shows up as a number in one business’s plan rather than a firm-wide scramble. That is what we mean by staying nimble.',
              }),
            ],
          },
          {
            heading: t('ins-vb-h2', { ns: 'c-rmh-capital', defaultValue: 'Independence' }),
            paras: [
              t('ins-vb-p4', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The Chief Compliance Officer reports to the Chief Executive and has a direct line to the Board’s Audit & Risk Committee. No business head can overrule her. That is written into the firm’s governance, and it is the single most valuable thing about it.',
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
        minutes: 4,
        title: t('ins-rt-title', { ns: 'c-rmh-capital', defaultValue: 'What real-time risk infrastructure changes' }),
        dek: t('ins-rt-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'When the firm sees exposure as it forms, risk discipline stops being a quarterly exercise.',
        }),
        author: {
          name: t('person-iwasaki', { ns: 'c-rmh-capital', defaultValue: 'Hana Iwasaki' }),
          title: t('title-cro', { ns: 'c-rmh-capital', defaultValue: 'Chief Risk Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-rt-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Until last year the firm’s exposure to a single client was assembled once a day, overnight, from six systems. A loan, a hedge and an underwriting commitment to the same company could all be agreed on the same afternoon, and the total would be visible the next morning.',
              }),
              t('ins-rt-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Exposure is now computed as each commitment is entered, against limits that every banker and trader can see. A commitment that would breach a limit is stopped before it is made, not explained after.',
              }),
            ],
          },
          {
            heading: t('ins-rt-h1', { ns: 'c-rmh-capital', defaultValue: 'The cultural part' }),
            paras: [
              t('ins-rt-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The harder change was to stop treating risk as the function that says no at the end. When the limit is visible from the start, the conversation with Risk happens at the start too, and most deals are shaped to fit long before they reach a committee.',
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
        minutes: 5,
        title: t('ax-ins-ew-title', { ns: 'c-rmh-capital', defaultValue: 'Equity markets reopen' }),
        dek: t('ax-ins-ew-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'Issuers that prepared during the quiet are the ones moving first.',
        }),
        author: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib', { ns: 'c-rmh-capital', defaultValue: 'Head of Investment Banking' }),
        },
        sections: [
          {
            paras: [
              t('ins-ew-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A listing takes months to prepare and days to price. The companies that list when conditions allow are the ones that did the months of work before anyone knew when that would be: audited accounts on a public-company timetable, a board with independent directors, and a story that does not depend on the market’s mood.',
              }),
            ],
          },
          {
            heading: t('ins-ew-h1', { ns: 'c-rmh-capital', defaultValue: 'What readiness means' }),
            paras: [
              t('ins-ew-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We ask clients considering a listing to run as a public company for four quarters first: close the books in the same number of days, report to the board on the same calendar, and hold a mock earnings call. Most find something to fix. All of them are glad they found it in private.',
              }),
              t('ins-ew-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We do not tell clients when to list. We tell them whether they are ready to, and we keep telling them until they are.',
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
        minutes: 6,
        title: t('ax-ins-rn-title', { ns: 'c-rmh-capital', defaultValue: 'How we measure a relationship' }),
        dek: t('ins-rn-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Lifetime client value sounds like a slogan. Here is how it changes pay, coverage and the deals we decline.',
        }),
        author: {
          name: t('person-rahimi', { ns: 'c-rmh-capital', defaultValue: 'Farid Rahimi' }),
          title: t('title-cpo', { ns: 'c-rmh-capital', defaultValue: 'Chief People Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-rn-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Every banker at RMH Capital is credited with the revenue of the relationships they cover, across all six businesses, over a rolling five years. A coverage banker whose client takes a credit facility from Corporate Banking and then a hedge from RMH Street is credited with both, and so is the banker who arranged each.',
              }),
              t('ins-rn-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Double-counting is deliberate. A federation of product lines splits the credit and then fights over the split; we count the relationship fully for everyone who served it and pay from a pool set by the firm’s result, not by the sum of the claims.',
              }),
            ],
          },
          {
            heading: t('ins-rn-h1', { ns: 'c-rmh-capital', defaultValue: 'The three measures' }),
            paras: [
              t('ins-rn-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Performance against plan, the strength of client relationships, and an unblemished compliance record, weighed equally. A banker with an excellent year and a compliance breach has not had an excellent year. That rule applies to the Executive Committee too.',
              }),
            ],
          },
        ],
        pull: t('ins-rn-pull', {
          ns: 'c-rmh-capital',
          defaultValue: 'Get one without the others, and you have not done the job.',
        }),
      };
    case 'patience-premium':
      return {
        slug,
        category: 'markets',
        date: t('ins-pp-date', { ns: 'c-rmh-capital', defaultValue: 'January 15, 2026' }),
        iso: '2026-01-15',
        minutes: 7,
        title: t('ins-pp-title', { ns: 'c-rmh-capital', defaultValue: 'Credit and the patience premium' }),
        dek: t('ins-pp-dek', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Why the investors willing to wait are paid for it, and how a firm builds the balance sheet to be one of them.',
        }),
        author: {
          name: t('person-castellanos', { ns: 'c-rmh-capital', defaultValue: 'Miriam Castellanos' }),
          title: t('title-cfo', { ns: 'c-rmh-capital', defaultValue: 'Chief Financial Officer' }),
        },
        sections: [
          {
            paras: [
              t('ins-pp-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Most of the return on lending is paid for bearing time and illiquidity: lending money that cannot be called back early, to borrowers whose circumstances will change before it is repaid. The lenders who capture it are the ones who can afford not to sell at the wrong moment.',
              }),
              t('ins-pp-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'That is a property of the lender’s balance sheet, not of their judgement. A firm funded with short-term money must sell when its funding runs; a firm funded long can wait.',
              }),
            ],
          },
          {
            heading: t('ins-pp-h1', { ns: 'c-rmh-capital', defaultValue: 'How we fund' }),
            paras: [
              t('ins-pp-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'We match the term of our funding to the term of our lending, hold more liquidity than the rules require, and keep the firm’s own capital in the businesses that take the longest risks. None of this is clever. It is the old Venetian practice of never lending what you might need back tomorrow.',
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
        minutes: 5,
        title: t('ins-ff-title', { ns: 'c-rmh-capital', defaultValue: 'The case for being a founder’s first call' }),
        dek: t('ins-ff-dek', {
          ns: 'c-rmh-capital',
          defaultValue: 'Pre-institutional relationships are the most exclusive, and the most durable, in finance.',
        }),
        author: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
        },
        sections: [
          {
            paras: [
              t('ins-ff-p1', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'The first person a founder calls with bad news is the person they will call with good news too. Being that person is not a matter of the size of the cheque. It is being useful at a time when almost nobody else is.',
              }),
              t('ins-ff-p2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'In practice that means answering the phone: payroll that will not clear on Friday, a customer contract that needs reading tonight, a co-founder leaving. RMHCombinator partners carry the numbers of a banker, a lawyer and a consultant in the firm for exactly these calls, and they use them.',
              }),
            ],
          },
          {
            heading: t('ins-ff-h1', { ns: 'c-rmh-capital', defaultValue: 'Why it lasts' }),
            paras: [
              t('ins-ff-p3', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'A relationship formed before there was anything to sell is the hardest for a competitor to displace, because it was never about selling. We do not ask for anything in return for it, and we do not write rights to future mandates into our terms. The calls keep coming anyway.',
              }),
            ],
          },
        ],
      };
  }
}
