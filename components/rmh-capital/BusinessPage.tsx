/**
 * RMH Capital, one business (`/rmh-capital/businesses/$id`). x is that business's own sequence, and the rail prints
 * the section under the marker: what it is, the rules it runs by, its figures, what it does, where it hands a client
 * on, who leads it, the transactions it worked on, and its neighbours on the company arc.
 *
 * The name is the headline, set across the lead in the colour-shifting ink. Every figure is placed by its own
 * magnitude (the figure's width), and the neighbours panel draws the arc as a row of six stops with this one marked.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { getDeal } from './content/deals';
import type { DealId } from './content/deals';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Column, Columns } from './ui/Columns';
import { Cta } from './ui/Cta';
import { Figure } from './ui/Figure';
import { Prose } from './ui/Prose';
import { Quote } from './ui/Quote';
import { SatireNotice } from './ui/SatireNotice';
import { Ticket } from './ui/Ticket';

const INQUIRY: Record<BusinessId, string> = {
  'investment-banking': 'Investment Banking',
  markets: 'Markets',
  'corporate-banking': 'Corporate Banking',
  'venture-capital': 'Venture Capital',
  'management-consulting': 'General Inquiry',
  'private-equity': 'General Inquiry',
};

/** The order a company usually meets the businesses: first cheque to last sale. Identical to the home page. */
const STAGES: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/**
 * The transactions each business is named on in the deal records: the tombstone's own firm (RMHCombinator,
 * RMHcKinsey) or a role of the same name on the NvidiAMD mandate. Corporate Banking is named on none.
 */
const DEALS_OF: Record<BusinessId, DealId[]> = {
  'venture-capital': ['rmh-studios'],
  'corporate-banking': [],
  'investment-banking': ['tibetan-buddhism', 'nvidiamd'],
  markets: ['nvidiamd'],
  'management-consulting': ['university-of-minnesota', 'nvidiamd'],
  'private-equity': ['nvidiamd'],
};

/** A figure's size in its own units, when it is a plain quantity, so its width can follow its magnitude. */
function quantity(value: string, unit: string | undefined, billion: string, million: string): number | undefined {
  if (/\bin\b|\//.test(value)) return undefined;
  const nums = value.match(/\d[\d,]*(?:\.\d+)?/g);
  if (!nums) return undefined;
  const n = Number(nums[nums.length - 1]!.replace(/,/g, ''));
  if (unit === billion) return n * 1e9;
  if (unit === million) return n * 1e6;
  return n;
}

export function BusinessPage({ id }: { id: BusinessId }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const b = getBusiness(t, id);
  const stages = STAGES.map((s) => getBusiness(t, s));
  const i = STAGES.indexOf(id);
  const prev = stages[(i + stages.length - 1) % stages.length]!;
  const next = stages[(i + 1) % stages.length]!;
  const deals = DEALS_OF[id]
    .map((d) => getDeal(t, d))
    .sort((a, c) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[c.id]);
  const billion = t('tomb-unit-billion', { defaultValue: 'billion' });
  const million = t('tomb-unit-million', { defaultValue: 'million' });
  const brand = b.alias ?? b.name;

  return (
    <Tape axis={{ label: b.name }}>
      {/* 1. What it is */}
      <Panel
        size="lead"
        className="rc-biz-lead"
        labelledBy="rc-biz-title"
        tick={t('ax-business-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1
          id="rc-biz-title"
          className="rc-t-mega rc-shift rc-biz-h1"
          style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
        >
          {b.name}
        </h1>
        <div className="rc-biz-under">
          <div className="rc-biz-id">
            {b.alias ? <p className="rc-t-title rc-biz-alias">{b.alias}</p> : null}
            <p className="rc-t-head rc-biz-motto">{b.motto}</p>
            <p className="rc-t-body rc-biz-short">{b.short}</p>
          </div>
          <p className="rc-t-body rc-biz-lede">{b.lede}</p>
        </div>
      </Panel>

      {/* 2. The rules it runs by */}
      <Panel
        className="rc-biz-rules"
        labelledBy="rc-biz-rules-title"
        tick={t('hb-bp-how-eyebrow', { defaultValue: 'How it works' })}
      >
        <h2 id="rc-biz-rules-title" className="rc-t-title rc-biz-rules-title">
          {t('hb-bp-how-title', { defaultValue: 'The rules we run it by.' })}
        </h2>
        <Prose paras={b.body} split size="col" className="rc-biz-rules-text" />
      </Panel>

      {/* 3. Its figures, each as wide as its magnitude */}
      <Panel
        tone="tint"
        className="rc-biz-figures"
        label={t('ax-business-figures-label', { defaultValue: 'Figures' })}
        tick={t('ax-business-tick-figures', { defaultValue: 'In figures' })}
      >
        <Columns as="ul" className="rc-biz-figs">
          {b.figures.map((f) => (
            <Column as="li" size="narrow" key={f.label}>
              <Figure
                size="large"
                value={f.value}
                unit={f.unit}
                label={f.label}
                amount={quantity(f.value, f.unit, billion, million)}
              />
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 4. What it does */}
      <Panel
        className="rc-biz-caps"
        labelledBy="rc-biz-caps-title"
        tick={t('hb-bp-caps-eyebrow', { defaultValue: 'Capabilities' })}
      >
        <h2 id="rc-biz-caps-title" className="rc-t-title rc-biz-caps-title">
          {t('hb-bp-caps-title', { defaultValue: 'What we do, line by line.' })}
        </h2>
        <Columns
          as="ul"
          className="rc-biz-caps-list"
          label={t('hb-bp-caps-caption', { defaultValue: '{{name}}: capabilities', name: brand })}
        >
          {b.capabilities.map((c) => (
            <Column as="li" key={c.name}>
              <h3 className="rc-t-head">{c.name}</h3>
              <p className="rc-t-small rc-biz-cap-line">{c.line}</p>
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 5. Where it hands a client on, and who leads it */}
      <Panel
        className="rc-biz-hand"
        labelledBy="rc-biz-hand-title"
        tick={t('hb-bp-hand-eyebrow', { defaultValue: 'One firm' })}
      >
        <div className="rc-biz-hand-row">
          <div className="rc-biz-hand-block">
            <h2 id="rc-biz-hand-title" className="rc-t-title rc-biz-hand-title">
              {t('hb-bp-hand-title', { defaultValue: 'Where it hands a client on.' })}
            </h2>
            <Columns as="ul" className="rc-biz-hand-list">
              {b.handoffs.map((h) => (
                <Column as="li" key={h}>
                  <p className="rc-t-body">{h}</p>
                </Column>
              ))}
            </Columns>
          </div>
          <Quote
            className="rc-biz-quote"
            size="medium"
            text={b.leader.quote}
            by={b.leader.name}
            role={b.leader.title}
          />
        </div>
      </Panel>

      {/* 6. The transactions it worked on */}
      {deals.length > 0 ? (
        <Panel
          className="rc-biz-deals"
          labelledBy="rc-biz-deals-title"
          tick={t('nav-deals', { defaultValue: 'Deals' })}
        >
          <div className="rc-biz-deals-row">
            <div className="rc-biz-deals-intro">
              <h2 id="rc-biz-deals-title" className="rc-t-title">
                {t('ax-business-deals-title', { defaultValue: 'Transactions this business worked on.' })}
              </h2>
              <SatireNotice />
            </div>
            <ul className="rc-biz-tickets">
              {deals.map((d) => (
                <li key={d.id}>
                  <Ticket deal={d} />
                </li>
              ))}
            </ul>
          </div>
        </Panel>
      ) : null}

      {/* 7. Its neighbours on the arc, and the way on */}
      <Panel
        className="rc-biz-next"
        label={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}
        tick={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}
      >
        <nav className="rc-biz-neigh" aria-label={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}>
          <CapLink to={`/rmh-capital/businesses/${prev.id}`} className="rc-biz-neighbour" rel="prev">
            <span className="rc-t-title rc-biz-neighbour-name">{prev.alias ?? prev.name}</span>
            <span className="rc-t-small rc-biz-neighbour-k">{t('hb-bp-prev', { defaultValue: 'Previous' })}</span>
            <span className="rc-t-small rc-biz-neighbour-motto">{prev.motto}</span>
          </CapLink>
          <CapLink to={`/rmh-capital/businesses/${next.id}`} className="rc-biz-neighbour" rel="next">
            <span className="rc-t-title rc-biz-neighbour-name">{next.alias ?? next.name}</span>
            <span className="rc-t-small rc-biz-neighbour-k">{t('hb-bp-next', { defaultValue: 'Next' })}</span>
            <span className="rc-t-small rc-biz-neighbour-motto">{next.motto}</span>
          </CapLink>
        </nav>
        <ol className="rc-biz-strip rc-t-axis" aria-label={axes.businesses}>
          {stages.map((s) => (
            <li key={s.id} className="rc-biz-stop" aria-current={s.id === id ? 'true' : undefined}>
              {s.id === id ? (
                <span>{s.alias ?? s.name}</span>
              ) : (
                <CapLink to={`/rmh-capital/businesses/${s.id}`}>{s.alias ?? s.name}</CapLink>
              )}
            </li>
          ))}
        </ol>
        <div className="rc-biz-close">
          <h2 className="rc-t-title">{t('hb-bp-close', { defaultValue: 'Talk to the people who run it.' })}</h2>
          <div className="rc-actions">
            <Cta to="/rmh-capital/contact" search={{ type: INQUIRY[id] }}>
              {t('cta-link-businesses-page', { defaultValue: 'Start a conversation' })}
            </Cta>
            <Cta to="/rmh-capital/businesses" variant="line">
              {t('hb-bp-all', { defaultValue: 'All six businesses' })}
            </Cta>
          </div>
        </div>
      </Panel>
    </Tape>
  );
}
