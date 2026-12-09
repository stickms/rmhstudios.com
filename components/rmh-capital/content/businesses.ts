/**
 * RMH Capital's six businesses: the one list the journey's Businesses chapter, each business's own page
 * (`/rmh-capital/businesses/$id`), the Team page and the transaction pages all read. Every string is a literal
 * `t()` call. The ids are the allow-list in `lib/rmh-capital/ids.ts`. The leaders are the firm's fiction, as
 * `docs/people.md` sets them out: titles exactly as written there.
 *
 * The words follow `VOICE.md`: one noun-phrase line per business (it carries the house brand as its subject, so no page
 * prints the brand a second time), one line per capability, no machinery. No business carries figures: `figures` stays
 * as an empty list for the code that still reads the type.
 */
import type { BusinessId } from '@/lib/rmh-capital/ids';
import type { CapT, Figure } from './t';

export { BUSINESS_IDS, isBusinessId, type BusinessId } from '@/lib/rmh-capital/ids';

export interface Capability {
  name: string;
  line: string;
}

export interface Business {
  id: BusinessId;
  ordinal: number;
  name: string;
  alias?: string;
  /** The one-line description used on cards and in the menu. */
  short: string;
  capabilities: Capability[];
  figures: Figure[];
  /** Where the business hands a client on to the rest of the firm. */
  handoffs: string[];
  leader: { name: string; title: string; quote: string };
}

/** The business's translated name, for places that need only the label. */
export function businessName(t: CapT, id: BusinessId): string {
  switch (id) {
    case 'investment-banking':
      return t('biz-ib-name', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' });
    case 'markets':
      return t('biz-markets-name', { ns: 'c-rmh-capital', defaultValue: 'Markets' });
    case 'corporate-banking':
      return t('biz-cb-name', { ns: 'c-rmh-capital', defaultValue: 'Corporate Banking' });
    case 'venture-capital':
      return t('biz-vc-name', { ns: 'c-rmh-capital', defaultValue: 'Venture Capital' });
    case 'management-consulting':
      return t('biz-mc-name', { ns: 'c-rmh-capital', defaultValue: 'Management Consulting' });
    case 'private-equity':
      return t('biz-pe-name', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' });
  }
}

export function getBusiness(t: CapT, id: BusinessId): Business {
  const name = businessName(t, id);
  switch (id) {
    case 'investment-banking':
      return {
        id,
        ordinal: 1,
        name,
        alias: 'RMHan Stanley',
        short: t('biz-ib-desc-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHan Stanley advises companies on mergers, acquisitions, listings and financings.',
        }),
        capabilities: [
          {
            name: t('ib-cap-1-r3', { ns: 'c-rmh-capital', defaultValue: 'Mergers and acquisitions' }),
            line: t('hb-ib-cap-1-line-r3', { ns: 'c-rmh-capital', defaultValue: 'Advice to buyers and sellers.' }),
          },
          {
            name: t('ib-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Equity capital markets' }),
            line: t('hb-ib-cap-2-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Public offerings and direct listings.',
            }),
          },
          {
            name: t('ib-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Debt capital markets' }),
            line: t('hb-ib-cap-3-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Investment-grade and high-yield bonds.',
            }),
          },
          {
            name: t('ib-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Leveraged finance' }),
            line: t('hb-ib-cap-4-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Acquisition financing and bridge facilities.',
            }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-ib-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Corporate Banking provides bridge loans for our acquisition clients.',
          }),
          t('hb-ib-hand-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHcKinsey provides integration planning for our merger clients.',
          }),
          t('hb-ib-hand-3-r4', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHstone buys the businesses our clients divest.',
          }),
        ],
        leader: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib-r4', { ns: 'c-rmh-capital', defaultValue: 'Head of RMHan Stanley' }),
          quote: t('ax-biz-ib-quote-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Clients pay us for the right answer.',
          }),
        },
      };
    case 'markets':
      return {
        id,
        ordinal: 2,
        name,
        alias: 'RMH Street',
        short: t('biz-markets-desc-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMH Street trades equities, credit and rates for institutional investors.',
        }),
        capabilities: [
          {
            name: t('markets-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Equities' }),
            line: t('ax-biz-mk-cap-1-trading', {
              ns: 'c-rmh-capital',
              defaultValue: 'Cash, program and block trading.',
            }),
          },
          {
            name: t('markets-cap-2-r3', { ns: 'c-rmh-capital', defaultValue: 'Credit and rates' }),
            line: t('hb-mk-cap-2-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Bonds, government securities and swaps.',
            }),
          },
          {
            name: t('markets-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Electronic execution' }),
            line: t('ax-biz-mk-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Algorithms and direct market access.',
            }),
          },
          {
            name: t('markets-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Research' }),
            line: t('ax-biz-mk-cap-4-restricted-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Equity and credit research.',
            }),
          },
          {
            name: t('markets-cap-5', { ns: 'c-rmh-capital', defaultValue: 'Market-making' }),
            line: t('ax-biz-mk-cap-5-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Two-way prices in the names our clients hold.',
            }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-mk-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley brings new share and bond issues to our trading desks.',
          }),
          t('hb-mk-hand-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHstone brings portfolio company debt to our trading desks.',
          }),
          t('hb-mk-hand-3-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Corporate Banking brings lending clients that need rate and currency hedges.',
          }),
        ],
        leader: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets-r4', { ns: 'c-rmh-capital', defaultValue: 'Head of RMH Street' }),
          quote: t('ax-biz-mk-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Our clients trade with one desk that knows their book.',
          }),
        },
      };
    case 'corporate-banking':
      return {
        id,
        ordinal: 3,
        name,
        short: t('biz-cb-desc-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'Credit lines, term loans and treasury services for growing companies.',
        }),
        capabilities: [
          {
            name: t('corp-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Revolving credit' }),
            line: t('hb-cb-cap-1-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Working-capital lines for growing companies.',
            }),
          },
          {
            name: t('corp-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Term lending' }),
            line: t('hb-cb-cap-2-line-r3', { ns: 'c-rmh-capital', defaultValue: 'Secured and unsecured term loans.' }),
          },
          {
            name: t('corp-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Structured finance' }),
            line: t('hb-cb-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Asset-backed lending, receivables finance and equipment leasing.',
            }),
          },
          {
            name: t('corp-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Treasury services' }),
            line: t('ax-biz-cb-cap-4-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Cash management built around the credit line.',
            }),
          },
          {
            name: t('corp-cap-5', { ns: 'c-rmh-capital', defaultValue: 'Relationship banking' }),
            line: t('ax-biz-cb-cap-5-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'A named banker who knows the client’s accounts.',
            }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-cb-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHCombinator introduces new companies that need a first bank.',
          }),
          t('hb-cb-hand-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley brings acquirers that need bridge financing.',
          }),
          t('hb-cb-hand-3-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMH Street provides rate and currency hedging for our lending clients.',
          }),
        ],
        leader: {
          name: t('person-bergstrom', { ns: 'c-rmh-capital', defaultValue: 'Ingrid Bergström' }),
          title: t('title-head-cb', { ns: 'c-rmh-capital', defaultValue: 'Head of Corporate Banking' }),
          quote: t('hb-cb-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'We lend to companies we expect to bank for decades.',
          }),
        },
      };
    case 'venture-capital':
      return {
        id,
        ordinal: 4,
        name,
        alias: 'RMHCombinator',
        short: t('biz-vc-desc-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHCombinator backs founders with an accelerator, seed fund and venture studio.',
        }),
        capabilities: [
          {
            name: t('vc-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Accelerator' }),
            line: t('ax-biz-vc-cap-1-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'A twelve-week program for founders at the start.',
            }),
          },
          {
            name: t('vc-cap-2-r3', { ns: 'c-rmh-capital', defaultValue: 'Seed and early-stage fund' }),
            line: t('ax-biz-vc-cap-2-follow-on-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Follow-on checks after the accelerator.',
            }),
          },
          {
            name: t('vc-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Venture studio' }),
            line: t('ax-biz-vc-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'New companies started in-house, with their founders.',
            }),
          },
          {
            name: t('vc-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Founder services' }),
            line: t('hb-vc-cap-4-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Banking, legal templates and hiring help.',
            }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-vc-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Corporate Banking opens operating accounts for every company in our batches.',
          }),
          t('hb-vc-hand-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley advises our portfolio companies on a sale or a listing.',
          }),
          t('hb-vc-hand-3-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHcKinsey advises our portfolio companies on strategy and operations.',
          }),
        ],
        leader: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
          quote: t('ax-biz-vc-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'We aim to be worth a founder’s call in year five.',
          }),
        },
      };
    case 'management-consulting':
      return {
        id,
        ordinal: 5,
        name,
        alias: 'RMHcKinsey',
        short: t('biz-mc-desc-r4', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHcKinsey advises on strategy, operations and organization.',
        }),
        capabilities: [
          {
            name: t('consulting-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Corporate strategy' }),
            line: t('hb-mc-cap-1-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Portfolio choices and market entry.',
            }),
          },
          {
            name: t('consulting-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Operations' }),
            line: t('hb-mc-cap-2-line-r3', { ns: 'c-rmh-capital', defaultValue: 'Cost reduction and supply chains.' }),
          },
          {
            name: t('consulting-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Organization design' }),
            line: t('hb-mc-cap-3-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Reporting lines and company integration.',
            }),
          },
          {
            name: t('consulting-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Digital transformation' }),
            line: t('hb-mc-cap-4-line-r3', { ns: 'c-rmh-capital', defaultValue: 'Systems built and systems retired.' }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-mc-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley brings merger clients that need integration planning.',
          }),
          t('ax-business-mc-hand-2-r6', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHstone brings new portfolio companies that need a plan for their first 100 days.',
          }),
          t('hb-mc-hand-3-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Corporate Banking brings clients whose strategies need financing.',
          }),
        ],
        leader: {
          name: t('person-achterberg', { ns: 'c-rmh-capital', defaultValue: 'Anouk Achterberg' }),
          title: t('title-mp-mc', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHcKinsey' }),
          quote: t('ax-biz-mc-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'We are measured on what changed after we left.',
          }),
        },
      };
    case 'private-equity':
      return {
        id,
        ordinal: 6,
        name,
        alias: 'RMHstone',
        short: t('biz-pe-desc-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHstone invests in growth equity and affordable housing.',
        }),
        capabilities: [
          {
            name: t('pe-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Growth equity' }),
            line: t('ax-biz-pe-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Minority and majority stakes in profitable companies.',
            }),
          },
          {
            name: t('pe-cap-2-r4', { ns: 'c-rmh-capital', defaultValue: 'Affordable housing' }),
            line: t('ax-biz-pe-cap-2-line-r4', {
              ns: 'c-rmh-capital',
              defaultValue: 'Rental homes under federal programs.',
            }),
          },
          {
            name: t('pe-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Co-investment' }),
            line: t('hb-pe-cap-3-line-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Partners and clients invest alongside the fund.',
            }),
          },
          {
            name: t('pe-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Long-term ownership' }),
            line: t('ax-biz-pe-cap-4-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Patient capital for businesses that compound slowly.',
            }),
          },
        ],
        figures: [],
        handoffs: [
          t('hb-pe-hand-1-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley brings businesses that merger clients must divest.',
          }),
          t('hb-pe-hand-2-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHcKinsey provides operating plans for our portfolio companies.',
          }),
          t('hb-pe-hand-3-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMH Street provides a trading desk for our portfolio companies’ first bond issue.',
          }),
        ],
        leader: {
          name: t('person-sandoval', { ns: 'c-rmh-capital', defaultValue: 'Marco Sandoval' }),
          title: t('title-mp-pe', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHstone' }),
          quote: t('ax-biz-pe-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'We invest in companies we have known for years.',
          }),
        },
      };
  }
}
