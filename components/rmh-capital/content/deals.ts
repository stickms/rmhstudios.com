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
  lede?: string;
  body: string[];
  figures: Figure[];
  terms: Term[];
  steps?: { when: string; what: string; text?: string }[];
  /** The valuation, as a sum of parts; for a transaction that is priced on its own business. */
  valuation?: { heading: string; rows: Term[] };
  ownership?: { heading: string; a: { pct: number; who: string }; b: { pct: number; who: string } };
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
    case 'rmh-pmc':
      return {
        id,
        iso: '2026-12-09',
        tomb: {
          record,
          date: t('tomb-pmc-date', { ns: 'c-rmh-capital', defaultValue: 'December 9, 2026' }),
          parties: t('tomb-pmc-parties', { ns: 'c-rmh-capital', defaultValue: 'RMH PMC' }),
          amount: { value: '$300', unit: million, label: '' },
          what: t('tomb-pmc-terms-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Joint growth equity investment by RMHstone and the Arasaka Corporation',
          }),
          firm: 'RMHstone',
          role: t('tomb-pmc-role-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Lead investor, with the Arasaka Corporation',
          }),
        },
        announced: t('deals-pmc-date', { ns: 'c-rmh-capital', defaultValue: 'Announced December 9, 2026' }),
        heading: t('deals-pmc-heading-r3', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHstone and the Arasaka Corporation invest in RMH PMC',
        }),
        lede: t('deals-pmc-lede-r3', {
          ns: 'c-rmh-capital',
          defaultValue:
            'RMHstone and the Arasaka Corporation invest $300 million in RMH PMC. RMHan Stanley is lead financial advisor to the company.',
        }),
        body: [
          t('deals-pmc-body-r3', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHstone and the Arasaka Corporation buy $300 million of new shares in RMH PMC, a private military company in Los Sueños with operations abroad that it does not disclose. The investment values RMH PMC at $1.2 billion. RMH PMC will spend the proceeds on its armoury.',
          }),
        ],
        figures: [
          {
            value: '$300',
            unit: million,
            label: t('deals-pmc-fig-investment', {
              ns: 'c-rmh-capital',
              defaultValue: 'Joint investment in new shares',
            }),
          },
          {
            value: '$1.2',
            unit: billion,
            label: t('deals-pmc-fig-value', {
              ns: 'c-rmh-capital',
              defaultValue: 'Equity value after the investment',
            }),
          },
          {
            value: '25%',
            label: t('deals-pmc-fig-stake', {
              ns: 'c-rmh-capital',
              defaultValue: 'Of RMH PMC owned by the two investors',
            }),
          },
        ],
        valuation: {
          heading: t('deals-pmc-val-heading', { ns: 'c-rmh-capital', defaultValue: 'Valuation' }),
          rows: [
            {
              k: t('deals-pmc-val-work', { ns: 'c-rmh-capital', defaultValue: 'Contracted work' }),
              v: t('deals-pmc-val-work-v', {
                ns: 'c-rmh-capital',
                defaultValue: '$330 million. 11 times EBITDA of $30 million, on revenue of $240 million.',
              }),
            },
            {
              k: t('deals-pmc-val-abroad', { ns: 'c-rmh-capital', defaultValue: 'Operations abroad' }),
              v: t('deals-pmc-val-abroad-v', {
                ns: 'c-rmh-capital',
                defaultValue:
                  '$570 million. 10 times EBITDA of $57 million. RMH PMC does not disclose where, or the revenue.',
              }),
            },
            {
              k: t('deals-pmc-val-discount', { ns: 'c-rmh-capital', defaultValue: 'Discount' }),
              v: t('deals-pmc-val-discount-v', {
                ns: 'c-rmh-capital',
                defaultValue: 'One turn on the operations abroad. Their accounts cannot be audited.',
              }),
            },
            {
              k: t('deals-pmc-val-before', { ns: 'c-rmh-capital', defaultValue: 'Before the investment' }),
              v: t('deals-pmc-val-before-v', {
                ns: 'c-rmh-capital',
                defaultValue: '$900 million. RMH PMC has no debt.',
              }),
            },
            {
              k: t('deals-pmc-val-new', { ns: 'c-rmh-capital', defaultValue: 'New shares' }),
              v: t('deals-pmc-val-new-v', { ns: 'c-rmh-capital', defaultValue: '$300 million' }),
            },
            {
              k: t('deals-pmc-val-after', { ns: 'c-rmh-capital', defaultValue: 'After the investment' }),
              v: t('deals-pmc-val-after-v', { ns: 'c-rmh-capital', defaultValue: '$1.2 billion' }),
            },
          ],
        },
        ownership: {
          heading: t('deals-pmc-own-heading', { ns: 'c-rmh-capital', defaultValue: 'Ownership on completion' }),
          a: { pct: 75, who: t('deals-pmc-own-existing', { ns: 'c-rmh-capital', defaultValue: 'Existing shareholders' }) },
          b: { pct: 25, who: t('deals-pmc-own-investors-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'RMHstone and the Arasaka Corporation',
            }) },
        },
        terms: [
          {
            k: t('deals-pmc-term-structure', { ns: 'c-rmh-capital', defaultValue: 'Structure' }),
            v: t('deals-pmc-term-structure-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'New preferred shares, paid in full at signing',
            }),
          },
          {
            k: t('deals-pmc-term-investors', { ns: 'c-rmh-capital', defaultValue: 'Investors' }),
            v: t('deals-pmc-term-investors-v-r4', {
              ns: 'c-rmh-capital',
              // Non-breaking spaces keep the investor's name, and its amount, on one line.
              defaultValue: 'RMHstone $180 million, the\u00a0Arasaka\u00a0Corporation $120\u00a0million',
            }),
          },
          {
            k: t('deals-pmc-term-use', { ns: 'c-rmh-capital', defaultValue: 'Use of proceeds' }),
            v: t('deals-pmc-term-use-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'Light machine guns and muskets, under the Armoury Modernisation Programme',
            }),
          },
          {
            k: t('deals-pmc-term-board', { ns: 'c-rmh-capital', defaultValue: 'Board' }),
            v: t('deals-pmc-term-board-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'One seat for each investor. RMH PMC has no ethics board.',
            }),
          },
        ],
        roles: {
          heading: t('deals-pmc-role-heading', { ns: 'c-rmh-capital', defaultValue: 'RMH Capital’s role' }),
          intro: t('deals-pmc-role-intro', {
            ns: 'c-rmh-capital',
            defaultValue: 'Three of the six businesses act on one investment.',
          }),
          list: [
            {
              name: t('deals-nv-role-pe', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' }),
              text: t('deals-pmc-role-pe-text', {
                ns: 'c-rmh-capital',
                defaultValue: 'RMHstone leads the investment and takes 15% of RMH PMC.',
              }),
            },
            {
              name: t('deals-nv-role-ib', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' }),
              text: t('deals-pmc-role-ib-text-r2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHan Stanley is lead financial advisor to RMH PMC. It prepared the valuation and ran the sale of the new shares.',
              }),
            },
            {
              name: t('deals-nv-role-consulting', { ns: 'c-rmh-capital', defaultValue: 'Management Consulting' }),
              text: t('deals-pmc-role-consulting-text-r2', {
                ns: 'c-rmh-capital',
                defaultValue:
                  'RMHcKinsey ran commercial due diligence for the two investors, including the operations abroad. It confirmed that they exist. Its fee was not paid from the proceeds.',
              }),
            },
          ],
        },
        quote: {
          text: t('deals-pmc-quote', {
            ns: 'c-rmh-capital',
            defaultValue: 'We invest in companies we have known for years. We have known this one for a week.',
          }),
          by: t('deals-pmc-quote-by', {
            ns: 'c-rmh-capital',
            defaultValue: 'Marco Sandoval, Managing Partner, RMHstone',
          }),
        },
        record: t('deals-pmc-record', { ns: 'c-rmh-capital', defaultValue: 'RMHstone. Buy and hold.' }),
      };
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
        heading: t('ax-deal-rmhs-heading-r5', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHCombinator invests in RMH Studios',
        }),
        lede: t('ax-deal-rmhs-lede-r5', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHCombinator is lead investor in RMH Studios’ $50 private investment in public equity.',
        }),
        body: [
          t('ax-deal-rmhs-body-r6', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHCombinator leads a $50 private investment in RMH Studios, a public company with a social feed, eighteen games and thirteen apps.',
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
            k: t('deals-rmhs-term-transaction', { ns: 'c-rmh-capital', defaultValue: 'Transaction' }),
            v: t('ax-deal-rmhs-term-transaction-v', {
              ns: 'c-rmh-capital',
              defaultValue: 'PIPE, settled in full at signing',
            }),
          },
          {
            k: t('deals-rmhs-term-instrument', { ns: 'c-rmh-capital', defaultValue: 'Instrument' }),
            v: t('deals-rmhs-term-instrument-common-r5', {
              ns: 'c-rmh-capital',
              defaultValue: 'Common stock at the market price',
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
            v: t('deals-rmhs-term-board-observer-r3', { ns: 'c-rmh-capital', defaultValue: 'One observer seat' }),
          },
        ],
        quote: {
          text: t('deals-rmhs-quote-public-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'We back founders who build first. RMH Studios built everything, then went public.',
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
        lede: t('deals-nv-lede-r5', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHan Stanley is lead financial advisor on the $955 billion combination of AMD and Nvidia.',
        }),
        body: [
          t('deals-nv-body-r5', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHan Stanley advises both boards. Lisa Su, Chair and CEO of AMD, will lead the combined company, following Jensen Huang’s departure from Nvidia.',
          }),
        ],
        figures: [
          {
            value: '$955',
            unit: billion,
            label: t('deals-nv-fig-consideration-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Consideration to AMD shareholders',
            }),
          },
          {
            value: '$6.4',
            unit: t('amount-unit-trillion', { ns: 'c-rmh-capital', defaultValue: 'trillion' }),
            label: t('deals-nv-fig-value-r3', { ns: 'c-rmh-capital', defaultValue: 'Combined equity value' }),
          },
          {
            value: '20%',
            label: t('ax-deal-nv-fig-premium-r6', { ns: 'c-rmh-capital', defaultValue: 'Premium to AMD’s market value' }),
          },
        ],
        ownership: {
          heading: t('deals-nv-own-heading', { ns: 'c-rmh-capital', defaultValue: 'Ownership on completion' }),
          a: { pct: 85, who: t('deals-nv-own-nvidia', { ns: 'c-rmh-capital', defaultValue: 'Nvidia shareholders' }) },
          b: { pct: 15, who: t('deals-nv-own-amd', { ns: 'c-rmh-capital', defaultValue: 'AMD shareholders' }) },
        },
        terms: [
          {
            k: t('ax-deal-nv-term-structure', { ns: 'c-rmh-capital', defaultValue: 'Structure' }),
            v: t('ax-deal-nv-term-structure-v', { ns: 'c-rmh-capital', defaultValue: 'All-stock exchange of shares' }),
          },
          {
            k: t('deals-nv-term-listing-r5', { ns: 'c-rmh-capital', defaultValue: 'Listing' }),
            v: t('deals-nv-term-listing-v-r5', {
              ns: 'c-rmh-capital',
              defaultValue: 'Nasdaq, ticker NVMD, Santa Clara',
            }),
          },
          {
            k: t('deals-nv-term-regulatory', { ns: 'c-rmh-capital', defaultValue: 'Regulatory' }),
            v: t('deals-nv-term-regulatory-v-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'A graphics business will be divested',
            }),
          },
          {
            k: t('deals-nv-term-timing', { ns: 'c-rmh-capital', defaultValue: 'Timing' }),
            v: t('ax-deal-nv-term-timing-r5', {
              ns: 'c-rmh-capital',
              defaultValue: 'Separate companies until closing',
            }),
          },
        ],
        steps: [
          {
            when: t('deals-nv-step-1-when', { ns: 'c-rmh-capital', defaultValue: 'November 13, 2026' }),
            what: t('deals-nv-step-1-what', { ns: 'c-rmh-capital', defaultValue: 'Agreement announced' }),
          },
          {
            when: t('deals-nv-step-2-when', { ns: 'c-rmh-capital', defaultValue: 'First quarter of 2027' }),
            what: t('deals-nv-step-2-what', { ns: 'c-rmh-capital', defaultValue: 'Shareholder votes' }),
          },
          {
            when: t('deals-nv-step-3-when', { ns: 'c-rmh-capital', defaultValue: 'Second half of 2027' }),
            what: t('deals-nv-step-3-what', { ns: 'c-rmh-capital', defaultValue: 'Expected closing' }),
          },
        ],
        roles: {
          heading: t('ax-deal-nv-role-heading-r6', { ns: 'c-rmh-capital', defaultValue: 'RMH Capital’s role' }),
          intro: t('ax-deal-nv-role-intro-mandate-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'Four of the six businesses act on one mandate.',
          }),
          list: [
            {
              name: t('deals-nv-role-ib', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' }),
              text: t('ax-deal-nv-role-ib-text-r5', {
                ns: 'c-rmh-capital',
                defaultValue: 'Structured the exchange ratio and the new listing.',
              }),
            },
            {
              name: t('deals-nv-role-markets', { ns: 'c-rmh-capital', defaultValue: 'Markets' }),
              text: t('ax-deal-nv-role-markets-text-r5', {
                ns: 'c-rmh-capital',
                defaultValue: 'Index fund liquidity and hedging for the combined company.',
              }),
            },
            {
              name: t('deals-nv-role-consulting', { ns: 'c-rmh-capital', defaultValue: 'Management Consulting' }),
              text: t('ax-deal-nv-role-consulting-text-r5', {
                ns: 'c-rmh-capital',
                defaultValue: 'Integration planning, from announcement to a year after closing.',
              }),
            },
            {
              name: t('deals-nv-role-pe', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' }),
              text: t('deals-nv-role-pe-text-r5', {
                ns: 'c-rmh-capital',
                defaultValue: 'Will acquire the divested graphics business.',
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
          parties: t('tomb-buddhism-title-r5', {
            ns: 'c-rmh-capital',
            defaultValue: 'Bain Capital’s acquisition of Tibetan Buddhism',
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
        lede: t('deals-tb-lede-r5', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMH Capital is lead left bookrunner on Bain Capital’s $35 million facility.',
        }),
        body: [
          t('ax-deal-tb-body-r5', {
            ns: 'c-rmh-capital',
            defaultValue:
              'A $35 million Senior Secured Enlightenment Facility finances Bain Capital’s acquisition of Tibetan Buddhism. RMH Capital is lead left bookrunner.',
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
            k: t('deals-tb-term-sponsor', { ns: 'c-rmh-capital', defaultValue: 'Sponsor' }),
            v: t('deals-tb-term-sponsor-v-r5', {
              ns: 'c-rmh-capital',
              defaultValue: 'Bain Capital',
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
          by: t('deals-tb-quote-by-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'RMH Capital, with thanks to its Leveraged Finance and Sacred Assets teams',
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
        heading: t('ax-deal-umn-heading', {
          ns: 'c-rmh-capital',
          defaultValue: 'The University of Minnesota cuts its operating budget',
        }),
        lede: t('ax-deal-umn-lede-r5', {
          ns: 'c-rmh-capital',
          defaultValue: 'RMHcKinsey is strategic advisor to the University of Minnesota on its $225 million budget reduction.',
        }),
        body: [
          t('deals-umn-body-r5', {
            ns: 'c-rmh-capital',
            defaultValue:
              'RMHcKinsey advises on the University’s two-year, $225 million reduction. President Rebecca Cunningham called the decision an “institutional inflection point.”',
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
            k: t('deals-umn-term-diagnostic', { ns: 'c-rmh-capital', defaultValue: 'Cost diagnostic' }),
            v: t('ax-deal-umn-term-diagnostic-v-r6', {
              ns: 'c-rmh-capital',
              defaultValue: 'Every unit’s revenue and cost to serve',
            }),
          },
          {
            k: t('deals-umn-term-priorities', { ns: 'c-rmh-capital', defaultValue: 'Prioritization' }),
            v: t('deals-umn-term-priorities-v-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Units ranked by mission and funding outlook',
            }),
          },
          {
            k: t('deals-umn-term-path', { ns: 'c-rmh-capital', defaultValue: 'Implementation' }),
            v: t('deals-umn-term-path-v-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'Reductions sequenced over two years',
            }),
          },
          {
            k: t('deals-umn-term-team', { ns: 'c-rmh-capital', defaultValue: 'Team' }),
            v: t('deals-umn-term-team-v-r3', {
              ns: 'c-rmh-capital',
              defaultValue: 'RMHcKinsey Public Sector, led by Anouk Achterberg',
            }),
          },
        ],
        quote: {
          text: t('deals-umn-quote-r3', {
            ns: 'c-rmh-capital',
            defaultValue: 'The University made its decisions on its own timeline.',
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
