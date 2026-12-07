/**
 * RMH Capital, Strategy. x is the strategy's own sequence: five theses, one after another.
 *
 * Each thesis is two stretches. The first is on paper: the heading set large, then what the thesis claims and what it
 * commits the firm to, in reading columns. The second is on the deep tone and holds one thing only: what would prove
 * the thesis wrong, set large, because that is what this page is for. Then where the firm's own equity sits: one bar,
 * 100% of it a fixed width, split to scale, with the same figures as a real table. Then the five refusals, one column
 * each, and the way on.
 *
 * Server HTML is the whole page. Nothing here moves except the kit's own scroll-driven classes.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Prose } from './ui/Prose';
import { arcColor } from './ui/arc-math';

/** Share of the firm's own equity capital allocated to each business, end of 2026 (sums to 100). */
const ALLOCATION: { id: BusinessId; pct: number }[] = [
  { id: 'corporate-banking', pct: 34 },
  { id: 'private-equity', pct: 28 },
  { id: 'markets', pct: 22 },
  { id: 'investment-banking', pct: 8 },
  { id: 'venture-capital', pct: 6 },
  { id: 'management-consulting', pct: 2 },
];

/** The first three segments are wide enough to carry their own name. */
const NAMED = 3;

export default function StrategyPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const theses = [
    {
      id: 'thesis-relationship',
      tick: t('ax-strategy-tick-1', { defaultValue: 'The client' }),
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
      tick: t('ax-strategy-tick-2', { defaultValue: 'The walls' }),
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
      tick: t('ax-strategy-tick-3', { defaultValue: 'Patience' }),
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
      tick: t('ax-strategy-tick-4', { defaultValue: 'The middle' }),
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
      tick: t('ax-strategy-tick-5', { defaultValue: 'Ownership' }),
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
  const commitsLabel = t('hb-st-commits', { defaultValue: 'It commits us to' });
  const wrongLabel = t('hb-st-wrong', { defaultValue: 'It would be wrong if' });
  const notTitle = t('hb-st-not-title', { defaultValue: 'What we will not do.' });

  return (
    <Tape axis={{ label: axes.strategy }}>
      {/* The lead */}
      <Panel
        size="lead"
        className="rc-st-lead"
        labelledBy="rc-st-title"
        tick={t('ax-strategy-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-st-title" className="rc-t-display rc-st-h1">
          {t('hb-st-title', { defaultValue: 'Five theses, and what would prove us wrong.' })}
        </h1>
        <div className="rc-st-lede rc-end">
          <Prose
            paras={[
              t('hb-st-lede', {
                defaultValue:
                  'A strategy that cannot be wrong is not a strategy. These are the beliefs the firm is built on, what each commits us to, and the evidence that would change our minds.',
              }),
            ]}
          />
          <p className="rc-st-howto rc-t-small">
            {t('ax-strategy-howto', {
              defaultValue: 'Each thesis ends on a dark stretch: the evidence that would prove it wrong.',
            })}
          </p>
        </div>
      </Panel>

      {/* The five theses: paper for the claim, deep for what would prove it wrong */}
      {theses.flatMap((th) => [
        <Panel key={th.id} id={th.id} tick={th.tick} className="rc-st-thesis" labelledBy={`${th.id}-h`}>
          <div className="rc-st-row">
            <h2 id={`${th.id}-h`} className="rc-st-head">
              {th.title}
            </h2>
            <div className="rc-st-text">
              <Prose className="rc-st-claim" size="col" paras={[th.claim]} />
              <dl className="rc-st-commits">
                <dt className="rc-t-head">{commitsLabel}</dt>
                <dd className="rc-t-body">{th.commits}</dd>
              </dl>
            </div>
          </div>
        </Panel>,
        <Panel key={`${th.id}-wrong`} tick={wrongLabel} tone="deep" size="read" className="rc-st-wrong" label={th.title}>
          <dl className="rc-st-wrongdl">
            <dt className="rc-t-head">{wrongLabel}</dt>
            <dd className="rc-t-title">{th.wrong}</dd>
          </dl>
        </Panel>,
      ])}

      {/* Where the firm's own equity sits: the bar, to scale */}
      <Panel
        id="equity"
        tick={t('hb-st-alloc-eyebrow', { defaultValue: 'The firm’s own capital' })}
        className="rc-st-alloc"
        labelledBy="rc-st-alloc-h"
      >
        <div className="rc-st-alloc-intro">
          <h2 id="rc-st-alloc-h" className="rc-t-title">
            {t('hb-st-alloc-title', { defaultValue: 'Where our equity sits.' })}
          </h2>
          <Prose
            paras={[
              t('hb-st-alloc-lede', {
                defaultValue:
                  'Each business holds capital for its own risk. The lending and owning businesses take the most because they take the longest risks; advice takes almost none.',
              }),
            ]}
          />
        </div>
        <ol className="rc-st-bar rc-end" aria-hidden="true">
          {ALLOCATION.map((a, i) => (
            <li
              key={a.id}
              className="rc-st-seg"
              style={{ '--rc-seg': a.pct, '--rc-ink-seg': arcColor(i, ALLOCATION.length - 1) } as CSSProperties}
            >
              <span className="rc-st-fill">
                {i < NAMED ? <span className="rc-st-seg-name rc-t-small">{businessName(t, a.id)}</span> : null}
              </span>
              <span className="rc-st-seg-n rc-t-axis">{a.pct}%</span>
            </li>
          ))}
        </ol>
      </Panel>

      <Panel
        tick={t('ax-strategy-tick-table', { defaultValue: 'Share by business' })}
        tone="tint"
        size="read"
        className="rc-st-table-panel"
      >
        <table className="rc-st-table">
          <caption className="rc-t-small">
            {t('hb-st-alloc-caption', { defaultValue: 'Share of equity capital by business, end of 2026' })}
          </caption>
          <thead>
            <tr>
              <th scope="col" className="rc-t-axis">
                {t('hb-st-alloc-col-biz', { defaultValue: 'Business' })}
              </th>
              <th scope="col" className="rc-t-axis rc-num">
                {t('hb-st-alloc-col-pct', { defaultValue: 'Share' })}
              </th>
            </tr>
          </thead>
          <tbody>
            {ALLOCATION.map((a, i) => (
              <tr key={a.id}>
                <th scope="row">
                  <span
                    className="rc-st-swatch"
                    aria-hidden="true"
                    style={{ '--rc-ink-seg': arcColor(i, ALLOCATION.length - 1) } as CSSProperties}
                  />
                  <CapLink to={`/rmh-capital/businesses/${a.id}`} className="rc-link">
                    {businessName(t, a.id)}
                  </CapLink>
                </th>
                <td className="rc-num rc-t-figure">{a.pct}%</td>
              </tr>
            ))}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row">{t('hb-st-alloc-total', { defaultValue: 'Total' })}</th>
              <td className="rc-num rc-t-figure">100%</td>
            </tr>
          </tfoot>
        </table>
      </Panel>

      {/* What we will not do */}
      <Panel id="refusals" tick={notTitle} className="rc-st-nots" labelledBy="rc-st-not-h">
        <div className="rc-st-not-wrap">
          <h2 id="rc-st-not-h" className="rc-st-not-h">
            {notTitle}
          </h2>
          <ul className="rc-st-not-list">
            {nots.map((n, i) => (
              <li key={i} className="rc-st-not">
                {n}
              </li>
            ))}
          </ul>
        </div>
      </Panel>

      {/* The way on */}
      <Panel
        size="read"
        tick={t('ax-strategy-tick-close', { defaultValue: 'Read next' })}
        className="rc-st-close"
        labelledBy="rc-st-close-h"
      >
        <h2 id="rc-st-close-h" className="rc-t-title">
          {t('hb-st-close', { defaultValue: 'Read how it plays out.' })}
        </h2>
        <div className="rc-actions rc-end">
          <Cta to="/rmh-capital/insights/letter-to-partners-2026">
            {t('hb-st-close-letter', { defaultValue: 'The 2026 letter' })}
          </Cta>
          <Cta to="/rmh-capital/governance" variant="line">
            {t('nav-governance', { defaultValue: 'Governance' })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
