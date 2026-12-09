/**
 * The journey's Transactions chapter (Journey.tsx), at /rmh-capital/deals, in its own design: the deep log axis. x is
 * US dollars on a log scale: every transaction sits at its announced amount, to scale.
 *
 * 1. The lead: "Notable transactions" at page-title size and the three amounts of NOTABLE, largest first (the largest
 *    on its own line, the other two in a row under it), each a link travelling to its ticket on the axis. No axis
 *    shows on it. The chapter's own name, in the top bar and the capsule, stays "Transactions".
 * 2. The axis: one stretch per decade, every decade the same width (`--rc-dec`). Each carries its decade as a small
 *    axis label just above the line at its tick, the minor log ticks along it, and whatever the site has published in
 *    that range: a transaction as a ticket on a short staff planted at log10(amount), or a published figure of that
 *    transaction (the combined equity value) as a quiet note that hangs off its staff. The
 *    five empty decades from $100 to $10 million are one short axis break (--rc-brk), short enough that the four
 *    smaller tickets stand whole on one desktop screen; the first stretch starts at the smallest transaction's own
 *    place. The chart carries its amounts and nothing else: no scale note, no reading instruction.
 *    On a desktop the stops are the overview, the four smaller tickets together (read as "$50 to $300 million"), the
 *    largest ticket (its amount) and the book; on a phone each ticket is a stop and
 *    its client is the readout. A ticket and its staff show only once the ticket is wholly on the screen, so the first
 *    stop never shows the next ticket cut at its edge (styles/deals.css). Every flag carries the same four things, in
 *    this order: the name, the amount, what it was, and the RMH business with its role. The date and the way in stay in
 *    the DOM (the link's description) and are not shown on the axis (styles/deals.css).
 * 3. All transactions, largest first: each row's rule runs to its amount, so the book is a ranking.
 *
 * The decade stretches carry no background of their own (the chapter is the deep ground), so a ticket that runs past
 * its decade into the next one is never painted over.
 */
import { useEffect, useRef, useSyncExternalStore } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { DEAL_AMOUNT_USD, usdInWords } from '../content/amounts';
import { DEAL_IDS, getDeal } from '../content/deals';
import type { Deal } from '../content/deals';
import { Ink } from '../ink/Ink';
import { Chapter } from '../tape/Chapter';
import { Break } from '../tape/Break';
import { Panel } from '../tape/Panel';
import { CapLink } from '../ui/CapLink';
import { Column, Columns } from '../ui/Columns';
import { Figure } from '../ui/Figure';
import { DECADES } from '../ui/magnitude';
import { Ticket } from '../ui/Ticket';
import { BREAK_FROM, BREAK_TO, SEEN_AHEAD, SEEN_BEHIND, seenAt } from './deals/axis';
import { useLean } from './deals/useLean';

/** The minor ticks inside a decade, at log10(2) ... log10(9). */
const MINOR = [2, 3, 4, 5, 6, 7, 8, 9].map((m) => Math.log10(m));

/** The axis runs from the decade of the smallest transaction ($10 to $100), and its first stretch starts at that
 *  transaction's own place: the empty part of the decade before it would only push the first ticket a screen away from
 *  the lead (a stop never goes more than 80% of a screen past what it skipped). */
const FIRST_DECADE = 1;

/** Under this width a stop shows one ticket, so its readout names one client. */
const PHONE = 820;

/** A desktop screen (820px and up) shows the four smaller tickets at once; a phone shows one. The server renders the
 *  desktop's. */
const DESKTOP = `(min-width: ${PHONE}px)`;
const subscribe = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(DESKTOP);
  q.addEventListener('change', cb);
  return () => q.removeEventListener('change', cb);
};
const isDesktop = () =>
  typeof window === 'undefined' || typeof window.matchMedia !== 'function' || window.matchMedia(DESKTOP).matches;
const always = () => true;

/** The transactions the first screen shows, largest first. A chosen list, not a rule (it is not "the three largest"):
 *  the other two are on the axis and in the book. */
const NOTABLE: readonly Deal['id'][] = ['nvidiamd', 'rmh-pmc', 'tibetan-buddhism'];

/** How many transactions (the smallest first) one desktop stop shows together. */
const TOGETHER = 4;

/** How far past the last of those (in decades) the rail still reads their range. The next ticket stands 3.5 decades
 *  past it, and its own stop must read its own amount. */
const GROUP_BEHIND = 0.5;

/** A position along a decade stretch: `--f` decades from the stretch's tick. */
const at = (f: number) => ({ '--f': Math.round(f * 10000) / 10000 }) as CSSProperties;

/** Where an amount stands on the chapter's own scale, 0 at $10 and 1 at $10 trillion (the axis runs twelve decades):
 *  the length of the run on its row's rule in the book. */
const placeOf = (usd: number) => Math.round(((Math.log10(usd) - 1) / 12) * 10000) / 10000;

export function DealsChapter() {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  // The flags lean with the tape's speed (journey/deals/useLean.ts writes `--rc-lean` on each slip). The chapter is
  // found from its own heading: `Chapter` does not hand out its element, and this effect is declared first so the
  // hook's effect finds it.
  const chapterRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    chapterRef.current = document.getElementById('rc-deals-title')?.closest<HTMLElement>('[data-rc-chapter]') ?? null;
  }, []);
  useLean(chapterRef);
  const desktop = useSyncExternalStore(subscribe, isDesktop, always);
  const money = (v: number) => usdInWords(t, v, i18n.language);
  /** The same text split for a figure: the number with its dollar sign, then the unit word if there is one. */
  const moneyParts = (v: number) => {
    const [value = '', ...rest] = money(v).split(' ');
    return { value, unit: rest.join(' ') || undefined };
  };

  /** The range of two amounts as the rail reads it: the unit is said once when both share it ("$225 to $300 million"). */
  const range = (lo: number, hi: number) => {
    const a = moneyParts(lo);
    const b = moneyParts(hi);
    return t('ax-deals-range-r5', {
      defaultValue: '{{a}} to {{b}}',
      a: a.unit && a.unit === b.unit ? a.value : money(lo),
      b: money(hi),
    });
  };

  // The axis's order (smallest first). The book and the lead read the other way, largest first.
  const book = DEAL_IDS.map((id) => getDeal(t, id));
  const bySize = [...book].sort((a, b) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[b.id]);
  const largestFirst = [...bySize].reverse();
  const notable = NOTABLE.map((id) => book.find((d) => d.id === id)!);
  const logOf = (d: Deal) => Math.log10(DEAL_AMOUNT_USD[d.id]);

  /** Two tickets whose staffs stand closer than this (in decades) would lie over each other, so the smaller one is set
   *  high on the screen and the larger low, each in its compact form (styles/deals.css). `gap` is the distance. */
  const CLOSE = 0.3;
  const tierOf = (deal: Deal): { tier: 'high' | 'low'; mate: Deal; gap: number } | undefined => {
    const i = bySize.indexOf(deal);
    const below = bySize[i - 1];
    const above = bySize[i + 1];
    if (above && logOf(above) - logOf(deal) < CLOSE) return { tier: 'high', mate: above, gap: logOf(above) - logOf(deal) };
    if (below && logOf(deal) - logOf(below) < CLOSE) return { tier: 'low', mate: below, gap: logOf(deal) - logOf(below) };
    return undefined;
  };

  /** The client a stop is about, as the rail names it. */
  const who = (d: Deal) =>
    d.id === 'tibetan-buddhism' ? t('ax-deals-who-bain-r4', { defaultValue: 'Bain Capital' }) : d.tomb.parties;

  /**
   * What the rail prints at place `x` on the axis. A phone's stop shows one ticket and names its client. A desktop
   * shows the four smaller tickets at one stop, which reads as the range of their amounts, and the largest on its
   * own, which reads as its amount. Between them, while the tape is moving across the break, it is the amount at that
   * place.
   */
  const readout = (x: number) => {
    const wide = typeof window === 'undefined' || window.innerWidth >= PHONE;
    const logs = Object.fromEntries(bySize.map((d) => [d.id, logOf(d)])) as Record<Deal['id'], number>;
    if (wide) {
      const group = bySize.slice(0, TOGETHER);
      const rest = bySize.slice(TOGETHER);
      const first = logOf(group[0]!);
      const last = logOf(group[group.length - 1]!);
      if (x >= first - SEEN_AHEAD && x <= last + GROUP_BEHIND && group.length > 1)
        return range(DEAL_AMOUNT_USD[group[0]!.id], DEAL_AMOUNT_USD[group[group.length - 1]!.id]);
      const near = rest.find((d) => logOf(d) - SEEN_AHEAD <= x && x <= logOf(d) + SEEN_BEHIND);
      if (near) return money(DEAL_AMOUNT_USD[near.id]);
      return money(10 ** x);
    }
    const seen = seenAt(x, logs, false).map((id) => bySize.find((d) => d.id === id)!);
    const first = seen[0];
    if (!first) return money(10 ** x);
    // Two close tickets share one phone screen, so the rail reads their range.
    const pair = tierOf(first);
    if (pair)
      return range(
        DEAL_AMOUNT_USD[(pair.tier === 'high' ? first : pair.mate).id],
        DEAL_AMOUNT_USD[(pair.tier === 'high' ? pair.mate : first).id],
      );
    return who(first);
  };

  // Published figures that fall on the axis, each taken from the record it belongs to.
  const nv = book.find((d) => d.id === 'nvidiamd')!;
  const combined = nv.figures.find((f) => f.value === '$6.4'); // the combined company's equity value

  /** What lives in each decade (by its floor): tickets and notes. */
  const inDecade = (d: number) => bySize.filter((deal) => Math.floor(logOf(deal)) === d);

  /** One decade stretch: its label at its tick and its minor ticks. The ticks are one ruler over the stretch's own
   *  box: it is what the tape watches, so they grow in a ripple along it the first time the stretch is seen. */
  const decadeMarks = (from: number, lead: number) => [
    // The labels repeat every decade, so no place on the axis keeps them all whole: they are not reading blocks (the
    // tape keeps the tickets and notes whole), and a label the screen's edge would cut is hidden (styles/deals.css).
    // The first stretch starts `lead` decades into its decade, so it has neither the decade's label nor its tick.
    ...(lead === 0
      ? [
          <span key={`n${from}`} className="rc-deals-decade-n" aria-hidden="true">
            <Figure {...moneyParts(10 ** from)} size="small" />
          </span>,
        ]
      : []),
    <span key={`r${from}`} className="rc-deals-ruler" data-rc-watch="edge" aria-hidden="true">
      {lead === 0 ? <span className="rc-deals-minor" data-major="" style={at(0)} /> : null}
      {MINOR.filter((m) => m >= lead - 1e-6).map((m) => (
        <span key={m} className="rc-deals-minor" data-mid={m === MINOR[3] ? '' : undefined} style={at(m - lead)} />
      ))}
    </span>,
  ];

  /** A published figure rides on the staff of the transaction nearest to it on the axis (its place on the axis is
   *  kept: it hangs off that staff by its distance in decades). On a phone it stands above that transaction's ticket,
   *  so it is read with the ticket and is never alone on a screen. */
  const nearest = (v: number) =>
    bySize.reduce((best, d) => (Math.abs(logOf(d) - Math.log10(v)) < Math.abs(logOf(best) - Math.log10(v)) ? d : best), bySize[0]!);
  const apart = (v: number, deal: Deal) => ({ '--dx': Math.round((Math.log10(v) - logOf(deal)) * 10000) / 10000 }) as CSSProperties;
  const notes: { to: Deal['id']; node: ReactNode }[] = [];
  if (combined) {
    const to = nearest(6.4e12);
    notes.push({
      to: to.id,
      node: (
        <div key="combined" className="rc-deals-note" style={apart(6.4e12, to)}>
          <span className="rc-t-axis rc-deals-note-who">{nv.tomb.parties}</span>
          <Figure value={combined.value} unit={combined.unit} label={combined.label} amount={6.4e12} size="small" roll />
        </div>
      ),
    });
  }

  /** A transaction: a staff planted at its amount, the ticket flying from its top like a flag. The staff carries the
   *  transaction's id (not the focusable ticket), so `#<id>` lands the staff on the marker. */
  const pin = (deal: Deal, decade: number) => {
    const pair = tierOf(deal);
    // `--n`: its place among the pins one desktop stop shows together, which staggers its entrance (the largest has a
    // stop of its own).
    const n = Math.max(0, bySize.indexOf(deal));
    return (
    <div
      key={deal.id}
      id={deal.id}
      className="rc-deals-pin"
      data-tier={pair?.tier}
      data-rc-watch="edge"
      style={
        {
          ...at(logOf(deal) - decade),
          '--n': n < TOGETHER ? n : 0,
          ...(pair ? { '--pair': Math.round(pair.gap * 10000) / 10000 } : null),
        } as CSSProperties
      }
    >
      <div className="rc-deals-slip">
        <Ticket deal={deal} heading="h3" className="rc-deals-ticket" roll />
      </div>
      {notes.filter((n) => n.to === deal.id).map((n) => n.node)}
    </div>
    );
  };

  /** The decade stretch at `from`, one decade wide. A stretch is a stop only where a transaction stands: a note is read
   *  at the stop of the ticket beside it, and a stop of its own would rest a few px from that one (or, on the last,
   *  with the book half shown). */
  /** Whether a decade stretch is a stop. On a phone: wherever a transaction stands. On a desktop the four smaller
   *  transactions share one stop (the first one's stretch, which starts at that transaction, so the others stand wholly
   *  on the screen it rests at), and every other transaction has its own. */
  const together = new Set(bySize.slice(0, TOGETHER).map((d) => d.id));
  const isStop = (from: number) => {
    const here = inDecade(from);
    if (here.length === 0) return false;
    if (!desktop) return true;
    return here.some((d) => !together.has(d.id) || d.id === bySize[0]!.id);
  };

  /** The decade stretch at `from`, one decade wide (the first one only from the smallest transaction on). */
  const decadePanel = (from: number) => {
    const lead = from === FIRST_DECADE ? Math.max(0, logOf(bySize[0]!) - from) : 0;
    const start = from + lead;
    return (
      <Panel
        key={from}
        as="div"
        tone="deep"
        className="rc-deals-decade"
        x={start}
        tick={money(10 ** start)}
        stop={isStop(from)}
        rest={isStop(from) ? 'edge' : undefined}
        style={lead > 0 ? ({ '--rc-w': Math.round((1 - lead) * 10000) / 10000 } as CSSProperties) : undefined}
      >
        {decadeMarks(from, lead)}
        {inDecade(from).map((deal) => pin(deal, start))}
      </Panel>
    );
  };

  const decades: ReactNode[] = [];
  for (let d = FIRST_DECADE; d < DECADES; d += 1) {
    if (d >= BREAK_FROM && d < BREAK_TO) {
      if (d === BREAK_FROM)
        decades.push(
          <Break
            key="break"
            tone="deep"
            className="rc-deals-break rc-draw"
            from={BREAK_FROM}
            to={BREAK_TO}
            label=""
          />,
        );
      continue;
    }
    decades.push(decadePanel(d));
  }

  return (
    <Chapter
      id="deals"
      path="/rmh-capital/deals"
      label={t('nav-deals-r3', { defaultValue: 'Transactions' })}
      axis={{ label: axes.deals, readout }}
      tone="deep"
      className="rc-deals"
    >
      {/* 1. The lead: Notable transactions and their three amounts */}
      <Panel
        size="lead"
        tone="deep"
        className="rc-deals-lead"
        labelledBy="rc-deals-title"
        tick={t('ax-deals-tick-notable', { defaultValue: 'Notable transactions' })}
      >
        <Ink as="h2" id="rc-deals-title" tone="deep" className="rc-t-display rc-deals-h1">
          {t('deals-title-notable', { defaultValue: 'Notable transactions' })}
        </Ink>
        <Columns as="ol" className="rc-deals-jump" label={t('ax-deals-jump-label-notable', { defaultValue: 'Notable transactions by size' })}>
          {notable.map((d, k) => (
            <Column as="li" size="narrow" key={d.id} style={{ '--rank': k } as CSSProperties}>
              <a href={`#${d.id}`} className="rc-deals-jump-link" data-rc-watch="">
                <Figure value={d.tomb.amount.value} unit={d.tomb.amount.unit} amount={DEAL_AMOUNT_USD[d.id]} size="large" roll />
                <span className="rc-t-small rc-deals-jump-who">{d.tomb.parties}</span>
              </a>
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 2. The axis, $10 to $10 trillion */}
      {decades}
      <Panel as="div" tone="deep" className="rc-deals-decade rc-deals-end" x={DECADES} tick={money(10 ** DECADES)} stop={false}>
        <span className="rc-deals-decade-n rc-deals-decade-n--end" aria-hidden="true">
          <Figure {...moneyParts(10 ** DECADES)} size="small" />
        </span>
      </Panel>

      {/* 3. All transactions, largest first */}
      <Panel tone="deep" size="screen" rest="edge" className="rc-deals-book" labelledBy="rc-deals-book-title" tick={t('ax-deals-tick-book-r3', { defaultValue: 'All transactions' })}>
        <Ink as="h2" id="rc-deals-book-title" tone="deep" className="rc-t-section rc-deals-book-h">
          {t('ax-deals-book-title-r3', { defaultValue: 'All transactions' })}
        </Ink>
        <table className="rc-deals-table" aria-labelledby="rc-deals-book-title" data-rc-watch="">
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
            {largestFirst.map((d, i) => (
              <tr key={d.id} style={{ '--i': i } as CSSProperties}>
                <td className="rc-t-axis rc-deals-when">
                  <time dateTime={d.iso}>{d.tomb.date}</time>
                </td>
                <th scope="row" className="rc-t-head">
                  <CapLink to={`/rmh-capital/deals/${d.id}`} className="rc-deals-book-link">
                    {d.tomb.parties}
                  </CapLink>
                </th>
                <td className="rc-deals-num">
                  <Figure value={d.tomb.amount.value} unit={d.tomb.amount.unit} amount={DEAL_AMOUNT_USD[d.id]} size="medium" roll />
                  {/* The row's rule, and on it the row's amount on the chapter's own scale: a run to its place, ending in a dot. */}
                  <span className="rc-deals-rules" aria-hidden="true">
                    <span className="rc-deals-rule" />
                    <span className="rc-deals-at" style={{ '--at': placeOf(DEAL_AMOUNT_USD[d.id]) } as CSSProperties}>
                      <span className="rc-deals-run" />
                      <span className="rc-deals-dot" />
                    </span>
                  </span>
                </td>
                <td className="rc-t-small rc-deals-role">
                  {d.tomb.firm}, {d.tomb.role}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
    </Chapter>
  );
}
