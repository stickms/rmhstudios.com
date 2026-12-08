/**
 * The journey's deals chapter (Journey.tsx; was DealsPage.tsx), at /rmh-capital/deals, in its own design: the deep
 * log axis. x is US dollars on a log scale: every transaction sits at its announced amount, to scale.
 *
 * 1. The lead: the heading, the lede and the four transactions as a row of links, each figure as wide as its order
 *    of magnitude, each one jumping to its place on the axis.
 * 2. The axis itself: one stretch per decade, $1 to $10 trillion, every decade the same width (`--rc-dec`). Each
 *    stretch carries its decade as a large figure (wider the further right), the minor log ticks along its foot, and
 *    whatever the site has published in that range: a transaction as a ticket on a staff planted at log10(amount),
 *    or a published figure as a quiet note. Under the marker, the rail reads the dollar value; a deal's staff under
 *    the marker reads that deal's amount. The empty decades from $100 to $10 million are one stretch, five decades
 *    long, and one line rides along it at the marker: "No transactions in this range."
 * 3. The deal book as a real table, newest first. 4. The close, with the satire notice.
 *
 * The decade stretches carry no background of their own (the chapter is the deep ground), so a ticket or a bracket that
 * runs past its decade into the next one is never painted over.
 */
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { getBusiness } from '../content/businesses';
import { DEAL_AMOUNT_USD, usdInWords } from '../content/amounts';
import { DEAL_IDS, getDeal } from '../content/deals';
import type { Deal } from '../content/deals';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { CapLink } from '../ui/CapLink';
import { Column, Columns } from '../ui/Columns';
import { Cta } from '../ui/Cta';
import { Figure } from '../ui/Figure';
import { DECADES } from '../ui/magnitude';
import { SatireNotice } from '../ui/SatireNotice';
import { Ticket } from '../ui/Ticket';

/** The decades the empty stretch covers: $100 up to $10 million, where the next transaction sits. */
const VOID_FROM = 2;
const VOID_TO = 7;

/** The minor ticks inside a decade, at log10(2) ... log10(9). */
const MINOR = [2, 3, 4, 5, 6, 7, 8, 9].map((m) => Math.log10(m));

/** How close (in decades) the marker must be to a deal's staff for the rail to print that deal's own amount. */
const SNAP = 0.006;

/** A position along a decade stretch: `--f` decades from the stretch's tick. */
const at = (f: number) => ({ '--f': Math.round(f * 10000) / 10000 }) as CSSProperties;

export function DealsChapter() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const money = (v: number) => usdInWords(t, v, i18n.language);
  /** The same text split for a figure: the number with its dollar sign, then the unit word if there is one. */
  const moneyParts = (v: number) => {
    const [value = '', ...rest] = money(v).split(' ');
    return { value, unit: rest.join(' ') || undefined };
  };

  // The deal book's order (newest first) and the axis's order (smallest first).
  const book = DEAL_IDS.map((id) => getDeal(t, id));
  const bySize = [...book].sort((a, b) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[b.id]);
  const logOf = (d: Deal) => Math.log10(DEAL_AMOUNT_USD[d.id]);
  const amountText = (d: Deal) => (d.tomb.amount.unit ? `${d.tomb.amount.value} ${d.tomb.amount.unit}` : d.tomb.amount.value);

  const readout = (x: number) => {
    for (const d of bySize) if (Math.abs(x - logOf(d)) < SNAP) return amountText(d);
    return money(10 ** x);
  };

  // Published figures that fall on the axis, each taken from the record it belongs to.
  const rmhs = book.find((d) => d.id === 'rmh-studios')!;
  const nv = book.find((d) => d.id === 'nvidiamd')!;
  const markets = getBusiness(t, 'markets');
  const capAtPricing = rmhs.figures[1]!; // $5 billion, RMH Studios' market capitalization at pricing
  const combined = nv.figures[1]!; // $6.4 trillion, the combined company's equity value
  const clients = markets.figures[1]!; // $1–20 billion, the managers Markets was built for

  /** What lives in each decade (by its floor): tickets and notes. */
  const inDecade = (d: number) => bySize.filter((deal) => Math.floor(logOf(deal)) === d);

  /** One decade stretch: its figure, its minor ticks, its inner decade ticks (for the long empty stretch). */
  const decadeMarks = (from: number, span: number) => {
    const out: ReactNode[] = [];
    for (let k = 0; k < span; k += 1) {
      const d = from + k;
      out.push(
        <span key={`n${d}`} className="rc-deals-decade-n" style={at(k)} aria-hidden="true">
          <Figure {...moneyParts(10 ** d)} magnitude={d / DECADES} size="small" />
        </span>,
      );
      if (k > 0)
        out.push(
          <span key={`t${d}`} className="rc-tick rc-t-axis rc-deals-subtick" style={at(k)} aria-hidden="true">
            {money(10 ** d)}
          </span>,
        );
      for (const m of MINOR)
        out.push(<span key={`m${d}-${m}`} className="rc-deals-minor" data-mid={m === MINOR[3] ? '' : undefined} style={at(k + m)} aria-hidden="true" />);
    }
    return out;
  };

  /** A transaction: a staff planted at its amount, the ticket flying from it. Lanes alternate so neighbours clear.
   *  The staff carries the deal's id (not the focusable ticket), so `#<deal>` lands the staff on the marker. */
  const pin = (deal: Deal, decade: number) => {
    const lane = bySize.indexOf(deal) % 2 === 0 ? 'up' : 'down';
    return (
      <div key={deal.id} id={deal.id} className="rc-deals-pin" data-lane={lane} style={at(logOf(deal) - decade)}>
        <Ticket deal={deal} heading="h2" className="rc-deals-ticket" />
      </div>
    );
  };

  const decadePanel = (from: number, span: number, children?: ReactNode) => (
    <Panel
      key={from}
      as="div"
      tone="deep"
      className={`rc-deals-decade${span > 1 ? ' rc-deals-void' : ''}`}
      style={{ '--span': span } as CSSProperties}
      x={from}
      tick={money(10 ** from)}
    >
      {decadeMarks(from, span)}
      {inDecade(from).map((deal) => pin(deal, from))}
      {children}
    </Panel>
  );

  const decades: ReactNode[] = [];
  for (let d = 0; d < DECADES; d += 1) {
    if (d > VOID_FROM && d < VOID_TO) continue;
    if (d === 0)
      decades.push(
        decadePanel(
          0,
          1,
          <p className="rc-t-body rc-deals-origin">
            {t('ax-deals-axis-line', {
              defaultValue:
                'Each transaction sits at its announced amount. The scale is logarithmic: every step to the right is ten times the one before.',
            })}
          </p>,
        ),
      );
    else if (d === VOID_FROM)
      decades.push(
        decadePanel(
          VOID_FROM,
          VOID_TO - VOID_FROM,
          <div className="rc-deals-void-line">
            <p className="rc-t-title">{t('ax-deals-void', { defaultValue: 'No transactions in this range.' })}</p>
            <p className="rc-t-axis rc-deals-void-span">
              {t('ax-deals-void-span', {
                defaultValue: '{{from}} to {{to}}',
                from: money(10 ** VOID_FROM),
                to: money(10 ** VOID_TO),
              })}
            </p>
          </div>,
        ),
      );
    else if (d === 9)
      decades.push(
        decadePanel(
          9,
          1,
          <>
            <div className="rc-deals-note" style={at(Math.log10(5e9) - 9)}>
              <span className="rc-t-axis rc-deals-note-who">{rmhs.tomb.parties}</span>
              <Figure value={capAtPricing.value} unit={capAtPricing.unit} label={capAtPricing.label} amount={5e9} size="small" />
            </div>
            <div className="rc-deals-bracket" style={{ ...at(0), '--w': Math.log10(20e9) - 9 } as CSSProperties}>
              <span className="rc-t-axis rc-deals-note-who">{markets.alias ?? markets.name}</span>
              <Figure value={clients.value} unit={clients.unit} label={clients.label} amount={1e10} size="small" />
              <span className="rc-deals-bracket-line" aria-hidden="true" />
            </div>
          </>,
        ),
      );
    else if (d === 12)
      decades.push(
        decadePanel(
          12,
          1,
          <div className="rc-deals-note" style={at(Math.log10(6.4e12) - 12)}>
            <span className="rc-t-axis rc-deals-note-who">{nv.tomb.parties}</span>
            <Figure value={combined.value} unit={combined.unit} label={combined.label} amount={6.4e12} size="small" />
          </div>,
        ),
      );
    else decades.push(decadePanel(d, 1));
  }

  return (
    <Chapter
      id="deals"
      path="/rmh-capital/deals"
      label={t('nav-deals', { defaultValue: 'Deals' })}
      axis={{ label: axes.deals, readout }}
      tone="deep"
      className="rc-deals"
    >
      {/* 1. The lead */}
      <Panel
        size="lead"
        tone="deep"
        className="rc-deals-lead"
        labelledBy="rc-deals-title"
        tick={t('ax-deals-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-deals-lead-text">
          <h2 id="rc-deals-title" className="rc-t-display rc-deals-h1">
            {t('deals-title', { defaultValue: 'Transactions' })}
          </h2>
          <p className="rc-t-body rc-deals-lede">
            {t('deals-lede', {
              defaultValue:
                'The transactions RMH Capital has announced, and the part each of its businesses played in them.',
            })}
          </p>
        </div>
        <Columns as="ol" className="rc-deals-jump rc-end" label={t('ax-deals-jump-label', { defaultValue: 'Go to a transaction on the axis' })}>
          {bySize.map((d) => (
            <Column as="li" size="narrow" key={d.id}>
              <a href={`#${d.id}`} className="rc-deals-jump-link">
                <Figure value={d.tomb.amount.value} unit={d.tomb.amount.unit} amount={DEAL_AMOUNT_USD[d.id]} size="medium" />
                <span className="rc-t-small rc-deals-jump-who">{d.tomb.parties}</span>
              </a>
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 2. The axis, $1 to $10 trillion */}
      {decades}
      <Panel as="div" tone="deep" className="rc-deals-decade rc-deals-end" x={DECADES} tick={money(10 ** DECADES)}>
        <span className="rc-deals-decade-n rc-deals-decade-n--end" style={at(0)} aria-hidden="true">
          <Figure {...moneyParts(10 ** DECADES)} magnitude={1} size="small" />
        </span>
      </Panel>

      {/* 3. The deal book */}
      <Panel
        tone="deep"
        className="rc-deals-book"
        labelledBy="rc-deals-book-title"
        tick={t('ax-deals-tick-book', { defaultValue: 'The deal book' })}
      >
        <div className="rc-deals-book-row">
          <div className="rc-deals-book-intro">
            <h2 id="rc-deals-book-title" className="rc-t-title">
              {t('hb-deals-book-title', { defaultValue: 'The deal book.' })}
            </h2>
            <p className="rc-t-body rc-deals-book-lede">
              {t('hb-deals-book-lede', {
                defaultValue:
                  'Every announced transaction, the business that acted and the part it played. Newest first.',
              })}
            </p>
          </div>
          <table className="rc-deals-table" aria-labelledby="rc-deals-book-title">
            <thead>
              <tr className="rc-t-axis">
                <th scope="col">{t('hb-deals-col-date', { defaultValue: 'Announced' })}</th>
                <th scope="col">{t('hb-deals-col-parties', { defaultValue: 'Transaction' })}</th>
                <th scope="col" className="rc-deals-num">
                  {t('hb-deals-col-amount', { defaultValue: 'Amount' })}
                </th>
                <th scope="col">{t('hb-deals-col-role', { defaultValue: 'Our role' })}</th>
              </tr>
            </thead>
            <tbody>
              {book.map((d) => (
                <tr key={d.id}>
                  <td className="rc-t-axis rc-deals-when">{d.tomb.date}</td>
                  <th scope="row" className="rc-t-head">
                    <CapLink to={`/rmh-capital/deals/${d.id}`} className="rc-deals-book-link">
                      {d.heading}
                    </CapLink>
                  </th>
                  <td className="rc-deals-num">
                    <Figure value={d.tomb.amount.value} unit={d.tomb.amount.unit} amount={DEAL_AMOUNT_USD[d.id]} size="small" />
                  </td>
                  <td className="rc-t-small rc-deals-role">
                    {d.tomb.firm}, {d.tomb.role}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Panel>

      {/* 4. The close */}
      <Panel tone="deep" className="rc-deals-close" labelledBy="rc-deals-close-title">
        <h2 id="rc-deals-close-title" className="rc-t-display rc-deals-close-title">
          {t('hb-deals-close', { defaultValue: 'Every transaction starts as a conversation.' })}
        </h2>
        <div className="rc-deals-close-foot rc-end">
          <Cta to="/rmh-capital/contact" search={{ type: 'Investment Banking' }}>
            {t('deals-cta', { defaultValue: 'Discuss a transaction' })}
          </Cta>
          <SatireNotice />
        </div>
      </Panel>
    </Chapter>
  );
}
