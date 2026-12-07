/**
 * RMH Capital, one transaction (`/rmh-capital/deals/$id`). x is the transaction's own sequence, read left to right:
 *
 * 1. The lead: the heading, the announced line, and the tombstone: the amount as a giant figure (it travels here
 *    from the transaction's ticket), the parties, what it was, the firm and its role, the record line, and a strip
 *    of the Deals page's log axis with this transaction marked among the others, to scale.
 * 2. The announcement: the lede and the body, a reading column each. 3. The figures.
 * 4. Ownership on completion, where there is one: one bar split to scale.
 * 5. The terms, a column each. 6. The timetable, where there is one: the steps in order along the axis.
 * 7. Each business's part, where listed, with its desks. 8. On the record: the quotation, the record line, the fine
 *    print and the satire notice. 9. The other transactions, and the business that acted.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { BUSINESS_IDS, businessName, getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { DEAL_IDS, getDeal } from './content/deals';
import type { DealId } from './content/deals';
import type { Figure as FigureData } from './content/t';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Column, Columns } from './ui/Columns';
import { Cta } from './ui/Cta';
import { Figure } from './ui/Figure';
import { DECADES } from './ui/magnitude';
import { Quote } from './ui/Quote';
import { SatireNotice } from './ui/SatireNotice';
import { Ticket } from './ui/Ticket';

/** The business that acted on each transaction: the firm named on its tombstone (Leveraged Finance, for the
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

  const termsHeading =
    id === 'nvidiamd'
      ? t('deals-nv-terms-heading', { defaultValue: 'Transaction details' })
      : t('hb-deal-terms', { defaultValue: 'Terms' });
  const pos = (n: number) => ({ '--p': Math.round((Math.log10(n) / DECADES) * 10000) / 100 }) as CSSProperties;
  const trillion = t('amount-unit-trillion', { defaultValue: 'trillion' });

  return (
    <Tape axis={{ label: axes.deal }} className="rc-deal">
      {/* 1. The lead: heading and tombstone */}
      <Panel size="lead" className="rc-deal-lead" labelledBy="rc-deal-title" tick={d.tomb.date}>
        <div className="rc-deal-lead-text">
          <h1 id="rc-deal-title" className="rc-t-display rc-deal-h1">
            {d.heading}
          </h1>
          <p className="rc-t-small rc-deal-announced">{d.announced}</p>
        </div>
        <div className="rc-deal-tomb rc-end">
          <Figure
            className="rc-deal-amount"
            value={d.tomb.amount.value}
            unit={d.tomb.amount.unit}
            amount={DEAL_AMOUNT_USD[id]}
            size="giant"
            shift
            transitionName={`rc-deal-${id}`}
          />
          <div className="rc-deal-tomb-data">
            <p className="rc-t-head">{d.tomb.parties}</p>
            <p className="rc-t-small rc-deal-tomb-what">{d.tomb.what}</p>
            <p className="rc-t-small rc-deal-tomb-role">
              <span className="rc-deal-tomb-firm">{d.tomb.firm}</span> <span>{d.tomb.role}</span>
            </p>
            <p className="rc-t-small rc-deal-tomb-record">{d.tomb.record}</p>
          </div>
          <CapLink to="/rmh-capital/deals" hash={id} className="rc-deal-scale">
            <span className="rc-deal-scale-axis" aria-hidden="true">
              {Array.from({ length: DECADES + 1 }, (_, k) => (
                <span
                  key={k}
                  className="rc-deal-scale-tick"
                  style={{ '--p': Math.round((k / DECADES) * 10000) / 100 } as CSSProperties}
                />
              ))}
              {DEAL_IDS.map((o) => (
                <span
                  key={o}
                  className="rc-deal-scale-dot"
                  data-this={o === id ? '' : undefined}
                  style={pos(DEAL_AMOUNT_USD[o])}
                />
              ))}
            </span>
            <span className="rc-deal-scale-ends rc-t-axis" aria-hidden="true">
              <span>{t('ax-deal-scale-from', { defaultValue: '$1' })}</span>
              <span>{t('ax-deal-scale-to', { defaultValue: '$10 {{unit}}', unit: trillion })}</span>
            </span>
            <span className="rc-t-small rc-deal-scale-label">
              {t('ax-deal-scale', { defaultValue: 'See it to scale, among the others' })}
            </span>
          </CapLink>
        </div>
      </Panel>

      {/* 2. The announcement */}
      <Panel
        className="rc-deal-story"
        label={t('ax-deal-tick-story', { defaultValue: 'The announcement' })}
        tick={t('ax-deal-tick-story', { defaultValue: 'The announcement' })}
      >
        <div className="rc-prose-split rc-deal-story-cols">
          <div className="rc-prose rc-prose--read">
            <p className="rc-deal-lede">{d.lede}</p>
          </div>
          {d.body.map((p, k) => (
            <div className="rc-prose rc-prose--read" key={k}>
              <p>{p}</p>
            </div>
          ))}
        </div>
      </Panel>

      {/* 3. The figures */}
      <Panel
        tone="tint"
        className="rc-deal-figures"
        label={t('ax-deal-tick-figures', { defaultValue: 'In figures' })}
        tick={t('ax-deal-tick-figures', { defaultValue: 'In figures' })}
      >
        <Columns as="ul" className="rc-deal-figure-cols">
          {d.figures.map((f, k) => {
            const n = dollars(f);
            return (
              <Column as="li" key={k} className="rc-deal-figure">
                <Figure
                  value={f.value}
                  unit={f.unit}
                  label={f.label}
                  amount={n}
                  magnitude={n === undefined ? 0.5 : undefined}
                  size={/\d/.test(f.value) ? 'large' : 'medium'}
                />
              </Column>
            );
          })}
        </Columns>
      </Panel>

      {/* 4. Ownership on completion */}
      {d.ownership ? (
        <Panel className="rc-deal-own" labelledBy="rc-deal-own-title" tick={d.ownership.heading}>
          <h2 id="rc-deal-own-title" className="rc-t-title">
            {d.ownership.heading}
          </h2>
          <p className="rc-t-body rc-deal-own-text">{d.ownership.text}</p>
          <div
            className="rc-deal-own-chart rc-end"
            style={{ '--a': d.ownership.a.pct, '--b': d.ownership.b.pct } as CSSProperties}
          >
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
        </Panel>
      ) : null}

      {/* 5. The terms */}
      <Panel className="rc-deal-terms" labelledBy="rc-deal-terms-title" tick={termsHeading}>
        <div className="rc-deal-row">
          <h2 id="rc-deal-terms-title" className="rc-t-title rc-deal-intro">
            {termsHeading}
          </h2>
          <Columns as="dl" className="rc-deal-term-cols">
            {d.terms.map((term, k) => (
              <Column key={k} className="rc-deal-term">
                <dt className="rc-t-head">{term.k}</dt>
                <dd className="rc-t-small rc-deal-term-v">{term.v}</dd>
              </Column>
            ))}
          </Columns>
        </div>
      </Panel>

      {/* 6. The timetable */}
      {d.steps ? (
        <Panel
          tone="tint"
          className="rc-deal-steps"
          labelledBy="rc-deal-steps-title"
          tick={t('deals-nv-steps-heading', { defaultValue: 'From announcement to closing' })}
        >
          <h2 id="rc-deal-steps-title" className="rc-t-title">
            {t('deals-nv-steps-heading', { defaultValue: 'From announcement to closing' })}
          </h2>
          <ol className="rc-deal-step-list rc-end">
            {d.steps.map((s, k) => (
              <li key={k} className="rc-deal-step">
                <p className="rc-t-title rc-deal-step-when">{s.when}</p>
                <h3 className="rc-t-head">{s.what}</h3>
                <p className="rc-t-small rc-deal-step-text">{s.text}</p>
              </li>
            ))}
          </ol>
        </Panel>
      ) : null}

      {/* 7. Each business's part */}
      {d.roles ? (
        <Panel className="rc-deal-roles" labelledBy="rc-deal-roles-title" tick={d.roles.heading}>
          <div className="rc-deal-row">
            <div className="rc-deal-intro">
              <h2 id="rc-deal-roles-title" className="rc-t-title">
                {d.roles.heading}
              </h2>
              <p className="rc-t-body rc-deal-muted">{d.roles.intro}</p>
            </div>
            <ul className="rc-cols rc-deal-role-list">
              {d.roles.list.map((r) => {
                const b = roleBusiness(r.name);
                return (
                  <li key={r.name} className={`rc-col rc-deal-role${r.desks ? ' rc-deal-role--desks' : ''}`}>
                    <div className="rc-deal-role-main">
                      <h3 className="rc-t-head">
                        {b ? (
                          <CapLink to={`/rmh-capital/businesses/${b}`} className="rc-link">
                            {r.name}
                          </CapLink>
                        ) : (
                          r.name
                        )}
                      </h3>
                      <p className="rc-t-small rc-deal-muted">{r.text}</p>
                    </div>
                    {r.desks ? (
                      <dl className="rc-deal-desks">
                        {r.desks.map((desk) => (
                          <div key={desk.k} className="rc-deal-desk">
                            <dt className="rc-t-small rc-deal-desk-k">{desk.k}</dt>
                            <dd className="rc-t-small rc-deal-muted">{desk.v}</dd>
                          </div>
                        ))}
                      </dl>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          </div>
        </Panel>
      ) : null}

      {/* 8. On the record */}
      <Panel
        tone="tint"
        className="rc-deal-record"
        label={t('ax-deal-tick-record', { defaultValue: 'On the record' })}
        tick={t('ax-deal-tick-record', { defaultValue: 'On the record' })}
      >
        <div className="rc-deal-row rc-deal-record-row">
          {d.quote || d.record ? (
            <div className="rc-deal-said">
              {d.quote ? <Quote text={d.quote.text} by={d.quote.by} /> : null}
              {d.record ? <p className="rc-t-head rc-deal-record-line">{d.record}</p> : null}
            </div>
          ) : null}
          <div className="rc-deal-fine">
            {d.fine ? (
              <p className="rc-t-small rc-deal-fine-text">
                {d.fine.heading ? <b>{d.fine.heading} </b> : null}
                {d.fine.text}
              </p>
            ) : null}
            <SatireNotice />
          </div>
        </div>
      </Panel>

      {/* 9. The other transactions, and the business that acted */}
      <Panel
        as="nav"
        className="rc-deal-others"
        labelledBy="rc-deal-others-title"
        tick={t('hb-deal-others', { defaultValue: 'Other transactions' })}
      >
        <div className="rc-deal-row">
          <div className="rc-deal-intro">
            <h2 id="rc-deal-others-title" className="rc-t-title">
              {t('hb-deal-others', { defaultValue: 'Other transactions' })}
            </h2>
            <Cta to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
              {t('deals-cta', { defaultValue: 'Discuss a transaction' })}
            </Cta>
          </div>
          <ul className="rc-deal-tickets">
            {others.map((o) => (
              <li key={o.id}>
                <Ticket deal={o} />
              </li>
            ))}
          </ul>
          <div className="rc-deal-acted">
            <h2 className="rc-t-title">{t('ax-deal-acted', { defaultValue: 'The business that acted' })}</h2>
            <p className="rc-t-head">
              {acted.name}
              {acted.alias ? <span className="rc-deal-muted"> {acted.alias}</span> : null}
            </p>
            <p className="rc-t-small rc-deal-muted">{acted.short}</p>
            <Cta to={`/rmh-capital/businesses/${acted.id}`} variant="line">
              {t('hb-biz-enter', { defaultValue: 'Enter {{name}}', name: acted.name })}
            </Cta>
          </div>
        </div>
      </Panel>
    </Tape>
  );
}
