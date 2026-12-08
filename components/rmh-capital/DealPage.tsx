/**
 * RMH Capital, one transaction (`/rmh-capital/deals/$id`). Three stretches, then the end panel:
 *
 * 1. The lead: the headline (in ink) with the lede under it, the amount as a giant figure with its `<ScaleNote>`
 *    (the other transactions as hollow dots), the parties, what it was, the firm, its role and the date, and the
 *    deal toy (`<Tombstone>`: 3D on a fine pointer, a flat card everywhere else). The toy is decorative to assistive
 *    tech: the page prints every string the engraving carries.
 * 2. "The announcement": one column stack. The aside holds the figures; the items are the story, the ownership on
 *    completion (a bar that draws to scale as it arrives), the terms, and on the NvidiAMD transaction the timetable
 *    (a line that draws down its steps) and each business's part.
 * 3. The quotation, the lead business and "Other transactions", on one screen.
 *
 * The page carries no satire notice, forward-looking statement or "matter of record" line: the end panel carries the
 * one notice.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { BUSINESS_IDS, businessName, getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { DEAL_IDS, getDeal } from './content/deals';
import type { DealId } from './content/deals';
import type { Figure as FigureData } from './content/t';
import { Ink } from './ink/Ink';
import { Tombstone } from './scene/tombstone/Tombstone';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Figure } from './ui/Figure';
import { Quote } from './ui/Quote';
import { ScaleNote } from './ui/ScaleNote';
import { Ticket } from './ui/Ticket';

/** The lead business on each transaction: the firm named on its tombstone (Leveraged Finance, for the
 *  Tibetan Buddhism facility, sits in Investment Banking). */
const ACTED: Record<DealId, BusinessId> = {
  'rmh-studios': 'venture-capital',
  nvidiamd: 'investment-banking',
  'tibetan-buddhism': 'investment-banking',
  'university-of-minnesota': 'management-consulting',
};

export function DealPage({ id }: { id: DealId }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const d = getDeal(t, id);
  const others = DEAL_IDS.filter((x) => x !== id).map((x) => getDeal(t, x));
  const acted = getBusiness(t, ACTED[id]);

  const scale: Record<string, number> = {
    [t('tomb-unit-million', { defaultValue: 'million' })]: 1e6,
    [t('tomb-unit-billion', { defaultValue: 'billion' })]: 1e9,
    [t('amount-unit-trillion', { defaultValue: 'trillion' })]: 1e12,
  };
  /** A published dollar figure as a number, for its width only; the text printed is always the record's own. */
  const dollars = (f: FigureData): number | undefined => {
    const m = /^\$(\d+(?:\.\d+)?)$/.exec(f.value);
    if (!m) return undefined;
    return Number(m[1]) * (f.unit ? (scale[f.unit] ?? 1) : 1);
  };
  /** A role's business, when its name is a business's name. */
  const roleBusiness = (name: string) => BUSINESS_IDS.find((b) => businessName(t, b) === name);

  const storyName = t('ax-deal-tick-story', { defaultValue: 'The announcement' });
  const termsHeading =
    id === 'nvidiamd'
      ? t('deals-nv-terms-heading', { defaultValue: 'Transaction details' })
      : t('hb-deal-terms', { defaultValue: 'Terms' });
  const othersName = t('hb-deal-others', { defaultValue: 'Other transactions' });
  const toy = {
    title: d.tomb.parties,
    amount: d.tomb.amount.value,
    unit: d.tomb.amount.unit,
    what: d.tomb.what,
    firm: d.tomb.firm,
    role: d.tomb.role,
    date: d.tomb.date,
    iso: d.iso,
  };

  return (
    <Tape axis={{ label: axes.deal }} className="rc-deal">
      {/* 1. The lead: headline, lede, the amount and the toy */}
      <Panel size="lead" className="rc-deal-lead" labelledBy="rc-deal-title" tick={d.tomb.date}>
        <div className="rc-deal-text">
          <Ink as="h1" id="rc-deal-title" className="rc-t-display rc-deal-h1">
            {d.heading}
          </Ink>
          <p className="rc-deal-lede">{d.lede}</p>
          <div className="rc-deal-foot">
            <div className="rc-deal-amount">
              <Figure
                value={d.tomb.amount.value}
                unit={d.tomb.amount.unit}
                amount={DEAL_AMOUNT_USD[id]}
                size="giant"
                shift
                transitionName={`rc-deal-${id}`}
              />
              <ScaleNote usd={DEAL_AMOUNT_USD[id]} others={others.map((o) => DEAL_AMOUNT_USD[o.id])} />
            </div>
            <div className="rc-deal-facts">
              <p className="rc-t-head">{d.tomb.parties}</p>
              <p className="rc-t-small rc-deal-what">{d.tomb.what}</p>
              <p className="rc-t-small rc-deal-role">
                <span className="rc-deal-firm">{d.tomb.firm}</span> <span>{d.tomb.role}</span>
                {', '}
                <time dateTime={d.iso}>{d.tomb.date}</time>
              </p>
            </div>
          </div>
        </div>
        <div className="rc-deal-toy">
          <Tombstone className="rc-tomb--fit-height" tone="paper" decorative {...toy} />
        </div>
      </Panel>

      {/* 2. The announcement: the figures in the aside, the story, ownership, terms, timetable and roles in the column */}
      <Stack
        id="rc-deal-story"
        className="rc-deal-story"
        labelledBy="rc-deal-story-title"
        tick={storyName}
        aside={
          <>
            <Ink as="h2" id="rc-deal-story-title" className="rc-t-display">
              {storyName}
            </Ink>
            <ul className="rc-deal-figs" aria-label={t('ax-deal-tick-figures', { defaultValue: 'In figures' })}>
              {d.figures.map((f, k) => {
                const n = dollars(f);
                return (
                  <li key={k}>
                    <Figure
                      value={f.value}
                      unit={f.unit}
                      label={f.label}
                      amount={n}
                      magnitude={n === undefined ? 0.5 : undefined}
                      size={/\d/.test(f.value) ? 'large' : 'medium'}
                    />
                  </li>
                );
              })}
            </ul>
          </>
        }
      >
        <StackItem
          id="rc-deal-body"
          tick={t('ax-deal-story-tick', { defaultValue: 'The story' })}
          labelledBy="rc-deal-body-h"
          className="rc-deal-item"
        >
          <h3 id="rc-deal-body-h" className="rc-t-title">
            {t('ax-deal-story-tick', { defaultValue: 'The story' })}
          </h3>
          <div className="rc-deal-body">
            {d.body.map((p, k) => (
              <p key={k}>{p}</p>
            ))}
          </div>
        </StackItem>

        {d.ownership ? (
          <StackItem
            id="rc-deal-own"
            tick={d.ownership.heading}
            labelledBy="rc-deal-own-h"
            className="rc-deal-item rc-deal-own"
          >
            <h3 id="rc-deal-own-h" className="rc-t-title">
              {d.ownership.heading}
            </h3>
            <p className="rc-deal-body">{d.ownership.text}</p>
            <div className="rc-deal-own-chart" style={{ '--a': d.ownership.a.pct, '--b': d.ownership.b.pct } as CSSProperties}>
              <span className="rc-deal-own-bar" aria-hidden="true">
                <span className="rc-deal-own-a" />
                <span className="rc-deal-own-b" />
              </span>
              <dl className="rc-deal-own-key">
                <div>
                  <dt className="rc-t-figure rc-deal-own-pct">{d.ownership.a.pct}%</dt>
                  <dd className="rc-t-small">{d.ownership.a.who}</dd>
                </div>
                <div>
                  <dt className="rc-t-figure rc-deal-own-pct">{d.ownership.b.pct}%</dt>
                  <dd className="rc-t-small">{d.ownership.b.who}</dd>
                </div>
              </dl>
            </div>
          </StackItem>
        ) : null}

        <StackItem id="rc-deal-terms" tick={termsHeading} labelledBy="rc-deal-terms-h" className="rc-deal-item">
          <h3 id="rc-deal-terms-h" className="rc-t-title">
            {termsHeading}
          </h3>
          <dl className="rc-deal-terms">
            {d.terms.map((term, k) => (
              <div key={k}>
                <dt className="rc-t-head">{term.k}</dt>
                <dd>{term.v}</dd>
              </div>
            ))}
          </dl>
        </StackItem>

        {d.steps ? (
          <StackItem
            id="rc-deal-steps"
            tick={t('deals-nv-steps-heading', { defaultValue: 'From announcement to closing' })}
            labelledBy="rc-deal-steps-h"
            className="rc-deal-item rc-deal-steps"
          >
            <h3 id="rc-deal-steps-h" className="rc-t-title">
              {t('deals-nv-steps-heading', { defaultValue: 'From announcement to closing' })}
            </h3>
            <ol className="rc-deal-step-list">
              {d.steps.map((s, k) => (
                <li key={k} className="rc-deal-step">
                  <p className="rc-t-head rc-deal-step-when">{s.when}</p>
                  <h4 className="rc-t-head">{s.what}</h4>
                  <p className="rc-deal-step-text">{s.text}</p>
                </li>
              ))}
            </ol>
          </StackItem>
        ) : null}

        {d.roles ? (
          <StackItem id="rc-deal-roles" tick={d.roles.heading} labelledBy="rc-deal-roles-h" className="rc-deal-item">
            <h3 id="rc-deal-roles-h" className="rc-t-title">
              {d.roles.heading}
            </h3>
            <p className="rc-deal-body">{d.roles.intro}</p>
            <ul className="rc-deal-roles">
              {d.roles.list.map((r) => {
                const b = roleBusiness(r.name);
                return (
                  <li key={r.name} className="rc-deal-role-item">
                    <h4 className="rc-t-head">
                      {b ? (
                        <CapLink to={`/rmh-capital/businesses/${b}`} className="rc-link">
                          {r.name}
                        </CapLink>
                      ) : (
                        r.name
                      )}
                    </h4>
                    <p className="rc-deal-role-text">{r.text}</p>
                    {r.desks ? (
                      <dl className="rc-deal-desks">
                        {r.desks.map((desk) => (
                          <div key={desk.k}>
                            <dt className="rc-t-small">{desk.k}</dt>
                            <dd className="rc-t-small">{desk.v}</dd>
                          </div>
                        ))}
                      </dl>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          </StackItem>
        ) : null}
      </Stack>

      {/* 3. The quotation, the lead business and the other transactions */}
      <Panel
        size="screen"
        as="nav"
        className={`rc-deal-end${d.quote ? '' : ' rc-deal-end--bare'}`}
        labelledBy="rc-deal-others-title"
        tick={othersName}
      >
        {d.quote ? (
          <div className="rc-deal-said">
            <Quote text={d.quote.text} by={d.quote.by} />
          </div>
        ) : null}
        <div className="rc-deal-biz">
          <h3 className="rc-t-title">{acted.alias ?? acted.name}</h3>
          <p className="rc-deal-biz-short">{acted.short}</p>
          <Cta to={`/rmh-capital/businesses/${acted.id}`} variant="line">
            {t('hb-biz-enter', { defaultValue: 'Enter {{name}}', name: acted.name })}
          </Cta>
        </div>
        <section className="rc-deal-others" aria-labelledby="rc-deal-others-title">
          <h2 id="rc-deal-others-title" className="rc-t-title">
            {othersName}
          </h2>
          <ul>
            {others.map((o) => (
              <li key={o.id}>
                <Ticket deal={o} heading="h3" />
              </li>
            ))}
          </ul>
        </section>
      </Panel>
    </Tape>
  );
}
