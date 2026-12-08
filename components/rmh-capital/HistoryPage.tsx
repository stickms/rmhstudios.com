/**
 * RMH Capital, History. x is the year, to scale: every event panel is eleven years of the axis wide (the gap from 1999
 * to 2010, so those two dates sit exactly where they fall), and its ruler marks each of those years. A gap longer than
 * a panel is crossed by a drawn axis break that says how many years it skips; the rail's readout runs through the
 * skipped years across it. Then the firm's own four years, 2023 to 2026, as one pinned column with the year on its
 * y-axis and the firm's mark building itself, year by year, in the aside; the last entry carries what to read next.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Ink } from './ink/Ink';
import { Break } from './tape/Break';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { Cta } from './ui/Cta';
import { Plate } from './ui/Plate';
import type { PlateName } from './ui/plates';

/** Years one event panel stands for: the scale of the axis. */
export const PANEL_YEARS = 11;

export interface HistoryEvent {
  id: string;
  year: number;
}

/** What the axis shows after an event: the panel's own years, then a break for the rest of the gap, if any. */
export interface Stretch {
  /** The year at the panel's inline end. */
  shown: number;
  /** The break after the panel, or null when the next date follows at scale. */
  gap: { from: number; to: number; years: number } | null;
}

/**
 * Lays the events out on the axis. Each panel shows `PANEL_YEARS` years; a gap of up to `PANEL_YEARS + slack` years
 * is shown whole, to scale, by widening the panel (2010 to 2023 is thirteen years); anything longer ends the panel at
 * `PANEL_YEARS` and draws a break for the rest. `end` is the year after the last event (the firm's first year).
 */
export function stretches(years: number[], end: number, slack = 2): Stretch[] {
  return years.map((y, i) => {
    const next = i + 1 < years.length ? years[i + 1]! : end;
    const span = next - y;
    if (span <= PANEL_YEARS + slack) return { shown: next, gap: null };
    const shown = y + PANEL_YEARS;
    return { shown, gap: { from: shown, to: next, years: next - shown } };
  });
}

/** The ruler along an event panel's axis: a tick a year, the decade named. Positions in percent of the panel. */
function Ruler({ from, to }: { from: number; to: number }) {
  const ticks: number[] = [];
  for (let y = from + 1; y < to; y++) ticks.push(y);
  return (
    <ol className="rc-hist-ruler" aria-hidden="true">
      {ticks.map((y) => (
        <li
          key={y}
          className={y % 10 === 0 ? 'rc-hist-tk rc-hist-tk--decade' : 'rc-hist-tk'}
          style={{ insetInlineStart: `${(((y - from) / (to - from)) * 100).toFixed(3)}%` }}
        >
          {y % 10 === 0 ? <span className="rc-hist-tk-n rc-t-axis">{y}</span> : null}
        </li>
      ))}
    </ol>
  );
}

/** The firm's hexagon: a corner for each business, numbered in the order they opened. */
const HEX = Array.from({ length: 6 }, (_, k) => {
  const a = ((-90 + 60 * k) * Math.PI) / 180;
  return [100 + 80 * Math.cos(a), 100 + 80 * Math.sin(a)] as const;
});
/** The year (0 to 3, 2023 to 2026) from which each corner, side and spoke is drawn. */
const CORNER_FROM = [0, 0, 1, 1, 1, 3];
const SIDE_FROM = [0, 1, 1, 1, 3, 3];
const SPOKE_FROM = [2, 2, 2, 2, 2, 3];

/**
 * The stack's one drawing: the firm's mark, built year by year. 2023, two businesses joined; 2024, five; 2025, the
 * single client record, a spoke from every business to the centre; 2026, the sixth business closes the ring and the
 * mark is whole. While the stack is pinned it follows the year on the reading line (`data-rc-current`); without the
 * script, natively, under reduced motion and under Still it is the finished mark (styles/history.css).
 */
function OurMark() {
  const line = (k: number) => {
    const [x1, y1] = HEX[k]!;
    const [x2, y2] = HEX[(k + 1) % 6]!;
    return `M${x1.toFixed(1)} ${y1.toFixed(1)}L${x2.toFixed(1)} ${y2.toFixed(1)}`;
  };
  return (
    <div className="rc-hist-mark">
      <svg viewBox="0 0 200 200" aria-hidden="true" focusable="false">
        {HEX.map(([x, y], k) => (
          <path
            key={`p${k}`}
            className={`rc-hist-mk-line rc-hist-mk-spoke rc-hist-mk-s${SPOKE_FROM[k]}`}
            pathLength={1}
            d={`M100 100L${x.toFixed(1)} ${y.toFixed(1)}`}
          />
        ))}
        {HEX.map((_, k) => (
          <path
            key={`s${k}`}
            className={`rc-hist-mk-line rc-hist-mk-s${SIDE_FROM[k]}`}
            pathLength={1}
            d={line(k)}
          />
        ))}
        <circle className="rc-hist-mk-node rc-hist-mk-s2" cx="100" cy="100" r="14" />
        {HEX.map(([x, y], k) => (
          <circle
            key={`c${k}`}
            className={`rc-hist-mk-node rc-hist-mk-s${CORNER_FROM[k]}`}
            cx={x.toFixed(1)}
            cy={y.toFixed(1)}
            r="7"
          />
        ))}
      </svg>
    </div>
  );
}

export default function HistoryPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const events: (HistoryEvent & { title: string; body: string; plate: PlateName; alt: string })[] = [
    {
      id: 'y1397',
      year: 1397,
      title: t('hb-hi-1397-title', { defaultValue: 'Florence: the Medici bank' }),
      body: t('hb-hi-1397-body', {
        defaultValue:
          'Giovanni di Bicci de’ Medici founds the bank that will finance popes and princes. Its branches, from London to Bruges to Geneva, are separate partnerships with their own capital and books, held together by the partners in Florence. A failing branch cannot sink the whole; no branch sees the whole client.',
      }),
      plate: 'history-florence',
      alt: t('ax-history-alt-florence', {
        defaultValue: 'Florence in about 1470, seen from the hills: the walled city along the Arno, the cathedral dome at its centre',
      }),
    },
    {
      id: 'y1494',
      year: 1494,
      title: t('ax-history-1494-title', { defaultValue: 'Venice: double-entry bookkeeping' }),
      body: t('ax-history-1494-body', {
        defaultValue:
          'Luca Pacioli prints the method Venetian merchants had used for a century in his Summa de arithmetica. Every debit has a matching credit, and the books must balance. Our client record is kept the same way.',
      }),
      plate: 'history-venice',
      alt: t('ax-history-alt-venice', {
        defaultValue: 'The title page of Luca Pacioli’s Summa de arithmetica, inside a printed knotwork border',
      }),
    },
    {
      id: 'y1609',
      year: 1609,
      title: t('ax-history-1609-title', { defaultValue: 'Amsterdam: the Wisselbank' }),
      body: t('ax-history-1609-body', {
        defaultValue:
          'The city founds the Wisselbank to end the chaos of debased coins. Merchants settle with each other on its books rather than in metal, and for most of two centuries its money is worth more than coin.',
      }),
      plate: 'history-amsterdam',
      alt: t('ax-history-alt-amsterdam', {
        defaultValue:
          'An engraving of a crowd on the Dam in Amsterdam, before the old town hall that housed the Wisselbank and the weigh house',
      }),
    },
    {
      id: 'y1933',
      year: 1933,
      title: t('ax-history-1933-title', { defaultValue: 'Washington: the Banking Act of 1933' }),
      body: t('ax-history-1933-body', {
        defaultValue:
          'After the crash, the act known as Glass–Steagall divides commercial from investment banking in the United States. Deposits are protected from underwriting risk, and for sixty-six years no American firm can follow a client across both.',
      }),
      plate: 'history-washington',
      alt: t('ax-history-alt-washington', {
        defaultValue: 'The first page of the House engrossed copy of the Banking Act of 1933, H.R. 5661',
      }),
    },
    {
      id: 'y1999',
      year: 1999,
      title: t('ax-history-1999-title', { defaultValue: 'The Gramm–Leach–Bliley Act' }),
      body: t('ax-history-1999-body', {
        defaultValue:
          'The act repeals the separation. The universal banks that follow combine every product under one roof and, too often, one set of incentives, with the conflicts that the 1933 law had been written to prevent.',
      }),
      plate: 'history-1999',
      alt: t('ax-history-alt-1999', {
        defaultValue: 'The Marriner S. Eccles Building in Washington, home of the Federal Reserve Board',
      }),
    },
    {
      id: 'y2010',
      year: 2010,
      title: t('ax-history-2010-title-b', { defaultValue: 'Basel III and the Volcker Rule' }),
      body: t('hb-hi-2010-body', {
        defaultValue:
          'The Dodd–Frank Act, with the Volcker Rule, ends proprietary trading at deposit-taking banks, and the Basel Committee agrees Basel III. Each business must now hold capital for its own risk, which makes the old trade between integration and safety worth revisiting.',
      }),
      plate: 'history-2010',
      alt: t('ax-history-alt-2010', {
        defaultValue: 'The round tower of the Bank for International Settlements in Basel, where the Basel Committee meets',
      }),
    },
  ];
  const ours = [
    {
      year: 2023,
      text: t('hb-hi-2023', {
        defaultValue:
          'RMH Capital opens in New York with two businesses: an advisory practice, RMHan Stanley, and Corporate Banking.',
      }),
    },
    {
      year: 2024,
      text: t('hb-hi-2024', {
        defaultValue:
          'RMH Street opens its markets desks in New York and London. RMHCombinator runs its first batch. RMHcKinsey takes its first engagement. Singapore opens.',
      }),
    },
    {
      year: 2025,
      text: t('hb-hi-2025', {
        defaultValue:
          'The single client record goes live in all businesses in March, after six weeks with onboarding frozen. Every leader is measured on the same three things.',
      }),
    },
    {
      year: 2026,
      text: t('hb-hi-2026', {
        defaultValue:
          'RMHstone raises its first long-dated fund. RMHCombinator moves to two batches a year. All six businesses act on one mandate for the first time, in the NvidiAMD combination.',
      }),
    },
  ];
  const firstOwn = ours[0]!.year;
  const lay = stretches(
    events.map((e) => e.year),
    firstOwn,
  );
  const lastOwn = ours[ours.length - 1]!.year;
  const pair = ours.slice(-2);

  return (
    <Tape axis={{ label: axes.history, readout: (x) => String(Math.floor(x + 1e-6)) }} className="rc-hist">
      {/* The lead */}
      <Panel
        className="rc-hist-lead"
        labelledBy="rc-hist-title"
        tick={t('ax-history-tick-lead', { defaultValue: 'Overview' })}
      >
        <Ink as="h1" id="rc-hist-title" className="rc-t-mega rc-hist-h1">
          {t('ax-history-title', { defaultValue: 'History' })}
        </Ink>
        <p className="rc-hist-lede rc-end">
          {t('ax-history-lede-3', {
            defaultValue:
              'Banks have argued for six centuries over whether one house should serve a client in everything. These are the dates that decided it.',
          })}
        </p>
      </Panel>

      {/* Six dates, to scale, with the long gaps broken */}
      {events.flatMap((e, i) => {
        const s = lay[i]!;
        const out = [
          <Panel
            key={e.id}
            id={e.id}
            as="article"
            x={e.year}
            tick={String(e.year)}
            className="rc-hist-ev"
            labelledBy={`${e.id}-h`}
            style={
              {
                '--rc-hist-yrs': s.shown - e.year,
              } as CSSProperties
            }
          >
            <Ink as="time" className="rc-t-display rc-hist-year" dateTime={String(e.year)}>
              {e.year}
            </Ink>
            <div className="rc-hist-pic">
              {/* The picture fills the panel's text column: the panel is (years x 4vw) wide, less its padding. */}
              <Plate
                name={e.plate}
                alt={e.alt}
                sizes={`(min-width: 820px) ${Math.max(20, (s.shown - e.year) * 3.6 - 6)}vw, 92vw`}
              />
            </div>
            <div className="rc-hist-text">
              <h2 id={`${e.id}-h`} className="rc-t-head rc-hist-h">
                {e.title}
              </h2>
              <p className="rc-hist-body">{e.body}</p>
            </div>
            <Ruler from={e.year} to={s.shown} />
          </Panel>,
        ];
        if (s.gap) {
          out.push(
            <Break
              key={`${e.id}-gap`}
              className="rc-hist-gap"
              from={s.gap.from}
              to={s.gap.to}
              label={t('ax-history-span', { defaultValue: '{{n}} years', n: s.gap.years })}
            />,
          );
        }
        return out;
      })}

      {/* Our four years: one column, the year on the y-axis; the last entry carries what to read next */}
      <Stack
        id="record"
        x={firstOwn}
        className="rc-hist-ours"
        labelledBy="rc-hist-ours-h"
        tick={t('ax-history-tick-ours', { defaultValue: 'Our four years' })}
        axis={axes.history}
        aside={
          <>
            <Ink as="h2" id="rc-hist-ours-h" className="rc-t-display">
              {t('ax-history-ours-title', { defaultValue: 'Our four years' })}
            </Ink>
            <OurMark />
          </>
        }
      >
        {ours.slice(0, -2).map((o) => (
          <StackItem
            key={o.year}
            id={`y${o.year}`}
            tick={String(o.year)}
            x={o.year}
            labelledBy={`y${o.year}-h`}
            className="rc-hist-own"
          >
            <Ink as="time" id={`y${o.year}-h`} className="rc-t-display rc-hist-own-year" dateTime={String(o.year)}>
              {o.year}
            </Ink>
            <p className="rc-hist-own-text">{o.text}</p>
          </StackItem>
        ))}
        {/* The last two years share one item, so the column ends on an item that heads the window whole. */}
        <StackItem
          id={`y${pair[0]!.year}`}
          tick={String(pair[0]!.year)}
          x={pair[0]!.year}
          labelledBy={`y${pair[0]!.year}-h`}
          className="rc-hist-pair"
        >
          {pair.map((o) => (
            <div key={o.year} id={o.year === lastOwn ? `y${o.year}` : undefined} className="rc-hist-own">
              <Ink as="time" id={`y${o.year}-h`} className="rc-t-display rc-hist-own-year" dateTime={String(o.year)}>
                {o.year}
              </Ink>
              <p className="rc-hist-own-text">{o.text}</p>
              {o.year === lastOwn ? (
                <nav className="rc-hist-next" aria-label={t('ax-history-read-title', { defaultValue: 'Read next' })}>
                  <div className="rc-actions">
                    <Cta to="/rmh-capital/insights/integrated-platform">
                      {t('hb-hi-close-cta', { defaultValue: 'The integrated platform' })}
                    </Cta>
                    <Cta to="/rmh-capital/strategy" variant="line">
                      {t('nav-strategy', { defaultValue: 'Strategy' })}
                    </Cta>
                  </div>
                </nav>
              ) : null}
            </div>
          ))}
        </StackItem>
      </Stack>
    </Tape>
  );
}
