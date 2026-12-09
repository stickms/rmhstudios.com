/**
 * RMH Capital, History. x is the year, to scale: every event panel is eleven years of the axis wide (the gap from 1999
 * to 2010, so those two dates sit exactly where they fall), and its ruler marks each of those years. A gap longer than
 * a panel is crossed by a drawn axis break that says how many years it skips; the rail's readout runs through the
 * skipped years across it. Then the firm's own four years, 2023 to 2026, as one pinned column with the year on its
 * y-axis and the firm's mark building itself, year by year, in the aside; the last entry carries the link to Our
 * platform. Where the column is not pinned (a phone, touch, a short screen) each year carries its own small mark, as
 * built that year, so the drawing still grows with the years as the reader goes down.
 */
import { useEffect, useState } from 'react';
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
 * script it is the finished mark (styles/history.css). With a `stage` (0 to 3) it is that year's mark, still: what an
 * entry shows where the column is not pinned.
 */
function OurMark({ stage }: { stage?: number }) {
  const line = (k: number) => {
    const [x1, y1] = HEX[k]!;
    const [x2, y2] = HEX[(k + 1) % 6]!;
    return `M${x1.toFixed(1)} ${y1.toFixed(1)}L${x2.toFixed(1)} ${y2.toFixed(1)}`;
  };
  return (
    <div className={stage === undefined ? 'rc-hist-mark' : 'rc-hist-mark rc-hist-mark--item'} data-stage={stage}>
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
  // On a phone every date is a screen and a rest; beside each other (a desktop) two dates share a rest. The server renders a desktop.
  const [phone, setPhone] = useState(false);
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const q = window.matchMedia('(max-width: 819px)');
    const on = () => setPhone(q.matches);
    on();
    q.addEventListener('change', on);
    return () => q.removeEventListener('change', on);
  }, []);
  const events: (HistoryEvent & { title: string; body: string; plate: PlateName; alt: string })[] = [
    {
      id: 'y1397',
      year: 1397,
      title: t('hb-hi-1397-title', { defaultValue: 'Florence: the Medici bank' }),
      body: t('hb-hi-1397-body-r3', {
        defaultValue:
          'Giovanni di Bicci de’ Medici founds the bank that finances popes and princes. Each branch is its own partnership, so one failure cannot sink the bank.',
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
      body: t('ax-history-1494-body-r3', {
        defaultValue:
          'Luca Pacioli prints the method of double-entry bookkeeping in his Summa de arithmetica. Every debit has a matching credit, and the books must balance.',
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
      body: t('ax-history-1609-body-r3', {
        defaultValue:
          'The city founds the Wisselbank to end the chaos of debased coins. Merchants settle on its books, and for most of two centuries its money is worth more than coin.',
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
      body: t('ax-history-1933-body-r3', {
        defaultValue:
          'After the crash, Glass–Steagall separates commercial and investment banking in the United States. For sixty-six years no American firm can follow a client across both.',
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
      body: t('ax-history-1999-body-r3', {
        defaultValue:
          'The act repeals the separation. Universal banks return, with the conflicts the 1933 law was written to prevent.',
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
      body: t('hb-hi-2010-body-r3', {
        defaultValue:
          'Dodd–Frank and the Volcker Rule end proprietary trading at deposit-taking banks. Basel III ties each business’s capital to its own risk.',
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
      text: t('hb-hi-2023-r3', {
        defaultValue:
          'RMH Capital opens in New York. It starts with two businesses, RMHan Stanley and Corporate Banking.',
      }),
    },
    {
      year: 2024,
      text: t('hb-hi-2024-r3', {
        defaultValue:
          'RMH Street opens its markets desks in New York and London, and RMHCombinator runs its first batch. RMHcKinsey takes its first engagement, and Singapore opens.',
      }),
    },
    {
      year: 2025,
      text: t('ax-history-2025-r5', {
        defaultValue: 'One client record goes live across all six businesses in March.',
      }),
    },
    {
      year: 2026,
      text: t('ax-history-2026-r6', {
        defaultValue:
          'RMHstone raises its first fund. All six businesses work on one transaction, NvidiAMD. Nine new offices open, from Los Angeles to Tokyo.',
      }),
    },
  ];
  const firstOwn = ours[0]!.year;
  const lay = stretches(
    events.map((e) => e.year),
    firstOwn,
  );
  const lastOwn = ours[ours.length - 1]!.year;

  return (
    <Tape axis={{ label: axes.history, readout: (x) => String(Math.floor(x + 1e-6)) }} className="rc-hist">
      {/* The lead */}
      <Panel
        className="rc-hist-lead"
        labelledBy="rc-hist-title"
        tick={t('ax-history-tick-lead', { defaultValue: 'Overview' })}
      >
        <Ink as="h1" id="rc-hist-title" className="rc-t-display rc-hist-h1">
          {t('ax-history-title', { defaultValue: 'History' })}
        </Ink>
        <p className="rc-hist-lede">
          {t('ax-history-lede-3-r3', {
            defaultValue: 'Six centuries of debate over whether one bank should serve a client in everything.',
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
            rest={phone ? (e.id === 'y1999' || e.id === 'y1933' ? 'edge' : undefined) : 'edge'}
            // A desktop screen holds two dates: 1397 with 1494, 1609 with 1933, 1999 with 2010. The first of each pair is
            // the rest (at the screen's edge), so every date shows on one rest only. A phone rests on every date.
            stop={phone || i % 2 === 0}
            className={i === 0 ? 'rc-hist-ev rc-hist-ev--first' : 'rc-hist-ev'}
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
              <h2 id={`${e.id}-h`} className="rc-t-name rc-hist-h">
                {e.title}
              </h2>
              <p className="rc-t-body rc-hist-body">{e.body}</p>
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
            <Ink as="h2" id="rc-hist-ours-h" className="rc-t-section">
              {t('ax-history-ours-title', { defaultValue: 'Our four years' })}
            </Ink>
            <OurMark />
          </>
        }
      >
        {ours.map((o, k) => (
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
            <OurMark stage={k} />
            <p className="rc-t-body rc-hist-own-text">{o.text}</p>
            {o.year === lastOwn ? (
              <div className="rc-hist-next rc-actions">
                <Cta to="/rmh-capital/platform">{t('nav-platform', { defaultValue: 'Our platform' })}</Cta>
              </div>
            ) : null}
          </StackItem>
        ))}
      </Stack>
    </Tape>
  );
}
