/**
 * RMH Capital, one business (`/rmh-capital/businesses/$id`). Three stretches, then the end panel:
 *
 * 1. The lead: the name in ink (it must never be cut: it sets itself by the width of its own column), the house
 *    brand, one line on what the business is, its picture, and its three figures along the foot, each money figure
 *    with a `<ScaleNote>` under it.
 * 2. "How it works": one column stack. The aside holds the rules the business runs by; the items are its
 *    capabilities, one line each, and the leader's quotation.
 * 3. "Around this business": where it hands a client on, the transactions it worked on (slips), and the businesses
 *    before and after it on the company arc, each link in its own column.
 *
 * The page has no scene of its own: its one drawing is the figures' scale strips, whose dots run out to their
 * amounts when the page opens (CSS only, styles/business.css), and the stack's lines that draw on as each item
 * arrives.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { getDeal } from './content/deals';
import type { DealId } from './content/deals';
import type { CapT } from './content/t';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Figure } from './ui/Figure';
import { Plate } from './ui/Plate';
import type { PlateName } from './ui/plates';
import { Quote } from './ui/Quote';
import { Ticket } from './ui/Ticket';

/** The order a company usually meets the businesses: first cheque to last sale. Identical to the businesses chapter. */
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

/** What each business's picture shows (public/rmh-capital/plates/CREDITS.md). */
function plateAlt(t: CapT, id: BusinessId): string {
  switch (id) {
    case 'venture-capital':
      return t('ax-businesses-plate-venture-capital', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Investors and founders around a table in a glass meeting room while one founder presents a chart on a screen.',
      });
    case 'corporate-banking':
      return t('ax-businesses-plate-corporate-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers in suits meeting clients at desks and talking in small groups in an open office with glass partitions.',
      });
    case 'investment-banking':
      return t('ax-businesses-plate-investment-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers and lawyers around a boardroom table covered in papers, two of them shaking hands across it, with a city skyline behind the glass.',
      });
    case 'markets':
      return t('ax-businesses-plate-markets', {
        ns: 'c-rmh-capital',
        defaultValue:
          'A crowded trading floor: traders at rows of screens, several on the phone, two standing with their arms raised.',
      });
    case 'management-consulting':
      return t('ax-businesses-plate-management-consulting', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Four consultants standing at a whiteboard of charts, one pointing, with colleagues at laptops behind them.',
      });
    case 'private-equity':
      return t('ax-businesses-plate-private-equity', {
        ns: 'c-rmh-capital',
        defaultValue: 'Four investors in suits and hard hats walking through a factory with the plant manager.',
      });
  }
}

/**
 * A figure's size in US dollars when it is a sum of money ("$225 million", "$1–20 billion": its larger number), so
 * its width follows its magnitude and a scale strip can sit under it. Counts and ratios return undefined.
 */
function dollars(value: string, unit: string | undefined, billion: string, million: string): number | undefined {
  if (!value.startsWith('$')) return undefined;
  const nums = value.match(/\d[\d,]*(?:\.\d+)?/g);
  if (!nums) return undefined;
  const n = Number(nums[nums.length - 1]!.replace(/,/g, ''));
  if (unit === billion) return n * 1e9;
  if (unit === million) return n * 1e6;
  return n;
}

/** The size of a figure that is not money: a count or a ratio, placed by its own number where there is one. */
function count(value: string): number | undefined {
  if (/\bin\b|\/|%|\+|–/.test(value)) return undefined;
  const n = Number(value.replace(/,/g, ''));
  return Number.isFinite(n) ? n : undefined;
}

export function BusinessPage({ id }: { id: BusinessId }) {
  const { t } = useTranslation('c-rmh-capital');
  const b = getBusiness(t, id);
  const stages = STAGES.map((s) => getBusiness(t, s));
  const i = STAGES.indexOf(id);
  const prev = stages[(i + stages.length - 1) % stages.length]!;
  const next = stages[(i + 1) % stages.length]!;
  const deals = DEALS_OF[id].map((d) => getDeal(t, d)).sort((a, c) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[c.id]);
  const billion = t('tomb-unit-billion', { defaultValue: 'billion' });
  const million = t('tomb-unit-million', { defaultValue: 'million' });
  const howName = t('ax-business-how-title', { defaultValue: 'How it works' });
  // A sum that is also one of this page's transactions is said once, on its ticket.
  const figures = b.figures.filter((f) => {
    const usd = dollars(f.value, f.unit, billion, million);
    return usd === undefined || !deals.some((d) => DEAL_AMOUNT_USD[d.id] === usd);
  });
  const aroundName = t('ax-business-around-title', { defaultValue: 'Around this business' });

  return (
    <Tape axis={{ label: b.name }} className="rc-biz">
      {/* 1. The lead */}
      <Panel
        size="lead"
        className="rc-biz-lead"
        labelledBy="rc-biz-title"
        tick={t('ax-business-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-biz-id">
          <Ink
            as="h1"
            id="rc-biz-title"
            className="rc-t-display rc-biz-h1"
            style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
          >
            {b.name}
          </Ink>
          {b.alias ? <p className="rc-t-title rc-biz-alias">{b.alias}</p> : null}
          <p className="rc-biz-short">{b.short}</p>
        </div>
        <div className="rc-biz-pic">
          <Plate
            name={`gen-${b.id}` as PlateName}
            alt={plateAlt(t, b.id)}
            loading="eager"
            sizes="(min-width: 820px) 46vw, 92vw"
          />
        </div>
        <ul
          className="rc-biz-figs"
          aria-label={t('ax-business-figures-label', { defaultValue: 'Figures' })}
          style={{ '--rc-figs': figures.length } as CSSProperties}
        >
          {figures.map((f) => {
            const usd = dollars(f.value, f.unit, billion, million);
            return (
              <li key={f.label}>
                <Figure
                  size="large"
                  value={f.value}
                  unit={f.unit}
                  label={f.label}
                  amount={usd ?? count(f.value)}
                  scale={usd !== undefined}
                />
              </li>
            );
          })}
        </ul>
      </Panel>

      {/* 2. How it works: the rules in the aside, the capabilities in the column */}
      <Stack
        id="rc-biz-how"
        className="rc-biz-how"
        labelledBy="rc-biz-how-title"
        tick={howName}
        aside={
          <>
            <Ink as="h2" id="rc-biz-how-title" className="rc-t-display">
              {howName}
            </Ink>
            <div className="rc-biz-rules">
              {b.body.map((p, k) => (
                <p key={k}>{p}</p>
              ))}
            </div>
          </>
        }
      >
        {b.capabilities.map((c, k) => (
          <StackItem
            key={c.name}
            id={`rc-biz-cap-${k}`}
            tick={c.name}
            labelledBy={`rc-biz-cap-${k}-h`}
            className="rc-biz-cap"
          >
            <h3 id={`rc-biz-cap-${k}-h`} className="rc-t-title">
              {c.name}
            </h3>
            <p className="rc-biz-cap-line">{c.line}</p>
          </StackItem>
        ))}
        <StackItem id="rc-biz-leader" tick={b.leader.name} className="rc-biz-cap rc-biz-leader">
          <Quote size="medium" text={b.leader.quote} by={b.leader.name} role={b.leader.title} />
        </StackItem>
      </Stack>

      {/* 3. Around this business */}
      <Panel
        size="screen"
        className={`rc-biz-around rc-biz-around--n${deals.length}`}
        labelledBy="rc-biz-around-title"
        tick={aroundName}
      >
        <h2 id="rc-biz-around-title" className="rc-t-display rc-biz-around-title">
          {aroundName}
        </h2>
        <section className="rc-biz-hand" aria-labelledby="rc-biz-hand-h">
          <h3 id="rc-biz-hand-h" className="rc-t-head">
            {t('ax-business-hand-title', { defaultValue: 'Hand-offs' })}
          </h3>
          <ul>
            {b.handoffs.map((h) => (
              <li key={h}>{h}</li>
            ))}
          </ul>
        </section>
        {deals.length > 0 ? (
          <section className="rc-biz-deals" aria-labelledby="rc-biz-deals-h">
            <h3 id="rc-biz-deals-h" className="rc-t-head">
              {t('ax-business-deals-heading', { defaultValue: 'Transactions' })}
            </h3>
            <ul>
              {deals.map((d) => (
                <li key={d.id}>
                  <Ticket deal={d} heading="h4" />
                </li>
              ))}
            </ul>
          </section>
        ) : null}
        <nav className="rc-biz-neigh" aria-label={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}>
          <CapLink to={`/rmh-capital/businesses/${prev.id}`} className="rc-biz-neighbour" rel="prev">
            <span className="rc-t-axis rc-biz-neighbour-k">{t('hb-bp-prev', { defaultValue: 'Previous' })}</span>
            <span className="rc-t-title rc-biz-neighbour-name">{prev.name}</span>
          </CapLink>
          <CapLink to={`/rmh-capital/businesses/${next.id}`} className="rc-biz-neighbour" rel="next">
            <span className="rc-t-axis rc-biz-neighbour-k">{t('hb-bp-next', { defaultValue: 'Next' })}</span>
            <span className="rc-t-title rc-biz-neighbour-name">{next.name}</span>
          </CapLink>
        </nav>
      </Panel>
    </Tape>
  );
}
