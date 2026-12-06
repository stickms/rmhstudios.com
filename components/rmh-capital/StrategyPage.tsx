/**
 * RMH Capital — Strategy. Five theses the firm holds, as a pinned sequence of
 * chapters: what each claims, what it commits us to and what would prove it
 * wrong. Then where the firm's own capital sits (a ledger with gilt bars that
 * is a real data table), and the things we will not do.
 */
import { useTranslation } from 'react-i18next';
import { Frame, roman } from './ornament';
import { ClipReveal } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { Chapters } from './motion/Chapters';
import { CapLink, Cta, PageHero, SectionHead, cssVars } from './shared';
import { businessName } from './content/businesses';
import type { BusinessId } from './content/businesses';

/** Share of the firm's own equity capital allocated to each business, end of 2026 (sums to 100). */
const ALLOCATION: { id: BusinessId; pct: number }[] = [
  { id: 'corporate-banking', pct: 34 },
  { id: 'private-equity', pct: 28 },
  { id: 'markets', pct: 22 },
  { id: 'investment-banking', pct: 8 },
  { id: 'venture-capital', pct: 6 },
  { id: 'management-consulting', pct: 2 },
];

export default function StrategyPage() {
  const { t } = useTranslation('c-rmh-capital');
  const theses = [
    {
      id: 'thesis-relationship',
      title: t('hb-st-1-title', { defaultValue: 'The client outlives the transaction.' }),
      claim: t('hb-st-1-claim', {
        defaultValue:
          'A company will need advice, credit, markets and capital many times over its life. The firm that is present for all of it learns more and serves each need at lower cost than six specialists who each meet the client once.',
      }),
      commits: t('hb-st-1-commits', {
        defaultValue:
          'Paying people on the relationship across all six businesses; declining mandates that would damage it.',
      }),
      wrong: t('hb-st-1-wrong', {
        defaultValue:
          'If clients keep choosing a specialist for each product even where we are as good, the premium for one relationship is smaller than we think.',
      }),
    },
    {
      id: 'thesis-walls',
      title: t('hb-st-2-title', { defaultValue: 'Walls belong in the ledger, not the corridor.' }),
      claim: t('hb-st-2-claim', {
        defaultValue:
          'Integration used to mean everyone knowing everything, which is why regulators distrusted it. A shared client record that enforces ethics walls itself lets six businesses see one client without seeing what they must not.',
      }),
      commits: t('hb-st-2-commits', {
        defaultValue:
          'One client record for the whole firm, owned by the Chief Client Officer and audited by Compliance.',
      }),
      wrong: t('hb-st-2-wrong', {
        defaultValue:
          'A single breach of a wall through the record would show that software alone does not hold. We would rebuild the separation by hand.',
      }),
    },
    {
      id: 'thesis-patience',
      title: t('hb-st-3-title', { defaultValue: 'Patience is a property of the balance sheet.' }),
      claim: t('hb-st-3-claim', {
        defaultValue:
          'Investors who can wait are paid for waiting. Whether a firm can wait is decided by how it is funded, long before it is decided by anyone’s judgement.',
      }),
      commits: t('hb-st-3-commits', {
        defaultValue:
          'Funding matched to the term of our lending, long-dated private equity funds, and more liquidity than the rules require.',
      }),
      wrong: t('hb-st-3-wrong', {
        defaultValue:
          'If long funding costs more than patience earns, we would be paying to wait. We check that sum every quarter.',
      }),
    },
    {
      id: 'thesis-middle',
      title: t('hb-st-4-title', { defaultValue: 'The overlooked middle is the best-served opportunity.' }),
      claim: t('hb-st-4-claim', {
        defaultValue:
          'Institutions and companies just below the largest banks’ threshold are served last by everyone. Served first, they are loyal, and they sit next to the clients the rest of the firm banks.',
      }),
      commits: t('hb-st-4-commits', {
        defaultValue:
          'RMH Street built for managers of one to twenty billion; Corporate Banking built for companies on their first facility.',
      }),
      wrong: t('hb-st-4-wrong', {
        defaultValue:
          'If the largest banks automate their way down-market, the middle stops being overlooked. We would compete on judgement alone.',
      }),
    },
    {
      id: 'thesis-own',
      title: t('hb-st-5-title', { defaultValue: 'Own what you know, and nothing you advise on.' }),
      claim: t('hb-st-5-claim', {
        defaultValue:
          'A decade of banking a company is the best due diligence there is. Owning alongside the companies we know closes the arc, provided ownership never touches a mandate.',
      }),
      commits: t('hb-st-5-commits', {
        defaultValue:
          'RMHstone invests where the firm has history, never buys what another RMH business is selling, and takes a second fairness opinion on any sale.',
      }),
      wrong: t('hb-st-5-wrong', {
        defaultValue:
          'If the conflicts committee ever has to choose between a client and RMHstone, the rule has failed. It has not had to yet.',
      }),
    },
  ];
  const nots = [
    t('hb-st-not-1', {
      defaultValue:
        'Trade for our own account. The Volcker Rule forbids it to the bank; we forbid it to the whole firm.',
    }),
    t('hb-st-not-2', {
      defaultValue: 'Set cross-selling targets, or pay anyone for introducing one business to another.',
    }),
    t('hb-st-not-3', { defaultValue: 'Write rights to future mandates into a founder’s terms.' }),
    t('hb-st-not-4', { defaultValue: 'Publish forecasts of markets, rates or returns.' }),
    t('hb-st-not-5', { defaultValue: 'Open a seventh business before the six are one firm.' }),
  ];

  return (
    <Page className="strategy">
      <PageHero
        eyebrow={t('nav-strategy', { defaultValue: 'Strategy' })}
        title={t('hb-st-title', { defaultValue: 'Five theses, and what would prove us wrong.' })}
        lede={t('hb-st-lede', {
          defaultValue:
            'A strategy that cannot be wrong is not a strategy. These are the beliefs the firm is built on, what each commits us to, and the evidence that would change our minds.',
        })}
        emblem="dividers"
      />

      <section className="sala sala--porphyry chapters-sala">
        <Chapters
          label={t('hb-st-theses', { defaultValue: 'The five theses' })}
          chapters={theses.map((th, i) => ({
            id: th.id,
            mark: roman(i + 1),
            content: (
              <>
                <h2 className="t-section">{th.title}</h2>
                <p className="t-lede">{th.claim}</p>
                <dl className="thesis-dl">
                  <div>
                    <dt>{t('hb-st-commits', { defaultValue: 'It commits us to' })}</dt>
                    <dd>{th.commits}</dd>
                  </div>
                  <div>
                    <dt>{t('hb-st-wrong', { defaultValue: 'It would be wrong if' })}</dt>
                    <dd>{th.wrong}</dd>
                  </div>
                </dl>
              </>
            ),
          }))}
        />
      </section>

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-st-alloc-eyebrow', { defaultValue: 'The firm’s own capital' })}
            title={t('hb-st-alloc-title', { defaultValue: 'Where our equity sits.' })}
            lede={t('hb-st-alloc-lede', {
              defaultValue:
                'Each business holds capital for its own risk. The lending and owning businesses take the most because they take the longest risks; advice takes almost none.',
            })}
          />
          {/* Effect 8: the ledger of the firm's own capital opens through a diamond clip-path as it enters. */}
          <ClipReveal shape="diamond" zoom={1} className="cap-clip">
            <Frame tone="marble" className="alloc-frame">
              <table className="alloc" data-ink="">
                <caption className="ledger-caption">
                  {t('hb-st-alloc-caption', { defaultValue: 'Share of equity capital by business, end of 2026' })}
                </caption>
                <thead>
                  <tr>
                    <th scope="col">{t('hb-st-alloc-col-biz', { defaultValue: 'Business' })}</th>
                    <th scope="col" className="num">
                      {t('hb-st-alloc-col-pct', { defaultValue: 'Share' })}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {ALLOCATION.map((a) => (
                    <tr key={a.id}>
                      <th scope="row">
                        <CapLink to={`/rmh-capital/businesses/${a.id}`}>{businessName(t, a.id)}</CapLink>
                        <span className="alloc-bar" aria-hidden="true" style={cssVars({ '--w': `${a.pct}%` })} />
                      </th>
                      <td className="num">{a.pct}%</td>
                    </tr>
                  ))}
                </tbody>
                <tfoot>
                  <tr>
                    <th scope="row">{t('hb-st-alloc-total', { defaultValue: 'Total' })}</th>
                    <td className="num">100%</td>
                  </tr>
                </tfoot>
              </table>
            </Frame>
          </ClipReveal>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap split">
          <SectionHead title={t('hb-st-not-title', { defaultValue: 'What we will not do.' })} />
          <ol className="handoffs handoffs--not" data-rise-group="">
            {nots.map((n, i) => (
              <li key={i}>
                <span className="handoff-num" aria-hidden="true">
                  {roman(i + 1)}
                </span>
                {n}
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">{t('hb-st-close', { defaultValue: 'Read how it plays out.' })}</h2>
          <div className="actions">
            <Cta to="/rmh-capital/insights/letter-to-partners-2026">
              {t('hb-st-close-letter', { defaultValue: 'The 2026 letter' })}
            </Cta>
            <Cta to="/rmh-capital/governance" variant="line">
              {t('nav-governance', { defaultValue: 'Governance' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
