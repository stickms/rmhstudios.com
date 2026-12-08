/**
 * The journey's deals chapter (Journey.tsx), at /rmh-capital/deals, in its own design: the deep log axis. x is US
 * dollars on a log scale: every transaction sits at its announced amount, to scale.
 *
 * 1. The lead: the heading, one sentence on the scale and the four amounts as a row of links, each travelling to its
 *    ticket on the axis.
 * 2. The axis: one stretch per decade, every decade the same width (`--rc-dec`). Each carries its decade as a large
 *    figure, the minor log ticks along its foot, and whatever the site has published in that range: a transaction as
 *    a ticket on a staff planted at log10(amount), or a published figure as a quiet note. The five empty decades from
 *    $100 to $10 million are one axis break. Under the first stretch stand the coin columns (3D, one column per
 *    ticket, one coin per power of ten), and any two tickets can be compared: a bracket on the axis between them and
 *    one sentence saying how many times larger one is.
 * 3. The deal book, newest first. 4. The close: the journey's one call to contact us.
 *
 * The decade stretches carry no background of their own (the chapter is the deep ground), so a ticket or a bracket that
 * runs past its decade into the next one is never painted over.
 */
import { useState } from 'react';
import type { CSSProperties, FocusEvent, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { getBusiness } from '../content/businesses';
import { DEAL_AMOUNT_USD, usdInWords } from '../content/amounts';
import { DEAL_IDS, getDeal } from '../content/deals';
import type { Deal } from '../content/deals';
import { Glass } from '../glass/Glass';
import { Ink } from '../ink/Ink';
import { CoinColumns } from '../scene/coins/CoinColumns';
import { Chapter } from '../tape/Chapter';
import { Break } from '../tape/Break';
import { Panel } from '../tape/Panel';
import { CapLink } from '../ui/CapLink';
import { Column, Columns } from '../ui/Columns';
import { Cta } from '../ui/Cta';
import { Figure } from '../ui/Figure';
import { DECADES } from '../ui/magnitude';
import { Ticket } from '../ui/Ticket';
import { AXIS_DECADES, BREAK_FROM, BREAK_TO, axisFraction } from './deals/axis';
import { useCompare } from './deals/compare';
import { ratioOf, ratioWords } from './deals/ratio';

/** The minor ticks inside a decade, at log10(2) ... log10(9). */
const MINOR = [2, 3, 4, 5, 6, 7, 8, 9].map((m) => Math.log10(m));

/** How close (in decades) the marker must be to a deal's staff for the rail to print that deal's own amount. */
const SNAP = 0.006;

/** A position along a decade stretch: `--f` decades from the stretch's tick. */
const at = (f: number) => ({ '--f': Math.round(f * 10000) / 10000 }) as CSSProperties;

/** A fraction of the whole track, for the coin columns and the bracket. */
const frac = (x: number) => Math.round(axisFraction(x) * 100000) / 100000;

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

  // The deal under the reader's pointer or focus, and the two chosen for comparison.
  const [active, setActive] = useState<string | null>(null);
  const { picked, pair, toggle } = useCompare();
  // The compare line names each deal as its ticket and the deal book do.
  const names: Record<string, string> = Object.fromEntries(book.map((d) => [d.id, d.tomb.parties]));

  // Published figures that fall on the axis, each taken from the record it belongs to.
  const rmhs = book.find((d) => d.id === 'rmh-studios')!;
  const nv = book.find((d) => d.id === 'nvidiamd')!;
  const markets = getBusiness(t, 'markets');
  const capAtPricing = rmhs.figures[1]!; // $5 billion, RMH Studios' market capitalization at pricing
  const combined = nv.figures[1]!; // $6.4 trillion, the combined company's equity value
  const clients = markets.figures[1]!; // $1–20 billion, the managers Markets was built for

  const columns = [
    ...bySize.map((d) => ({ id: d.id, amount: DEAL_AMOUNT_USD[d.id], at: frac(Math.log10(DEAL_AMOUNT_USD[d.id])) })),
    { id: 'combined', amount: 6.4e12, at: frac(Math.log10(6.4e12)), ghost: true },
  ];

  /** The compare line: what to do, then what the two chosen come to. */
  const status = (() => {
    if (pair) {
      const [a, b] = pair;
      const r = ratioOf(DEAL_AMOUNT_USD[a as keyof typeof DEAL_AMOUNT_USD], DEAL_AMOUNT_USD[b as keyof typeof DEAL_AMOUNT_USD]);
      const big = r.larger === -1 ? b : a;
      const small = r.larger === -1 ? a : b;
      if (r.larger === 0)
        return t('ax-deals-ratio-same', {
          defaultValue: '{{a}} and {{b}} are about the same size.',
          a: names[a],
          b: names[b],
        });
      return t('ax-deals-ratio-came', {
        defaultValue: '{{big}} came to {{ratio}} times the size of {{small}}.',
        big: names[big!],
        small: names[small!],
        ratio: ratioWords(t, r.ratio, i18n.language),
      });
    }
    if (picked.length === 1)
      return t('ax-deals-compare-one', {
        defaultValue: 'Choose one more transaction to compare with {{name}}.',
        name: names[picked[0]!],
      });
    return '';
  })();

  /** What lives in each decade (by its floor): tickets and notes. */
  const inDecade = (d: number) => bySize.filter((deal) => Math.floor(logOf(deal)) === d);

  /** One decade stretch: its figure and its minor ticks. */
  const decadeMarks = (from: number) => [
    // The labels repeat every decade, so no place on the axis keeps them all whole: they are not reading blocks (the
    // tape keeps the tickets and notes whole), and a label the screen's edge would cut is hidden (styles/deals.css).
    <span key={`n${from}`} className="rc-deals-decade-n" aria-hidden="true">
      <Figure {...moneyParts(10 ** from)} magnitude={from / DECADES} size="small" />
    </span>,
    ...MINOR.map((m) => (
      <span key={`m${from}-${m}`} className="rc-deals-minor" data-mid={m === MINOR[3] ? '' : undefined} style={at(m)} aria-hidden="true" />
    )),
  ];

  const leave = (e: FocusEvent<HTMLElement>) => {
    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setActive(null);
  };

  /** A transaction: a staff planted at its amount, the ticket flying from its top like a flag, and the compare chip.
   *  The staff carries the deal's id (not the focusable ticket), so `#<deal>` lands the staff on the marker. */
  const pin = (deal: Deal, decade: number) => {
    const on = picked.includes(deal.id);
    return (
      <div key={deal.id} id={deal.id} className="rc-deals-pin" style={at(logOf(deal) - decade)}>
        <div
          className="rc-deals-slip"
          onPointerEnter={() => setActive(deal.id)}
          onPointerLeave={() => setActive(null)}
          onFocus={() => setActive(deal.id)}
          onBlur={leave}
        >
          <Ticket deal={deal} heading="h3" className="rc-deals-ticket" />
          <Glass
            as="button"
            variant="chip"
            className="rc-deals-compare"
            aria-pressed={on}
            aria-label={t('ax-deals-compare-label', { defaultValue: 'Compare {{name}}', name: names[deal.id] })}
            onClick={() => toggle(deal.id)}
          >
            {t('ax-deals-compare', { defaultValue: 'Compare' })}
          </Glass>
        </div>
      </div>
    );
  };

  /** The decade stretch at `from`, one decade wide. The first one also holds the coin columns and the compare rig. A
   *  stretch is a stop only where a transaction stands: a note or the coins are read at the stop of the ticket beside
   *  them, and a stop of its own would rest a few px from that one (or, on the last, with the deal book half shown). */
  const decadePanel = (from: number, children?: ReactNode, extra?: ReactNode) => (
    <Panel
      key={from}
      as="div"
      tone="deep"
      className="rc-deals-decade"
      x={from}
      tick={money(10 ** from)}
      stop={inDecade(from).length > 0}
    >
      {extra}
      {decadeMarks(from)}
      {inDecade(from).map((deal) => pin(deal, from))}
      {children}
    </Panel>
  );

  const rig = (
    <>
      <CoinColumns
        className="rc-deals-coins"
        style={{ insetInlineStart: 'var(--rc-pad)', inlineSize: `calc(${AXIS_DECADES} * var(--rc-dec))` }}
        columns={columns}
        active={active}
        compared={pair}
      />
      <div className="rc-deals-rig" style={{ inlineSize: `calc(${AXIS_DECADES} * var(--rc-dec))` }}>
        {pair ? (
          <span
            key={pair.join()}
            className="rc-deals-bracket-cmp"
            aria-hidden="true"
            style={
              {
                '--a': Math.min(...pair.map((id) => frac(Math.log10(DEAL_AMOUNT_USD[id as keyof typeof DEAL_AMOUNT_USD])))),
                '--b': Math.max(...pair.map((id) => frac(Math.log10(DEAL_AMOUNT_USD[id as keyof typeof DEAL_AMOUNT_USD])))),
              } as CSSProperties
            }
          />
        ) : null}
        <p className={`${pair ? 'rc-t-body' : 'rc-t-small'} rc-deals-status`} role="status" aria-live="polite" aria-atomic="true" data-pair={pair ? '' : undefined}>
          {status}
        </p>
      </div>
    </>
  );

  const decades: ReactNode[] = [];
  for (let d = 0; d < DECADES; d += 1) {
    if (d >= BREAK_FROM && d < BREAK_TO) {
      if (d === BREAK_FROM)
        decades.push(
          <Break
            key="break"
            tone="deep"
            className="rc-deals-break"
            from={BREAK_FROM}
            to={BREAK_TO}
            label={t('ax-deals-break', {
              defaultValue: 'No transactions from {{from}} to {{to}}',
              from: money(10 ** BREAK_FROM),
              to: money(10 ** BREAK_TO),
            })}
          />,
        );
      continue;
    }
    if (d === 0) decades.push(decadePanel(0, undefined, rig));
    else if (d === 9)
      decades.push(
        decadePanel(
          9,
          <>
            <div className="rc-deals-note" style={at(Math.log10(5e9) - 9)}>
              <span className="rc-t-axis rc-deals-note-who">{rmhs.tomb.parties}</span>
              <Figure value={capAtPricing.value} unit={capAtPricing.unit} label={capAtPricing.label} amount={5e9} size="small" />
            </div>
            <div className="rc-deals-range" style={{ ...at(0), '--w': Math.log10(20e9) - 9 } as CSSProperties}>
              <span className="rc-t-axis rc-deals-note-who">{markets.alias ?? markets.name}</span>
              <Figure value={clients.value} unit={clients.unit} label={clients.label} amount={1e10} size="small" />
              <span className="rc-deals-range-line" aria-hidden="true" />
            </div>
          </>,
        ),
      );
    else if (d === 12)
      decades.push(
        decadePanel(
          12,
          <div className="rc-deals-note" style={at(Math.log10(6.4e12) - 12)}>
            <span className="rc-t-axis rc-deals-note-who">{nv.tomb.parties}</span>
            <Figure value={combined.value} unit={combined.unit} label={combined.label} amount={6.4e12} size="small" />
          </div>,
        ),
      );
    else decades.push(decadePanel(d));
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
          <Ink as="h2" id="rc-deals-title" tone="deep" className="rc-t-display rc-deals-h1">
            {t('deals-title', { defaultValue: 'Transactions' })}
          </Ink>
          <p className="rc-t-title rc-deals-lede">
            {t('ax-deals-scale', {
              defaultValue:
                'Every transaction sits at its announced amount, on a logarithmic scale: each step to the right is ten times the one before.',
            })}
          </p>
        </div>
        <Columns as="ol" className="rc-deals-jump" label={t('ax-deals-jump-label', { defaultValue: 'Go to a transaction on the axis' })}>
          {bySize.map((d) => (
            <Column as="li" size="narrow" key={d.id}>
              <a href={`#${d.id}`} className="rc-deals-jump-link">
                <Figure value={d.tomb.amount.value} unit={d.tomb.amount.unit} amount={DEAL_AMOUNT_USD[d.id]} size="large" />
                <span className="rc-t-small rc-deals-jump-who">{d.tomb.parties}</span>
              </a>
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 2. The axis, $1 to $10 trillion */}
      {decades}
      <Panel as="div" tone="deep" className="rc-deals-decade rc-deals-end" x={DECADES} tick={money(10 ** DECADES)} stop={false}>
        <span className="rc-deals-decade-n rc-deals-decade-n--end" aria-hidden="true">
          <Figure {...moneyParts(10 ** DECADES)} magnitude={1} size="small" />
        </span>
      </Panel>

      {/* 3. The deal book */}
      <Panel tone="deep" size="screen" rest="edge" className="rc-deals-book" labelledBy="rc-deals-book-title" tick={t('ax-deals-tick-book', { defaultValue: 'The deal book' })}>
        <Ink as="h2" id="rc-deals-book-title" tone="deep" className="rc-t-display rc-deals-book-h">
          {t('ax-deals-book-title', { defaultValue: 'The deal book' })}
        </Ink>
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
                <td className="rc-t-axis rc-deals-when">
                  <time dateTime={d.iso}>{d.tomb.date}</time>
                </td>
                <th scope="row" className="rc-t-head">
                  <CapLink to={`/rmh-capital/deals/${d.id}`} className="rc-deals-book-link">
                    {d.tomb.parties}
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
      </Panel>

      {/* 4. The close: the journey's one call to contact us */}
      <Panel
        tone="deep"
        size="screen"
        className="rc-deals-close"
        label={t('ax-deals-close-label', { defaultValue: 'Discuss a transaction' })}
        tick={t('ax-deals-tick-close', { defaultValue: 'Contact us' })}
      >
        <p className="rc-t-display rc-deals-close-line">
          {t('ax-deals-close-line', {
            defaultValue: 'Tell us what you are working on and we will put the right business on the call.',
          })}
        </p>
        <div className="rc-deals-close-foot rc-end">
          <Cta to="/rmh-capital/contact" search={{ type: 'Investment Banking' }} hero>
            {t('deals-cta', { defaultValue: 'Discuss a transaction' })}
          </Cta>
        </div>
      </Panel>
    </Chapter>
  );
}
