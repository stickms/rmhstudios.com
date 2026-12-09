/**
 * RMH Capital, one transaction (`/rmh-capital/deals/$id`). Three stretches, then the end panel:
 *
 * 1. The lead: the headline (in ink) with its one-sentence lede (role, client, size) under it, and the deal toy
 *    (`<Tombstone>`: 3D on a fine pointer, a flat card everywhere else), which carries the amount: the lead states it
 *    once, large. The toy is decorative to assistive tech: the page prints every string the engraving carries.
 * 2. "The transaction": one column stack. The aside holds the key figures; the items are the summary (one paragraph),
 *    the ownership on completion (a bar that draws to scale as it arrives), the valuation (when the record has one: on
 *    a phone it follows the merged ownership and terms screen), the terms, and on the NvidiAMD
 *    transaction the timetable (a line that draws down its steps) and each business's part. On a desktop the window
 *    holds two blocks at a time.
 * 3. "Other transactions": the other three as cards across the top, then the quotation (if any) and the lead
 *    business side by side. On a phone it is one vertical screen: the heading, three compact rows, the business.
 *
 * The page carries no satire notice, forward-looking statement or "matter of record" line: the end panel carries the
 * one notice.
 */
import { useSyncExternalStore } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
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
import { Ticket } from './ui/Ticket';

/** The lead business on each transaction: the firm named on its tombstone (Leveraged Finance, for the
 *  Tibetan Buddhism facility, sits in Investment Banking). */
const ACTED: Record<DealId, BusinessId> = {
  'rmh-pmc': 'private-equity',
  'rmh-studios': 'venture-capital',
  nvidiamd: 'investment-banking',
  'tibetan-buddhism': 'investment-banking',
  'university-of-minnesota': 'management-consulting',
};

/** A phone (under 820px) shows the ownership and the terms on one screen; the server renders the desktop's. */
const PHONE = '(max-width: 819px)';
const subscribePhone = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(PHONE);
  q.addEventListener('change', cb);
  return () => q.removeEventListener('change', cb);
};
const isPhone = () => typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia(PHONE).matches;
const never = () => false;

/** The pinned stack (a fine pointer, 820px and 31.25em or more): its roles stand two to a row, the heading with the first
 *  row, so no stop ends on the heading alone. Elsewhere the heading travels with the first role. */
const PINNED = '(pointer: fine) and (min-width: 820px) and (min-height: 31.25em)';
const subscribePinned = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(PINNED);
  q.addEventListener('change', cb);
  return () => q.removeEventListener('change', cb);
};
const isPinned = () => typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia(PINNED).matches;

export function DealPage({ id }: { id: DealId }) {
  const { t } = useTranslation('c-rmh-capital');
  const phone = useSyncExternalStore(subscribePhone, isPhone, never);
  const pinned = useSyncExternalStore(subscribePinned, isPinned, never);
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

  const storyName = t('ax-deal-tick-transaction', { defaultValue: 'The transaction' });
  const termsHeading = t('hb-deal-terms', { defaultValue: 'Terms' });
  const othersName = t('hb-deal-others', { defaultValue: 'Other transactions' });
  /** The aside shows what the lead and the toy do not already carry: not the amount, not the role. */
  const asideFigures = d.figures.filter(
    (f) =>
      !(f.value === d.tomb.amount.value && f.unit === d.tomb.amount.unit) &&
      !d.tomb.role.toLowerCase().includes(f.value.toLowerCase()),
  );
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

  const merged = phone && !!d.ownership;
  const ownTermsName = t('ax-deal-own-terms-r6', { defaultValue: 'Ownership and terms' });
  const ownershipEl = d.ownership ? (
    <>
      <h3 id="rc-deal-own-h" className="rc-t-title">
        {d.ownership.heading}
      </h3>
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
    </>
  ) : null;
  const termsEl = (
    <>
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
    </>
  );

  /** The valuation, a sum of parts: built like the terms, and its last row (the result) is set larger. */
  const valuationEl = d.valuation ? (
    <>
      <h3 id="rc-deal-val-h" className="rc-t-title">
        {d.valuation.heading}
      </h3>
      <dl className="rc-deal-terms rc-deal-val">
        {d.valuation.rows.map((row, k, all) => (
          <div key={k} className={k === all.length - 1 ? 'rc-deal-val-result' : undefined}>
            <dt className="rc-t-head">{row.k}</dt>
            <dd className={k === all.length - 1 ? 'rc-t-figure' : undefined}>{row.v}</dd>
          </div>
        ))}
      </dl>
    </>
  ) : null;

  /** One role: its business's name, what it did, and the way to that business. */
  const roleBlock = (r: { name: string; text: string }, k: number, bare: boolean) => {
    const b = roleBusiness(r.name);
    const body = (
      <>
        <h3 id={`rc-deal-role-${k}-h`} className="rc-t-title">
          {r.name}
        </h3>
        <p className="rc-deal-body rc-deal-role-text">{r.text}</p>
        {b ? (
          <CapLink to={`/rmh-capital/businesses/${b}`} className="rc-link rc-deal-role-link">
            {t('ax-deal-open-biz-r5', { defaultValue: 'Open {{name}}', name: r.name })}
          </CapLink>
        ) : null}
      </>
    );
    return bare ? body : (
      <div key={r.name} className="rc-deal-role-block">
        {body}
      </div>
    );
  };
  const roleRows = d.roles ? Array.from({ length: Math.ceil(d.roles.list.length / 2) }, (_, i) => d.roles!.list.slice(i * 2, i * 2 + 2)) : [];

  return (
    <Tape axis={{ label: axes.deal }} className="rc-deal">
      {/* 1. The lead: headline, lede and the toy (which carries the amount) */}
      <Panel
        size="lead"
        className="rc-deal-lead"
        labelledBy="rc-deal-title"
        tick={t('ax-deal-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-deal-text">
          <Ink as="h1" id="rc-deal-title" className="rc-t-display rc-deal-h1">
            {d.heading}
          </Ink>
          {d.lede ? <p className="rc-deal-lede">{d.lede}</p> : null}
          <div className="rc-deal-facts rc-visually-hidden">
            <p className="rc-t-head">{d.tomb.parties}</p>
            <p className="rc-t-small rc-deal-what">{d.tomb.what}</p>
            <p className="rc-t-small rc-deal-role">
              <span className="rc-deal-firm">{d.tomb.firm}</span> <span>{d.tomb.role}</span>
              {', '}
              <time dateTime={d.iso}>{d.tomb.date}</time>
            </p>
          </div>
        </div>
        <div className="rc-deal-toy">
          <Tombstone className="rc-tomb--fit-height" tone="paper" decorative {...toy} />
        </div>
      </Panel>

      {/* 2. The transaction: the figures in the aside; summary, ownership, terms, timetable and roles in the column */}
      <Stack
        id="rc-deal-story"
        className="rc-deal-story"
        labelledBy="rc-deal-story-title"
        hold="none"
        tick={storyName}
        aside={
          <>
            <Ink as="h2" id="rc-deal-story-title" className="rc-t-section">
              {storyName}
            </Ink>
            <ul className="rc-deal-figs" aria-label={t('ax-deal-tick-figures', { defaultValue: 'In figures' })}>
              {asideFigures.map((f, k) => {
                const n = dollars(f);
                return (
                  <li key={k}>
                    <Figure
                      value={f.value}
                      unit={f.unit}
                      label={f.label}
                      amount={n}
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
          tick={t('ax-deal-story-tick-r3', { defaultValue: 'Summary' })}
          ariaLabel={t('ax-deal-story-tick-r3', { defaultValue: 'Summary' })}
          className="rc-deal-item rc-stack-item--plain"
        >
          <div className="rc-deal-body">
            {d.body.map((p, k) => (
              <p key={k}>{p}</p>
            ))}
          </div>
        </StackItem>

        {d.ownership && !merged ? (
          <StackItem
            id="rc-deal-own"
            tick={d.ownership.heading}
            labelledBy="rc-deal-own-h"
            className="rc-deal-item rc-deal-own rc-stack-item--plain"
          >
            {ownershipEl}
          </StackItem>
        ) : null}

        {d.valuation && !merged ? (
          <StackItem
            id="rc-deal-val"
            tick={d.valuation.heading}
            labelledBy="rc-deal-val-h"
            className="rc-deal-item rc-deal-val-item rc-stack-item--plain"
          >
            {valuationEl}
          </StackItem>
        ) : null}

        <StackItem
          id="rc-deal-terms"
          tick={merged ? ownTermsName : termsHeading}
          labelledBy={merged ? 'rc-deal-own-h' : 'rc-deal-terms-h'}
          className={`rc-deal-item rc-stack-item--plain${merged ? ' rc-deal-own' : ''}`}
        >
          {merged ? ownershipEl : null}
          {merged ? <div className="rc-deal-sub">{termsEl}</div> : termsEl}
        </StackItem>

        {d.valuation && merged ? (
          <StackItem
            id="rc-deal-val"
            tick={d.valuation.heading}
            labelledBy="rc-deal-val-h"
            className="rc-deal-item rc-deal-val-item rc-stack-item--plain"
          >
            {valuationEl}
          </StackItem>
        ) : null}

        {d.steps ? (
          <StackItem
            id="rc-deal-steps"
            tick={t('deals-nv-steps-heading-r3', { defaultValue: 'Timetable' })}
            labelledBy="rc-deal-steps-h"
            className="rc-deal-item rc-deal-steps rc-stack-item--plain"
          >
            <h3 id="rc-deal-steps-h" className="rc-t-title">
              {t('deals-nv-steps-heading-r3', { defaultValue: 'Timetable' })}
            </h3>
            <ol className="rc-deal-step-list">
              {d.steps.map((s, k) => (
                <li key={k} className="rc-deal-step">
                  <p className="rc-t-head rc-deal-step-when">{s.when}</p>
                  <h4 className="rc-t-head">{s.what}</h4>
                  {s.text ? <p className="rc-deal-step-text">{s.text}</p> : null}
                </li>
              ))}
            </ol>
          </StackItem>
        ) : null}

        {d.roles && pinned
          ? roleRows.map((row, r) => (
              <StackItem
                key={r}
                id={`rc-deal-roles-${r}`}
                tick={r === 0 ? d.roles!.heading : row[0]!.name}
                labelledBy={r === 0 ? 'rc-deal-roles-h' : undefined}
                ariaLabel={r === 0 ? undefined : row.map((x) => x.name).join(', ')}
                className="rc-deal-item rc-deal-role-row rc-stack-item--plain"
              >
                {r === 0 ? (
                  <h3 id="rc-deal-roles-h" className="rc-t-title">
                    {d.roles!.heading}
                  </h3>
                ) : null}
                <div className="rc-deal-role-pair">
                  {row.map((x, k) => roleBlock(x, r * 2 + k, false))}
                </div>
              </StackItem>
            ))
          : null}

        {d.roles && !pinned ? (
          <StackItem
            id="rc-deal-roles"
            tick={d.roles.heading}
            labelledBy="rc-deal-roles-h"
            className="rc-deal-item rc-deal-roles-head rc-stack-item--plain"
          >
            <h3 id="rc-deal-roles-h" className="rc-t-title">
              {d.roles.heading}
            </h3>
          </StackItem>
        ) : null}

        {d.roles && !pinned
          ? d.roles.list.map((r, k) => (
              <StackItem
                key={r.name}
                id={`rc-deal-role-${k}`}
                tick={r.name}
                labelledBy={`rc-deal-role-${k}-h`}
                className="rc-deal-item rc-deal-role-item rc-stack-item--plain"
              >
                {k === 0 ? (
                  <p className="rc-t-title rc-deal-roles-inline" aria-hidden="true">
                    {d.roles!.heading}
                  </p>
                ) : null}
                {roleBlock(r, k, true)}
              </StackItem>
            ))
          : null}
      </Stack>

      {/* 3. The other transactions, the quotation and the lead business */}
      <Panel
        size="screen"
        className={`rc-deal-end${d.quote ? '' : ' rc-deal-end--bare'}`}
        labelledBy="rc-deal-others-title"
        tick={othersName}
      >
        <nav className="rc-deal-others" aria-labelledby="rc-deal-others-title">
          <Ink as="h2" id="rc-deal-others-title" className="rc-t-section">
            {othersName}
          </Ink>
          <ul>
            {others.map((o) => (
              <li key={o.id}>
                <Ticket deal={o} heading="h3" />
              </li>
            ))}
          </ul>
        </nav>
        {d.quote ? (
          <div className="rc-deal-said">
            {/* The quotation is in the record's language, which may not be the page's: the paragraph takes its own
                direction and language from its letters, so its quotation marks are the Latin pair on the right sides in Arabic too. */}
            <figure className="rc-quote rc-quote--large">
              <blockquote className="rc-quote-text">
                <p dir="auto" lang={/[؀-ۿ]/.test(d.quote.text) ? undefined : 'en'}>
                  {d.quote.text}
                </p>
              </blockquote>
              <figcaption className="rc-quote-by rc-t-small">
                <bdi dir="auto" className="rc-quote-name">
                  {d.quote.by}
                </bdi>
              </figcaption>
            </figure>
          </div>
        ) : null}
        <div className="rc-deal-biz">
          <p className="rc-deal-biz-short">{acted.short}</p>
          <Cta to={`/rmh-capital/businesses/${acted.id}`} variant="line">
            {t('ax-deal-open-biz-r5', { defaultValue: 'Open {{name}}', name: acted.name })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
