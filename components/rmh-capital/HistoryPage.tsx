/**
 * RMH Capital, History. x is time, in years, and until 2023 it is to scale: each date sits at its place on one ruler,
 * so the 324 years between 1609 and 1933 are as long to travel as they are to live, and the dimension line under each
 * stretch says so. The rail prints the year under the marker.
 *
 * The firm's own record is four years, and four years at that scale would be a sliver. So the ruler changes once, at
 * 2023, and the page says so there: from then on each year has a column of its own, with its twelve months marked.
 *
 * Server HTML is the whole page. The only motion is the kit's colour-shifting ink on the years.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { Cta } from './ui/Cta';
import { Prose } from './ui/Prose';
import { SatireNotice } from './ui/SatireNotice';

/** Centuries on the ruler are named unless an event's own label is this close (in years). */
const LABEL_CLEARANCE = 2;

/**
 * The ruler under a stretch of the scaled part: a tick for every decade, and the century named. Positions are in
 * years from the stretch's start, times the page's one scale (`--rc-hist-yr`).
 */
function Ruler({ from, to }: { from: number; to: number }) {
  const ticks: number[] = [];
  for (let y = Math.floor(from / 10) * 10 + 10; y < to; y += 10) ticks.push(y);
  return (
    <ol className="rc-hist-ruler" aria-hidden="true">
      {ticks.map((y) => {
        const century = y % 100 === 0;
        const named = century && y - from >= LABEL_CLEARANCE && to - y >= LABEL_CLEARANCE;
        return (
          <li
            key={y}
            className={century ? 'rc-hist-tk rc-hist-tk--century' : 'rc-hist-tk'}
            style={{ insetInlineStart: `calc(${y - from} * var(--rc-hist-yr))` }}
          >
            {named ? <span className="rc-hist-tk-n rc-t-axis">{y}</span> : null}
          </li>
        );
      })}
    </ol>
  );
}

/** The twelve months of one year of the firm's record, as ticks. */
function Months() {
  return (
    <ol className="rc-hist-ruler rc-hist-ruler--months" aria-hidden="true">
      {Array.from({ length: 11 }, (_, k) => (
        <li key={k} className="rc-hist-tk" style={{ insetInlineStart: `${((k + 1) / 12) * 100}%` }} />
      ))}
    </ol>
  );
}

export default function HistoryPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const idea = [
    {
      id: 'y1397',
      year: 1397,
      title: t('hb-hi-1397-title', { defaultValue: 'Florence: the Medici bank' }),
      body: t('hb-hi-1397-body', {
        defaultValue:
          'Giovanni di Bicci de’ Medici founds the bank that will finance popes and princes. Its branches, from London to Bruges to Geneva, are separate partnerships with their own capital and books, held together by the partners in Florence. A failing branch cannot sink the whole; no branch sees the whole client.',
      }),
    },
    {
      id: 'y1494',
      year: 1494,
      title: t('hb-hi-1494-title', { defaultValue: 'Venice: every entry has two sides' }),
      body: t('hb-hi-1494-body', {
        defaultValue:
          'Luca Pacioli prints the method Venetian merchants had used for a century: double-entry bookkeeping, in his Summa de arithmetica. Every debit has a matching credit, and the books must balance. Our client record is kept the same way.',
      }),
    },
    {
      id: 'y1609',
      year: 1609,
      title: t('hb-hi-1609-title', { defaultValue: 'Amsterdam: a bank you can trust with the clearing' }),
      body: t('hb-hi-1609-body', {
        defaultValue:
          'The city founds the Wisselbank to end the chaos of debased coins. Merchants settle with each other on its books rather than in metal, and for most of two centuries its money is worth more than coin. Trust, it turns out, is an asset that compounds.',
      }),
    },
    {
      id: 'y1933',
      year: 1933,
      title: t('hb-hi-1933-title', { defaultValue: 'Washington: the great separation' }),
      body: t('hb-hi-1933-body', {
        defaultValue:
          'After the crash, the Banking Act of 1933, known as Glass–Steagall, divides commercial from investment banking in the United States. Deposits are protected from underwriting risk, and for sixty-six years no American firm can follow a client across both.',
      }),
    },
    {
      id: 'y1999',
      year: 1999,
      title: t('hb-hi-1999-title', { defaultValue: 'The wall comes down' }),
      body: t('hb-hi-1999-body', {
        defaultValue:
          'The Gramm–Leach–Bliley Act repeals the separation. The universal banks that follow combine every product under one roof and, too often, one set of incentives, with the conflicts that the 1933 law had been written to prevent.',
      }),
    },
    {
      id: 'y2010',
      year: 2010,
      title: t('hb-hi-2010-title', { defaultValue: 'Basel and Volcker: capital for every risk' }),
      body: t('hb-hi-2010-body', {
        defaultValue:
          'The Dodd–Frank Act, with the Volcker Rule, ends proprietary trading at deposit-taking banks, and the Basel Committee agrees Basel III. Each business must now hold capital for its own risk, which makes the old trade between integration and safety worth revisiting.',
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
  // The scaled part ends where the firm's record begins.
  const recordStart = ours[0]!.year;
  const ends = [...idea.slice(1).map((e) => e.year), recordStart];

  return (
    <Tape axis={{ label: axes.history, readout: (x) => String(Math.floor(x + 1e-6)) }}>
      {/* The lead */}
      <Panel
        size="lead"
        className="rc-hist-lead"
        labelledBy="rc-hist-title"
        tick={t('ax-history-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-hist-title" className="rc-t-display rc-hist-h1">
          {t('hb-hi-title', { defaultValue: 'An old idea, kept in a new ledger.' })}
        </h1>
        <Prose
          className="rc-hist-lede"
          paras={[
            t('ax-history-lede', {
              defaultValue:
                'Banks have argued for six centuries over whether one house should serve a client in everything. These dates are banking history, set to scale: the distance between two of them is the time between them. Our own record, at the far end, is short.',
            }),
          ]}
        />
        <h2 className="rc-t-title rc-hist-idea rc-end">
          {t('hb-hi-idea-title', { defaultValue: 'Six centuries of the same question.' })}
        </h2>
      </Panel>

      {/* The idea: every date at its place on one ruler */}
      {idea.map((e, i) => {
        const end = ends[i]!;
        const span = end - e.year;
        return (
          <Panel
            key={e.id}
            id={e.id}
            as="article"
            x={e.year}
            tick={String(e.year)}
            className="rc-hist-pan"
            labelledBy={`${e.id}-h`}
            style={{ inlineSize: `calc(${span} * var(--rc-hist-yr))` } as CSSProperties}
          >
            <time className="rc-hist-year rc-t-figure rc-shift" dateTime={String(e.year)}>
              {e.year}
            </time>
            <div className="rc-hist-card rc-end">
              <h2 id={`${e.id}-h`} className="rc-t-head">
                {e.title}
              </h2>
              <p className="rc-hist-body">{e.body}</p>
            </div>
            <p className="rc-hist-span rc-t-axis" aria-hidden="true">
              <span>{t('ax-history-span', { defaultValue: '{{n}} years', n: span })}</span>
            </p>
            <Ruler from={e.year} to={end} />
          </Panel>
        );
      })}

      {/* Where the ruler changes, and the firm's record begins */}
      <Panel
        id="record"
        size="read"
        x={recordStart}
        tick={t('ax-history-tick-record', { defaultValue: 'Our record' })}
        className="rc-hist-break"
        labelledBy="rc-hist-ours-h"
      >
        <div className="rc-hist-card">
          <h2 id="rc-hist-ours-h" className="rc-t-title">
            {t('hb-hi-ours-title', { defaultValue: 'Four years, written down.' })}
          </h2>
          <Prose
            paras={[
              t('ax-history-ours-lede', {
                defaultValue: 'RMH Capital is fiction, and so is this record. The history before it is not.',
              }),
            ]}
          />
        </div>
        <p className="rc-hist-note rc-t-small rc-end">
          {t('ax-history-scale-note', {
            defaultValue:
              'The scale changes here. Until now a year was a sliver of the ruler; from here each year has a column of its own, marked in months.',
          })}
        </p>
      </Panel>

      {/* The firm's record: one column a year */}
      {ours.map((o) => (
        <Panel
          key={o.year}
          id={`y${o.year}`}
          as="article"
          x={o.year}
          tick={String(o.year)}
          className="rc-hist-pan rc-hist-rec"
          labelledBy={`y${o.year}-h`}
        >
          <time id={`y${o.year}-h`} className="rc-hist-year rc-t-figure rc-shift" dateTime={String(o.year)}>
            {o.year}
          </time>
          <div className="rc-hist-card rc-end">
            <p className="rc-hist-body rc-hist-body--record">{o.text}</p>
          </div>
          <Months />
        </Panel>
      ))}

      {/* The way on */}
      <Panel
        size="read"
        tick={t('ax-history-tick-close', { defaultValue: 'Read next' })}
        className="rc-hist-close"
        labelledBy="rc-hist-close-h"
      >
        <h2 id="rc-hist-close-h" className="rc-t-title">
          {t('hb-hi-close', { defaultValue: 'Read why the old trade can be broken now.' })}
        </h2>
        <div className="rc-actions">
          <Cta to="/rmh-capital/insights/integrated-platform">
            {t('hb-hi-close-cta', { defaultValue: 'The integrated platform' })}
          </Cta>
          <Cta to="/rmh-capital/strategy" variant="line">
            {t('nav-strategy', { defaultValue: 'Strategy' })}
          </Cta>
        </div>
        <SatireNotice className="rc-end" />
      </Panel>
    </Tape>
  );
}
