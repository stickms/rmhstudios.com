/**
 * RMH Capital's announced transactions: the tombstones on the home page and the
 * Deals index, and each transaction's own page (`/rmh-capital/deals/$id`).
 * RMH Capital is a work of satire and every transaction here is fictional;
 * every page that names one carries the satire notice. Keys and wording are
 * the ones the site shipped with, so their translations carry over.
 */
import type { DealId } from '@/lib/rmh-capital/ids';
import type { CapT, Figure, Term } from './t';

export { DEAL_IDS, isDealId, type DealId } from '@/lib/rmh-capital/ids';

export interface DealRole {
  name: string;
  text: string;
  desks?: Term[];
}

export interface Deal {
  id: DealId;
  /** The announcement date, ISO 8601 (for `<time dateTime>`); the printed date is `tomb.date`. */
  iso: string;
  /** The tombstone. */
  tomb: { record: string; date: string; parties: string; amount: Figure; what: string; firm: string; role: string };
  announced: string;
  heading: string;
  lede: string;
  body: string[];
  figures: Figure[];
  terms: Term[];
  steps?: { when: string; what: string; text: string }[];
  ownership?: { heading: string; text: string; a: { pct: number; who: string }; b: { pct: number; who: string } };
  roles?: { heading: string; intro: string; list: DealRole[] };
  quote?: { text: string; by: string };
  record?: string;
  fine?: { heading?: string; text: string };
}

export function getDeal(t: CapT, id: DealId): Deal {
  const billion = t('tomb-unit-billion', { ns: 'c-rmh-capital', defaultValue: 'billion' });
  const million = t('tomb-unit-million', { ns: 'c-rmh-capital', defaultValue: 'million' });
  const record = t('tomb-record', {
    ns: 'c-rmh-capital',
    defaultValue: 'This announcement appears as a matter of record only.',
  });
  switch (id) {
    case 'rmh-studios':
      return {
        id,
        iso: '2026-11-19',
        tomb: {
          record,
          date: t('tomb-rmhs-date', { ns: 'c-rmh-capital', defaultValue: 'November 19, 2026' }),
          parties: t('tomb-rmhs-parties', { ns: 'c-rmh-capital', defaultValue: 'RMH Studios' }),
          amount: { value: '$50', label: '' },
          what: t('tomb-rmhs-terms-pipe', { ns: 'c-rmh-capital', defaultValue: 'Private investment in public equity' }),
          firm: 'RMHCombinator',
          role: t('tomb-rmhs-role', { ns: 'c-rmh-capital', defaultValue: 'Lead investor' }),
        },
        announced: t('ax-deal-rmhs-announced', {
          ns: 'c-rmh-capital',
          defaultValue: 'Announced November 19, 2026. Mahmoud Said, General Managing Partner, RMHCombinator',
        }),
        heading: t('deals-rmhs-heading-leads', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHCombinator leads $50 PIPE in RMH Studios',
        }),
        lede: t('deals-rmhs-lede-pipe', {
          ns: 'c-rmh-capital',
          defaultValue:
            "Today we're excited to announce that RMHCombinator is leading a $50 private investment in public equity (PIPE) in RMH Studios. We're thrilled to partner with the team as they build the consumer internet platform of the next decade.",
        }),
        body: [
          t('deals-rmhs-body-1-pipe', {
            ns: 'c-rmh-capital',
            defaultValue:
              'When we first met the RMH Studios team, they had already shipped a social feed, eighteen browser games, thirteen full apps, a coin economy and a developer API, and taken the company public, all on no venture capital. We usually meet founders at the very beginning. This time we were a little late, so we did what any disciplined early-stage investor would do and wrote a check anyway.',
          }),
          t('deals-rmhs-body-2-pipe', {
            ns: 'c-rmh-capital',
            defaultValue:
              'We believe the next great consumer company will not be one app. It will be a place: somewhere people post, play, watch, listen, study and build, signed in once. RMH Studios is building that place, with a capital efficiency we have rarely seen. It reached the public markets without raising a venture round, and until today no venture firm owned a single share.',
          }),
          t('deals-rmhs-body-3-pipe', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The investment extends the company’s runway by about one month of hosting. RMH Studios becomes the first public company in the RMHCombinator Fall 2026 batch, and with it gets the whole firm behind it. We could not be more excited to be on this journey with them.',
          }),
        ],
        figures: [
          {
            value: '$50',
            label: t('deals-rmhs-fig-pipe', {
              ns: 'c-rmh-capital',
              defaultValue: 'Private investment in public equity, led by RMHCombinator',
            }),
          },
          {
            value: '$5',
            unit: billion,
            label: t('deals-rmhs-fig-market-cap', {
              ns: 'c-rmh-capital',
              defaultValue: 'Market capitalization at pricing',
            }),
          },
          {
            value: t('deals-rmhs-fig-stake', { ns: 'c-rmh-capital', defaultValue: '0.000001%' }),
            label: t('deals-rmhs-fig-stake-k', {
              ns: 'c-rmh-capital',
              defaultValue: 'Of RMH Studios owned by RMHCombinator',
            }),
          },
        ],
        terms: [
          {
            k: t('deals-rmhs-term-company', { ns: 'c-rmh-capital', defaultValue: 'Company' }),
            v: t('deals-rmhs-term-company-v', { ns: 'c-rmh-capital', defaultValue: 'RMH Studios' }),
          },
          {
            k: t('deals-rmhs-term-transaction', { ns: 'c-rmh-capital', defaultValue: 'Transaction' }),
            v: t('deals-rmhs-term-transaction-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'PIPE, $50, settled in full at signing',
            }),
          },
          {
            k: t('deals-rmhs-term-instrument', { ns: 'c-rmh-capital', defaultValue: 'Instrument' }),
            v: t('deals-rmhs-term-instrument-common', {
              ns: 'c-rmh-capital',
              defaultValue: 'Common stock, bought from the company at the market price with no discount',
            }),
          },
          {
            k: t('deals-rmhs-term-lead', { ns: 'c-rmh-capital', defaultValue: 'Lead investor' }),
            v: t('deals-rmhs-term-lead-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'RMHCombinator, the venture capital business of RMH Capital',
            }),
          },
          {
            k: t('deals-rmhs-term-use', { ns: 'c-rmh-capital', defaultValue: 'Use of proceeds' }),
            v: t('deals-rmhs-term-use-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'About one month of servers, and the domain renewal',
            }),
          },
          {
            k: t('deals-rmhs-term-board', { ns: 'c-rmh-capital', defaultValue: 'Board' }),
            v: t('deals-rmhs-term-board-observer', {
              ns: 'c-rmh-capital',
              defaultValue: 'No board seat. Mahmoud Said joins as an observer',
            }),
          },
        ],
        quote: {
          text: t('deals-rmhs-quote-public', {
            ns: 'c-rmh-capital',
            defaultValue:
              'We back founders who build first and raise later. RMH Studios built everything first, then went public.',
          }),
          by: t('deals-rmhs-quote-attribution', {
            ns: 'c-rmh-capital',
            defaultValue: 'Mahmoud Said, General Managing Partner, RMHCombinator',
          }),
        },
        record: t('deals-rmhs-record', { ns: 'c-rmh-capital', defaultValue: 'RMHCombinator. Back and build.' }),
        fine: {
          text: t('deals-rmhs-disclosure', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The views expressed here are those of the RMHCombinator personnel quoted and are not the views of RMH Capital or its affiliates. This post is not an offer to sell, or a solicitation of an offer to buy, any security. Past performance is not indicative of future results. A $50 check is indicative of very little.',
          }),
        },
      };
    case 'nvidiamd':
      return {
        id,
        iso: '2026-11-13',
        tomb: {
          record,
          date: t('tomb-nvidiamd-date', { ns: 'c-rmh-capital', defaultValue: 'November 13, 2026' }),
          parties: t('tomb-nvidiamd-parties', { ns: 'c-rmh-capital', defaultValue: 'AMD and Nvidia' }),
          amount: { value: '$955', unit: billion, label: '' },
          what: t('tomb-nvidiamd-terms', {
            ns: 'c-rmh-capital',
            defaultValue: 'All-stock combination to form NvidiAMD',
          }),
          firm: 'RMH Capital',
          role: t('tomb-nvidiamd-role', { ns: 'c-rmh-capital', defaultValue: 'Lead financial advisor' }),
        },
        announced: t('deals-nv-date', { ns: 'c-rmh-capital', defaultValue: 'Announced November 13, 2026' }),
        heading: t('deals-nv-heading', {
          ns: 'c-rmh-capital',
          defaultValue: 'AMD and Nvidia agree to combine as NvidiAMD',
        }),
        lede: t('deals-nv-lede', {
          ns: 'c-rmh-capital',
          defaultValue:
            'An all-stock transaction that values the combined company at approximately $6.4 trillion. AMD shareholders will receive consideration valued at approximately $955 billion, a premium of 20%.',
        }),
        body: [
          t('deals-nv-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHan Stanley, the investment banking business of RMH Capital, is acting as lead financial advisor on the agreement by Advanced Micro Devices, Inc. (Nasdaq: AMD) and NVIDIA Corporation (Nasdaq: NVDA) to combine.',
          }),
          t('deals-nv-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The agreement follows the departure of Jensen Huang as Chief Executive Officer of Nvidia. Lisa Su, Chair and Chief Executive Officer of AMD, will serve as Chair and Chief Executive Officer of the combined company.',
          }),
        ],
        figures: [
          {
            value: '$955',
            unit: billion,
            label: t('deals-nv-fig-consideration', {
              ns: 'c-rmh-capital',
              defaultValue: 'Consideration to AMD shareholders, approximately',
            }),
          },
          {
            value: '$6.4',
            unit: t('amount-unit-trillion', { ns: 'c-rmh-capital', defaultValue: 'trillion' }),
            label: t('deals-nv-fig-value', {
              ns: 'c-rmh-capital',
              defaultValue: 'Equity value of the combined company, approximately',
            }),
          },
          {
            value: '20%',
            label: t('deals-nv-fig-premium', {
              ns: 'c-rmh-capital',
              defaultValue: "Premium to AMD's market value before the announcement",
            }),
          },
        ],
        ownership: {
          heading: t('deals-nv-own-heading', { ns: 'c-rmh-capital', defaultValue: 'Ownership on completion' }),
          text: t('deals-nv-own-text', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Nvidia shareholders will own approximately 85% of NvidiAMD and AMD shareholders approximately 15%.',
          }),
          a: { pct: 85, who: t('deals-nv-own-nvidia', { ns: 'c-rmh-capital', defaultValue: 'Nvidia shareholders' }) },
          b: { pct: 15, who: t('deals-nv-own-amd', { ns: 'c-rmh-capital', defaultValue: 'AMD shareholders' }) },
        },
        terms: [
          {
            k: t('deals-nv-term-consideration', { ns: 'c-rmh-capital', defaultValue: 'Consideration' }),
            v: t('deals-nv-term-consideration-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                "AMD shareholders will receive consideration valued at approximately $955 billion, a premium of 20% to AMD's market value prior to the announcement.",
            }),
          },
          {
            k: t('deals-nv-term-ownership', { ns: 'c-rmh-capital', defaultValue: 'Ownership' }),
            v: t('deals-nv-term-ownership-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'Nvidia shareholders approximately 85%, AMD shareholders approximately 15%.',
            }),
          },
          {
            k: t('deals-nv-term-valuation', { ns: 'c-rmh-capital', defaultValue: 'Valuation' }),
            v: t('deals-nv-term-valuation-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                'An equity value of approximately $6.4 trillion. The transaction is the largest corporate transaction on record.',
            }),
          },
          {
            k: t('deals-nv-term-listing', { ns: 'c-rmh-capital', defaultValue: 'Listing and headquarters' }),
            v: t('deals-nv-term-listing-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'Nasdaq, under the ticker symbol NVMD. Headquartered in Santa Clara, California.',
            }),
          },
          {
            k: t('deals-nv-term-regulatory', { ns: 'c-rmh-capital', defaultValue: 'Regulatory' }),
            v: t('deals-nv-term-regulatory-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                'The companies have agreed in advance to divest a discrete graphics business to address anticipated competition concerns.',
            }),
          },
          {
            k: t('deals-nv-term-timing', { ns: 'c-rmh-capital', defaultValue: 'Timing' }),
            v: t('deals-nv-term-timing-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                'Shareholder votes in the first quarter of 2027; closing in the second half of 2027. Until closing, AMD and Nvidia will continue to operate as separate, independent companies.',
            }),
          },
        ],
        steps: [
          {
            when: t('deals-nv-step-1-when', { ns: 'c-rmh-capital', defaultValue: 'November 13, 2026' }),
            what: t('deals-nv-step-1-what', { ns: 'c-rmh-capital', defaultValue: 'Agreement announced' }),
            text: t('deals-nv-step-1-text', {
              ns: 'c-rmh-capital',
              defaultValue:
                'The two companies agree to combine in an all-stock transaction, with RMHan Stanley as lead financial advisor.',
            }),
          },
          {
            when: t('deals-nv-step-2-when', { ns: 'c-rmh-capital', defaultValue: 'First quarter of 2027' }),
            what: t('deals-nv-step-2-what', { ns: 'c-rmh-capital', defaultValue: 'Shareholder votes' }),
            text: t('deals-nv-step-2-text', {
              ns: 'c-rmh-capital',
              defaultValue: 'Shareholders of both companies are expected to vote.',
            }),
          },
          {
            when: t('deals-nv-step-3-when', { ns: 'c-rmh-capital', defaultValue: 'Second half of 2027' }),
            what: t('deals-nv-step-3-what', { ns: 'c-rmh-capital', defaultValue: 'Expected closing' }),
            text: t('deals-nv-step-3-text', {
              ns: 'c-rmh-capital',
              defaultValue:
                'Subject to shareholder approvals, regulatory approvals and other customary closing conditions.',
            }),
          },
        ],
        roles: {
          heading: t('deals-nv-role-heading', { ns: 'c-rmh-capital', defaultValue: "RMH Capital's role" }),
          intro: t('deals-nv-role-intro', {
            ns: 'c-rmh-capital',
            defaultValue:
              'The first transaction on which RMHan Stanley, RMH Street, RMHcKinsey and RMHstone have each acted on a single mandate, from advice and execution through integration to ownership.',
          }),
          list: [
            {
              name: t('deals-nv-role-ib', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' }),
              text: t('deals-nv-role-ib-text', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Lead financial advisor to the joint transaction committee of the two boards. Delivered a fairness opinion to each board.',
              }),
              desks: [
                {
                  k: t('deals-nv-desk-ma', { ns: 'c-rmh-capital', defaultValue: 'Mergers & Acquisitions' }),
                  v: t('deals-nv-desk-ma-text', {
                    ns: 'c-rmh-capital',
                    defaultValue:
                      'Structured the transaction, the exchange ratio and the governance of the combined board.',
                  }),
                },
                {
                  k: t('deals-nv-desk-ecm', { ns: 'c-rmh-capital', defaultValue: 'Equity Capital Markets' }),
                  v: t('deals-nv-desk-ecm-text', {
                    ns: 'c-rmh-capital',
                    defaultValue: 'Designed the share exchange and the new listing.',
                  }),
                },
                {
                  k: t('deals-nv-desk-lf', { ns: 'c-rmh-capital', defaultValue: 'Leveraged Finance' }),
                  v: t('deals-nv-desk-lf-text', {
                    ns: 'c-rmh-capital',
                    defaultValue:
                      'Arranged a 364-day bridge facility to refinance debt that becomes callable on a change of control.',
                  }),
                },
                {
                  k: t('deals-nv-desk-dcm', { ns: 'c-rmh-capital', defaultValue: 'Debt Capital Markets' }),
                  v: t('deals-nv-desk-dcm-text', {
                    ns: 'c-rmh-capital',
                    defaultValue:
                      'Will lead the investment-grade bond offering that refinances the bridge facility after closing.',
                  }),
                },
              ],
            },
            {
              name: t('deals-nv-role-markets', { ns: 'c-rmh-capital', defaultValue: 'Markets' }),
              text: t('deals-nv-role-markets-text', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Providing liquidity to index funds that are required to rebalance as a result of the transaction. Has hedged the interest-rate exposure on the planned bond offering and the currency exposure of the combined company. RMH Street Research has been restricted on both companies since the mandate was signed.',
              }),
            },
            {
              name: t('deals-nv-role-consulting', { ns: 'c-rmh-capital', defaultValue: 'Management Consulting' }),
              text: t('deals-nv-role-consulting-text', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'Has led integration planning since the first board discussion and will remain engaged through the first year after closing: a single product roadmap, a single software stack, the leadership structure reporting to Lisa Su and the naming of the combined company.',
              }),
            },
            {
              name: t('deals-nv-role-pe', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' }),
              text: t('deals-nv-role-pe-text', {
                ns: 'c-rmh-capital',
                defaultValue:
                  "Has agreed to acquire a majority interest in the divested graphics business, alongside that business's management team, through its growth-equity strategy.",
              }),
            },
          ],
        },
        fine: {
          heading: t('deals-nv-fls-heading', { ns: 'c-rmh-capital', defaultValue: 'Forward-looking statements.' }),
          text: t('deals-nv-fls-text', {
            ns: 'c-rmh-capital',
            defaultValue:
              'This page contains forward-looking statements, including statements about the expected timing, completion and effects of the transaction. These statements are subject to risks and uncertainties, including the receipt of shareholder and regulatory approvals. Actual results may differ materially. RMH Capital undertakes no obligation to update these statements.',
          }),
        },
      };
    case 'tibetan-buddhism':
      return {
        id,
        iso: '2026-11-07',
        tomb: {
          record: t('tomb-record-karma', {
            ns: 'c-rmh-capital',
            defaultValue: 'This announcement appears as a matter of karma only.',
          }),
          date: t('tomb-buddhism-date', { ns: 'c-rmh-capital', defaultValue: 'November 7, 2026' }),
          parties: t('tomb-buddhism-title', {
            ns: 'c-rmh-capital',
            defaultValue: "Bain Capital's acquisition of Tibetan Buddhism",
          }),
          amount: { value: '$35', unit: million, label: '' },
          what: t('tomb-buddhism-terms', {
            ns: 'c-rmh-capital',
            defaultValue: 'Senior Secured Enlightenment Facility',
          }),
          firm: 'RMH Capital',
          role: t('tomb-buddhism-role', { ns: 'c-rmh-capital', defaultValue: 'Lead left bookrunner' }),
        },
        announced: t('deals-tb-date', { ns: 'c-rmh-capital', defaultValue: 'Announced November 7, 2026' }),
        heading: t('deals-tb-heading-acquisition', {
          ns: 'c-rmh-capital',
          defaultValue: 'Bain Capital acquires Tibetan Buddhism',
        }),
        lede: t('deals-tb-lede', {
          ns: 'c-rmh-capital',
          defaultValue:
            "The transaction brings together one of the world's most established contemplative traditions and a sponsor with a long record of finding growth in mature assets.",
        }),
        body: [
          t('deals-tb-body', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMH Capital served as Lead Left Bookrunner on the facility. It was oversubscribed within one kalpa, which let us tighten pricing to the Middle Way and remove all attachment covenants.',
          }),
        ],
        figures: [
          {
            value: '$35',
            unit: million,
            label: t('deals-tb-fig-facility', {
              ns: 'c-rmh-capital',
              defaultValue: 'Senior Secured Enlightenment Facility supporting the acquisition',
            }),
          },
          {
            value: t('deals-tb-fig-role', { ns: 'c-rmh-capital', defaultValue: 'Lead left' }),
            label: t('deals-tb-fig-role-k', { ns: 'c-rmh-capital', defaultValue: 'Bookrunner: RMH Capital' }),
          },
          {
            value: t('deals-tb-fig-kalpa', { ns: 'c-rmh-capital', defaultValue: 'One kalpa' }),
            label: t('deals-tb-fig-kalpa-k', { ns: 'c-rmh-capital', defaultValue: 'Time to oversubscription' }),
          },
        ],
        terms: [
          {
            k: t('deals-tb-term-facility', { ns: 'c-rmh-capital', defaultValue: 'Facility' }),
            v: t('deals-tb-term-facility-v', {
              ns: 'c-rmh-capital',
              defaultValue: '$35 million Senior Secured Enlightenment Facility',
            }),
          },
          {
            k: t('deals-tb-term-sponsor', { ns: 'c-rmh-capital', defaultValue: 'Sponsor' }),
            v: t('deals-tb-term-sponsor-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'Bain Capital, for its acquisition of Tibetan Buddhism',
            }),
          },
          {
            k: t('deals-tb-term-pricing', { ns: 'c-rmh-capital', defaultValue: 'Pricing' }),
            v: t('deals-tb-term-pricing-v', { ns: 'c-rmh-capital', defaultValue: 'Tightened to the Middle Way' }),
          },
          {
            k: t('deals-tb-term-covenants', { ns: 'c-rmh-capital', defaultValue: 'Covenants' }),
            v: t('deals-tb-term-covenants-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'All attachment covenants removed',
            }),
          },
          {
            k: t('deals-tb-term-governance', { ns: 'c-rmh-capital', defaultValue: 'Governance' }),
            v: t('deals-tb-term-governance-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'John P. Connaughton appointed Chairman and Dalai Lama',
            }),
          },
          {
            k: t('deals-tb-term-proceeds', { ns: 'c-rmh-capital', defaultValue: 'Use of proceeds' }),
            v: t('deals-tb-term-proceeds-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'Targeted investment across the monastery portfolio',
            }),
          },
          {
            k: t('deals-tb-term-teams', { ns: 'c-rmh-capital', defaultValue: 'Teams' }),
            v: t('deals-tb-term-teams-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'RMH Capital Leveraged Finance and Sacred Assets',
            }),
          },
        ],
        quote: {
          text: t('deals-tb-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'Impermanence is the only constant. Fees are not.',
          }),
          by: t('deals-tb-quote-by', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMH Capital, thanking its clients for their trust and its Leveraged Finance and Sacred Assets teams for their tireless work',
          }),
        },
        record: t('deals-tb-record', {
          ns: 'c-rmh-capital',
          defaultValue: 'This announcement appears as a matter of karma only.',
        }),
      };
    case 'university-of-minnesota':
      return {
        id,
        iso: '2026-09-24',
        tomb: {
          record,
          date: t('tomb-umn-date', { ns: 'c-rmh-capital', defaultValue: 'September 24, 2026' }),
          parties: t('tomb-umn-parties', { ns: 'c-rmh-capital', defaultValue: 'University of Minnesota' }),
          amount: { value: '$225', unit: million, label: '' },
          what: t('tomb-umn-terms', { ns: 'c-rmh-capital', defaultValue: 'Two-year operating budget reduction' }),
          firm: 'RMHcKinsey',
          role: t('tomb-umn-role', { ns: 'c-rmh-capital', defaultValue: 'Strategic advisor' }),
        },
        announced: t('deals-umn-date', { ns: 'c-rmh-capital', defaultValue: 'Announced September 24, 2026' }),
        heading: t('deals-umn-heading', {
          ns: 'c-rmh-capital',
          defaultValue: 'The University of Minnesota cuts $225 million from its budget',
        }),
        lede: t('deals-umn-lede', {
          ns: 'c-rmh-capital',
          defaultValue:
            'A two-year reduction of 12 to 15 percent of allocated operating revenue, in response to shifting enrollment, unpredictable state and federal funding, and rising costs.',
        }),
        body: [
          t('deals-umn-body-1', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHcKinsey, the management consulting business of RMH Capital, acted as strategic advisor to the University of Minnesota. President Rebecca Cunningham described the decision as an "institutional inflection point."',
          }),
          t('deals-umn-body-2', {
            ns: 'c-rmh-capital',
            defaultValue:
              'Later estimates put the final figure between $230 million and $262 million, against an annual budget gap of about $100 million.',
          }),
        ],
        figures: [
          {
            value: '$225',
            unit: million,
            label: t('deals-umn-fig-reduction', {
              ns: 'c-rmh-capital',
              defaultValue: 'Operating budget reduction over two years',
            }),
          },
          {
            value: t('deals-umn-fig-share', { ns: 'c-rmh-capital', defaultValue: '12–15%' }),
            label: t('deals-umn-fig-share-k', { ns: 'c-rmh-capital', defaultValue: 'Of allocated operating revenue' }),
          },
          {
            value: t('deals-umn-fig-role', { ns: 'c-rmh-capital', defaultValue: 'Strategic advisor' }),
            label: t('deals-umn-fig-role-k', { ns: 'c-rmh-capital', defaultValue: 'RMHcKinsey' }),
          },
        ],
        terms: [
          {
            k: t('deals-umn-term-client', { ns: 'c-rmh-capital', defaultValue: 'Client' }),
            v: t('deals-umn-term-client-v', { ns: 'c-rmh-capital', defaultValue: 'University of Minnesota' }),
          },
          {
            k: t('deals-umn-term-mandate', { ns: 'c-rmh-capital', defaultValue: 'Mandate' }),
            v: t('deals-umn-term-mandate-v', {
              ns: 'c-rmh-capital',
              defaultValue: '$225 million operating budget reduction over two years',
            }),
          },
          {
            k: t('deals-umn-term-diagnostic', { ns: 'c-rmh-capital', defaultValue: 'Cost diagnostic' }),
            v: t('deals-umn-term-diagnostic-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'A baseline of every allocated unit, its revenue and its cost to serve',
            }),
          },
          {
            k: t('deals-umn-term-priorities', { ns: 'c-rmh-capital', defaultValue: 'Prioritization' }),
            v: t('deals-umn-term-priorities-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                "Academic and administrative units ranked against the University's mission and funding outlook",
            }),
          },
          {
            k: t('deals-umn-term-path', { ns: 'c-rmh-capital', defaultValue: 'Implementation' }),
            v: t('deals-umn-term-path-v', {
              ns: 'c-rmh-capital',
              defaultValue:
                'A two-year sequence of reductions, with the decisions that depend on state and federal funding set apart',
            }),
          },
          {
            k: t('deals-umn-term-team', { ns: 'c-rmh-capital', defaultValue: 'Team' }),
            v: t('deals-umn-term-team-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'RMHcKinsey Public Sector and Higher Education, led by Anouk Achterberg, Managing Partner',
            }),
          },
        ],
        quote: {
          text: t('deals-umn-quote', {
            ns: 'c-rmh-capital',
            defaultValue:
              'We helped the University make its decisions on its own timeline, before they were made for it.',
          }),
          by: t('deals-umn-quote-by', {
            ns: 'c-rmh-capital',
            defaultValue: 'Anouk Achterberg, Managing Partner, RMHcKinsey',
          }),
        },
        record: t('deals-umn-record', { ns: 'c-rmh-capital', defaultValue: 'RMHcKinsey. Strategize and transform.' }),
      };
  }
}
