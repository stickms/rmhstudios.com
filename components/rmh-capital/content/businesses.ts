/**
 * RMH Capital's six businesses: the one list the home arc, the businesses
 * rotunda, each business's own page (`/rmh-capital/businesses/$id`), the nav
 * menu and the footer all read. Every string is a literal `t()` call.
 *
 * The ids are the allow-list in `lib/rmh-capital/ids.ts`. The leaders are the
 * firm's fiction, as `docs/people.md` sets them out: titles exactly as written
 * there, and nobody in the firm gives a market view.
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
  motto: string;
  /** The one-line description used on cards and in the menu. */
  short: string;
  lede: string;
  body: string[];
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
        motto: t('biz-ib-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Advise and raise.' }),
        short: t('biz-ib-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'M&A advisory, equity and debt capital markets, and leveraged finance for companies at every scale.',
        }),
        lede: t('ib-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'We advise companies on the decisions that define them — mergers and acquisitions, public offerings, and complex financings. Sector teams pair deep industry knowledge with the full reach of the platform, so a single mandate can draw on markets, lending, and capital across the firm.',
        }),
        body: [
          t('ax-biz-ib-body-1b', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHan Stanley is organised by sector first and product second. The coverage banker brings in the product desks, never the other way round. A client meets one senior banker who answers for the whole mandate.',
          }),
          t('hb-ib-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Every mandate is staffed with a written conflict check before the first meeting and an ethics wall the day it is signed. When RMH Street research covers the client, its analysts are restricted for the life of the mandate, and the restriction is logged in the client record where the Chief Compliance Officer can see it.',
          }),
        ],
        capabilities: [
          {
            name: t('ib-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Mergers & acquisitions' }),
            line: t('hb-ib-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Buy-side and sell-side advice, fairness opinions, defence and activism response.',
            }),
          },
          {
            name: t('ib-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Equity capital markets' }),
            line: t('hb-ib-cap-2-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'IPOs, direct listings, follow-ons, block trades and convertible bonds.',
            }),
          },
          {
            name: t('ib-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Debt capital markets' }),
            line: t('hb-ib-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Investment-grade and high-yield bonds, liability management and ratings advice.',
            }),
          },
          {
            name: t('ib-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Leveraged finance' }),
            line: t('hb-ib-cap-4-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Acquisition financing, bridge facilities and sponsor-backed term loans.',
            }),
          },
          {
            name: t('ib-cap-5', { ns: 'c-rmh-capital', defaultValue: 'Industry coverage' }),
            line: t('ax-biz-ib-cap-5-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'From semiconductors to higher education.',
            }),
          },
        ],
        figures: [
          { value: '41', label: t('hb-ib-fig-1', { ns: 'c-rmh-capital', defaultValue: 'Mandates closed in 2026' }) },
          {
            value: '11',
            label: t('hb-ib-fig-2', { ns: 'c-rmh-capital', defaultValue: 'Sector teams owning the relationship' }),
          },
          {
            value: '1 in 3',
            label: t('hb-ib-fig-3', { ns: 'c-rmh-capital', defaultValue: 'Mandates offered that we declined' }),
          },
        ],
        handoffs: [
          t('hb-ib-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'A bridge facility is arranged with Corporate Banking and refinanced by Debt Capital Markets.',
          }),
          t('hb-ib-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHcKinsey plans the integration from the first board discussion, not after closing.',
          }),
          t('hb-ib-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'A business divested to clear regulators can find its next owner in RMHstone.',
          }),
        ],
        leader: {
          name: t('person-quintero', { ns: 'c-rmh-capital', defaultValue: 'Beatriz Quintero' }),
          title: t('title-head-ib', { ns: 'c-rmh-capital', defaultValue: 'Head of Investment Banking' }),
          quote: t('ax-biz-ib-quote-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'We are paid to be right, not to be busy.',
          }),
        },
      };
    case 'markets':
      return {
        id,
        ordinal: 2,
        name,
        alias: 'RMH Street',
        motto: t('biz-markets-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Execute and access.' }),
        short: t('biz-markets-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Sales, trading, research, and liquidity across equities, credit, and rates for institutional clients.',
        }),
        lede: t('markets-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Our markets business connects institutional clients to liquidity across equities, credit, and rates. Sales, trading, and research work as one team, delivering execution, market intelligence, and a clear read on conditions — built to serve the mid-market clients larger banks overlook.',
        }),
        body: [
          t('ax-biz-mk-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMH Street was built for the institutions that sit below the bulge-bracket threshold: regional pension funds, endowments, family offices and asset managers. They trade often enough to need a real desk and seldom enough to be served last by everyone else.',
          }),
          t('ax-biz-mk-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Execution is measured against arrival price on every order. Research is paid for separately and published on a fixed calendar, so a note never appears the morning a desk needs to move a position.',
          }),
          t('hb-mk-body-3', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Market-making risk sits inside limits set by the Chief Risk Officer, not by the desk head, and the limits are visible to every trader in real time. The desk can say no to a trade; it cannot say yes beyond its line.',
          }),
        ],
        capabilities: [
          {
            name: t('markets-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Equities' }),
            line: t('ax-biz-mk-cap-1-trading', {
              ns: 'c-rmh-capital',
              defaultValue: 'Cash, program and block trading.',
            }),
          },
          {
            name: t('markets-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Credit & rates' }),
            line: t('hb-mk-cap-2-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Corporate bonds, government securities, swaps and hedging.',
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
            line: t('ax-biz-mk-cap-4-restricted', {
              ns: 'c-rmh-capital',
              defaultValue: 'Restricted under every mandate.',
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
        figures: [
          { value: '2,300', label: t('hb-mk-fig-1', { ns: 'c-rmh-capital', defaultValue: 'Institutional clients' }) },
          {
            value: '$1–20',
            unit: t('tomb-unit-billion', { ns: 'c-rmh-capital', defaultValue: 'billion' }),
            label: t('hb-mk-fig-2', {
              ns: 'c-rmh-capital',
              defaultValue: 'The size of the managers we were built for',
            }),
          },
          {
            value: '12',
            label: t('hb-mk-fig-3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Monthly execution reports a year, good months and bad',
            }),
          },
        ],
        handoffs: [
          t('hb-mk-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue: 'Hedges the rate and currency exposure of financings arranged by RMHan Stanley.',
          }),
          t('hb-mk-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'Provides the liquidity index funds need when a combination changes an index.',
          }),
          t('hb-mk-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Gives RMHstone’s portfolio companies a desk when they first issue debt.',
          }),
        ],
        leader: {
          name: t('person-halvorsen', { ns: 'c-rmh-capital', defaultValue: 'Daniel Halvorsen' }),
          title: t('title-head-markets', { ns: 'c-rmh-capital', defaultValue: 'Head of Markets' }),
          quote: t('ax-biz-mk-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'Clients forgive a bad day. They do not forgive hearing about it from someone else.',
          }),
        },
      };
    case 'corporate-banking':
      return {
        id,
        ordinal: 3,
        name,
        motto: t('biz-cb-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Fund and grow.' }),
        short: t('biz-cb-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Credit facilities, structured lending, and treasury solutions that scale with a growing company.',
        }),
        lede: t('corp-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'As companies scale, they need credit that scales with them. We provide revolving facilities, term loans, and structured lending alongside treasury and cash-management solutions — a banking relationship designed to grow into capital markets and advisory as the company matures.',
        }),
        body: [
          t('ax-biz-cb-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Corporate Banking lends from the firm’s own balance sheet. A first facility is small, short and fully secured.',
          }),
          t('hb-cb-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Treasury comes with the credit: operating accounts, payments, foreign exchange and the sweep that moves idle cash into short-dated government paper overnight. A company that banks its cash with us gives us the clearest view of its health there is, and we price its credit on that view.',
          }),
          t('ax-biz-cb-body-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Nobody inherits the client cold, and the first bond prices off a credit history we already hold.',
          }),
        ],
        capabilities: [
          {
            name: t('corp-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Revolving credit' }),
            line: t('hb-cb-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Working-capital lines that grow with reported revenue.',
            }),
          },
          {
            name: t('corp-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Term lending' }),
            line: t('hb-cb-cap-2-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Secured and unsecured term loans, amortising on a written schedule.',
            }),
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
        figures: [
          {
            value: '4',
            label: t('hb-cb-fig-1', {
              ns: 'c-rmh-capital',
              defaultValue: 'Quarters of reported numbers before a facility grows',
            }),
          },
          {
            value: '1',
            label: t('hb-cb-fig-2', {
              ns: 'c-rmh-capital',
              defaultValue: 'Relationship manager per client, from first line to first bond',
            }),
          },
          {
            value: '0',
            label: t('hb-cb-fig-3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Covenants loosened at a banker’s discretion',
            }),
          },
        ],
        handoffs: [
          t('hb-cb-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue: 'Introduces Debt Capital Markets when a client outgrows a bank loan.',
          }),
          t('hb-cb-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'Funds the bridge facilities RMHan Stanley arranges for acquisitions.',
          }),
          t('hb-cb-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Opens the first operating account for every RMHCombinator company.',
          }),
        ],
        leader: {
          name: t('person-bergstrom', { ns: 'c-rmh-capital', defaultValue: 'Ingrid Bergström' }),
          title: t('title-head-cb', { ns: 'c-rmh-capital', defaultValue: 'Head of Corporate Banking' }),
          quote: t('hb-cb-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'We lend slowly at the start so that we never have to call a loan in a hurry.',
          }),
        },
      };
    case 'venture-capital':
      return {
        id,
        ordinal: 4,
        name,
        alias: 'RMHCombinator',
        motto: t('biz-vc-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Back and build.' }),
        short: t('biz-vc-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Early-stage capital, an accelerator, and a venture studio backing founders from the very first round.',
        }),
        lede: t('vc-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'We meet founders at the very beginning. Through an accelerator, an early-stage fund, and a venture studio, we provide first capital, hands-on support, and a network — the start of a relationship that can carry a company all the way to the public markets, with the whole firm behind it.',
        }),
        body: [
          t('ax-biz-vc-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Every company in a batch gets the same terms, published on this site: weekly office hours with a partner and a demo day at the end.',
          }),
          t('ax-biz-vc-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The seed fund follows on in about a third of the batch, and the venture studio starts two or three companies a year: treasury software, compliance tooling, the back office of a bank. The studio’s founders own the majority of what they build.',
          }),
          t('hb-vc-body-3', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Founders can leave the platform whenever they like. Nothing in our terms gives the firm a right to advise on a later round or a sale; we would rather earn the mandate. Most of them stay, and that is the only measure of the accelerator we take seriously.',
          }),
        ],
        capabilities: [
          {
            name: t('vc-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Accelerator' }),
            line: t('ax-biz-vc-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'A twelve-week programme for founders at the very start.',
            }),
          },
          {
            name: t('vc-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Seed & early-stage fund' }),
            line: t('ax-biz-vc-cap-2-follow-on', {
              ns: 'c-rmh-capital',
              defaultValue: 'Follow-on cheques after the accelerator.',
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
            line: t('hb-vc-cap-4-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Banking, legal templates, hiring help and a partner’s phone number.',
            }),
          },
        ],
        figures: [
          {
            value: '2',
            label: t('hb-vc-fig-1', { ns: 'c-rmh-capital', defaultValue: 'Batches a year, spring and autumn' }),
          },
          { value: '40', label: t('hb-vc-fig-2', { ns: 'c-rmh-capital', defaultValue: 'Companies a batch, at most' }) },
          {
            value: '$50',
            label: t('hb-vc-fig-3', { ns: 'c-rmh-capital', defaultValue: 'Our largest public-equity cheque to date' }),
          },
        ],
        handoffs: [
          t('hb-vc-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue: 'Corporate Banking opens every batch company’s operating account on day one.',
          }),
          t('hb-vc-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMHan Stanley meets the founders whose companies reach a Series B.',
          }),
          t('hb-vc-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'The studio builds around problems the other five businesses see from inside.',
          }),
        ],
        leader: {
          name: t('person-said', { ns: 'c-rmh-capital', defaultValue: 'Mahmoud Said' }),
          title: t('title-gmp-vc', { ns: 'c-rmh-capital', defaultValue: 'General Managing Partner, RMHCombinator' }),
          quote: t('ax-biz-vc-quote', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The accelerator is the easy part. The hard part is being worth a founder’s call in year five.',
          }),
        },
      };
    case 'management-consulting':
      return {
        id,
        ordinal: 5,
        name,
        alias: 'RMHcKinsey',
        motto: t('biz-mc-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Strategize and transform.' }),
        short: t('biz-mc-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            "Strategy, operations, and transformation advisory delivered alongside the firm's capital and markets reach.",
        }),
        lede: t('consulting-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            "Strategy and execution advisory, delivered with the firm's capital and markets reach at hand. Our consultants work on the questions that change a company's trajectory — strategy, operations, organization, and digital transformation — and stay accountable for results, not slideware.",
        }),
        body: [
          t('ax-biz-mc-body-1b', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The outcome is written into the engagement letter: a cost line reduced, a plant opened, a system switched off.',
          }),
          t('ax-biz-mc-body-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'Our teams stay through implementation, so a strategy never arrives without the means to pay for it.',
          }),
          t('ax-biz-mc-body-3', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Consulting is walled off from the deal businesses. What a consultant learns inside a client stays inside the engagement.',
          }),
        ],
        capabilities: [
          {
            name: t('consulting-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Corporate strategy' }),
            line: t('hb-mc-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Portfolio choices, market entry and exit, and the case for each.',
            }),
          },
          {
            name: t('consulting-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Operations' }),
            line: t('hb-mc-cap-2-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Cost diagnostics, supply chains and the plant floor.',
            }),
          },
          {
            name: t('consulting-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Organization design' }),
            line: t('hb-mc-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Spans, layers, decision rights and the integration of two companies.',
            }),
          },
          {
            name: t('consulting-cap-4', { ns: 'c-rmh-capital', defaultValue: 'Digital transformation' }),
            line: t('hb-mc-cap-4-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Systems retired as well as systems built, with a date for each.',
            }),
          },
        ],
        figures: [
          {
            value: '1/5',
            label: t('hb-mc-fig-1', {
              ns: 'c-rmh-capital',
              defaultValue: 'Of 2026 fees billed against a written outcome',
            }),
          },
          {
            value: '2',
            label: t('hb-mc-fig-2', {
              ns: 'c-rmh-capital',
              defaultValue: 'Years before a consultant may join that client’s deal team',
            }),
          },
          {
            value: '$225',
            unit: t('tomb-unit-million', { ns: 'c-rmh-capital', defaultValue: 'million' }),
            label: t('hb-mc-fig-3', {
              ns: 'c-rmh-capital',
              defaultValue: 'The largest budget reduction we advised on this year',
            }),
          },
        ],
        handoffs: [
          t('hb-mc-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue: 'Costs every recommendation that needs capital with Corporate Banking first.',
          }),
          t('hb-mc-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'Plans integrations for RMHan Stanley’s mergers from the first board meeting.',
          }),
          t('hb-mc-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Runs the first hundred days for RMHstone’s new portfolio companies.',
          }),
        ],
        leader: {
          name: t('person-achterberg', { ns: 'c-rmh-capital', defaultValue: 'Anouk Achterberg' }),
          title: t('title-mp-mc', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHcKinsey' }),
          quote: t('ax-biz-mc-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'Slideware is cheap. We would rather be measured on what changed after we left.',
          }),
        },
      };
    case 'private-equity':
      return {
        id,
        ordinal: 6,
        name,
        alias: 'RMHstone',
        motto: t('biz-pe-catchphrase', { ns: 'c-rmh-capital', defaultValue: 'Own and compound.' }),
        short: t('biz-pe-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'Growth-equity and impact-housing strategies that let the firm own and build alongside its clients.',
        }),
        lede: t('pe-desc', {
          ns: 'c-rmh-capital',
          defaultValue:
            'At the far end of the arc, we invest our own conviction. Through growth-equity and impact-housing strategies, RMH Capital takes ownership positions alongside the companies and communities we know best — closing the loop between advising a client and building value with them.',
        }),
        body: [
          t('ax-biz-pe-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHstone sells early only when an owner better placed to grow the business asks. The partners’ own money is the largest single commitment in each fund.',
          }),
          t('ax-biz-pe-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Growth equity invests in companies the firm has usually banked for a decade. Impact housing owns affordable rental homes and keeps them affordable past the compliance period, which is where most owners sell.',
          }),
          t('ax-biz-pe-body-3', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHstone never buys a company another RMH business is advising on a sale. The conflicts committee signs off on the rule every year.',
          }),
        ],
        capabilities: [
          {
            name: t('pe-cap-1', { ns: 'c-rmh-capital', defaultValue: 'Growth equity' }),
            line: t('ax-biz-pe-cap-1-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Minority and majority stakes in profitable companies.',
            }),
          },
          {
            name: t('pe-cap-2', { ns: 'c-rmh-capital', defaultValue: 'Impact housing' }),
            line: t('ax-biz-pe-cap-2-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Rental homes under the federal tax-credit and HUD programmes.',
            }),
          },
          {
            name: t('pe-cap-3', { ns: 'c-rmh-capital', defaultValue: 'Co-investment' }),
            line: t('hb-pe-cap-3-line', {
              ns: 'c-rmh-capital',
              defaultValue: 'Our partners and clients alongside the fund, on the same terms.',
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
        figures: [
          { value: '10', label: t('hb-pe-fig-1', { ns: 'c-rmh-capital', defaultValue: 'Years: the default hold' }) },
          {
            value: '15+',
            label: t('hb-pe-fig-2', {
              ns: 'c-rmh-capital',
              defaultValue: 'Years a home stays affordable under our ownership, at least',
            }),
          },
          {
            value: '2',
            label: t('hb-pe-fig-3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Fairness opinions on any sale run by RMHan Stanley',
            }),
          },
        ],
        handoffs: [
          t('hb-pe-hand-1', {
            ns: 'c-rmh-capital',
            defaultValue: 'Buys the businesses a merger must divest, as it will in the NvidiAMD combination.',
          }),
          t('hb-pe-hand-2', {
            ns: 'c-rmh-capital',
            defaultValue: 'Brings RMHcKinsey in for a portfolio company’s first hundred days.',
          }),
          t('hb-pe-hand-3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Gives clients of the whole firm a way to own alongside it.',
          }),
        ],
        leader: {
          name: t('person-sandoval', { ns: 'c-rmh-capital', defaultValue: 'Marco Sandoval' }),
          title: t('title-mp-pe', { ns: 'c-rmh-capital', defaultValue: 'Managing Partner, RMHstone' }),
          quote: t('ax-biz-pe-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'A company we own should never have to wonder whether we are about to leave.',
          }),
        },
      };
  }
}
