/**
 * One simulation study, composed from the page kit (kit.tsx) as a product page. The launch line is the study's question,
 * over the job's block-letter banner (the listing it used to be printed as, kept as the one mark of the job). Then the
 * summary as a Fill, the parameters as a ruled spec list, the study's own figure on the stage, the Emulator's four steps
 * as numbered tiles, the (illustrative) Ledger record, how the answer is checked and where it can be wrong as two tiles,
 * the sources, and the close with the neighbouring studies as ruled rows.
 *
 * Still path: the banner is drawn in full (its row-by-row print is CSS only), nothing is armed, the Fill is ink.
 */
import type { CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Chevron, Cta, Fill, Hero, RowInner, Rows, SectionHead, Tile } from '../kit';
import { REFERENCES } from '../references';
import { useSimulations } from '../simulations';
import { FigureCaption, StudyFigure } from '../SimulationFigures';
import { SIMULATION_IDS } from '@/lib/adaptive-intelligence/simulations';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';
import './simulation.css';

/** A 5 by 7 block-letter set: just the characters the five job names need. */
const GLYPHS: Record<string, string[]> = {
  '0': ['01110', '10001', '10011', '10101', '11001', '10001', '01110'],
  '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': ['01110', '10001', '00001', '00010', '00100', '01000', '11111'],
  '3': ['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
  B: ['11110', '10001', '10001', '11110', '10001', '10001', '11110'],
  C: ['01110', '10001', '10000', '10000', '10000', '10001', '01110'],
  D: ['11110', '10001', '10001', '10001', '10001', '10001', '11110'],
  E: ['11111', '10000', '10000', '11110', '10000', '10000', '11111'],
  H: ['10001', '10001', '10001', '11111', '10001', '10001', '10001'],
  M: ['10001', '11011', '10101', '10101', '10001', '10001', '10001'],
  N: ['10001', '11001', '10101', '10011', '10001', '10001', '10001'],
  O: ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
  P: ['11110', '10001', '10001', '11110', '10000', '10000', '10000'],
  R: ['11110', '10001', '10001', '11110', '10100', '10010', '10001'],
  T: ['11111', '00100', '00100', '00100', '00100', '00100', '00100'],
};

interface Job {
  job: string;
  banner: string;
  name: string;
  year: number;
}

/** Per study: the job number (its place in the series), the banner, the printed job name, the year of the source. */
const JOBS: Record<SimulationId, Job> = {
  'brunel-2000': { job: '0001', banner: 'B2000', name: 'BRUNEL-2000', year: 2000 },
  'potjans-diesmann': { job: '0002', banner: 'PD14', name: 'PD14-FULL', year: 2014 },
  'c-elegans': { job: '0003', banner: 'CE302', name: 'CE302-ENSEMBLE', year: 1986 },
  'hh-dt-study': { job: '0004', banner: 'HHDT', name: 'HH-DT-SWEEP', year: 1952 },
  'neuromorphic-port': { job: '0005', banner: 'NMPORT', name: 'NM-PORT', year: 2018 },
};

function Banner({ text }: { text: string }) {
  const chars = text.split('');
  const cols = chars.length * 6 - 1;
  const rects: React.ReactNode[] = [];
  chars.forEach((c, ci) => {
    const g = GLYPHS[c];
    if (!g) return;
    g.forEach((row, y) =>
      row.split('').forEach((bit, x) => {
        if (bit === '1')
          rects.push(<rect key={`${ci}-${x}-${y}`} x={ci * 6 + x + 0.07} y={y + 0.07} width={0.86} height={0.86} style={{ '--y': y } as CSSProperties} />);
      }),
    );
  });
  return (
    <svg
      className="lp-banner-svg"
      viewBox={`0 0 ${cols} 7`}
      style={{ '--cols': cols } as CSSProperties}
      aria-hidden="true"
      focusable="false"
    >
      {rects}
    </svg>
  );
}

export default function SimulationPage({ id }: { id: SimulationId }) {
  const { t } = useTranslation('c-rmhtech');
  const all = useSimulations();
  const s = all.find((x) => x.id === id)!;
  const job = JOBS[id];
  const idx = SIMULATION_IDS.indexOf(id);
  const prev = idx > 0 ? all[idx - 1]! : null;
  const next = idx < all.length - 1 ? all[idx + 1]! : null;
  const stepSpan = s.steps.length % 4 === 0 ? 3 : s.steps.length % 3 === 0 ? 4 : 6;
  return (
    <AiPage id="simulation" ground="paper">
      <Band ground="paper" width="wide" className="ai-sim-open" labelledBy="lp-q">
        <Hero
          id="lp-q"
          align="start"
          eyebrow={t('sim.eyebrow', { defaultValue: 'Study {{n}} of {{total}}', n: idx + 1, total: all.length })}
          title={s.title}
          lede={s.question}
          actions={
            <Link to="/adaptive-intelligence/simulations" className="ai-btn ai-btn--ghost">
              {t('sim.back', { defaultValue: 'All simulations' })}
            </Link>
          }
          meta={
            <>
              {s.field}
              <span aria-hidden="true"> · </span>
              <span className="lp-job">{t('sim.job', { defaultValue: 'Job {{job}}, {{name}}', job: job.job, name: job.name })}</span>
            </>
          }
          media={
            <div className="lp-banner">
              <Banner text={job.banner} />
            </div>
          }
        />
      </Band>

      <Band ground="sheet" width="text" className="ai-sim-summary">
        <p className="ai-eyebrow" data-rise="">
          {t('sim.summary.eyebrow', { defaultValue: 'The study' })}
        </p>
        <Fill>{s.summary}</Fill>
      </Band>

      <Band ground="paper" width="base" className="ai-sim-params" labelledBy="lp-p">
        <SectionHead
          id="lp-p"
          eyebrow={t('sim.params.eyebrow', { defaultValue: 'The setup' })}
          title={t('sim.params.title', { defaultValue: 'Parameters' })}
        />
        <dl className="lp-dl">
          {s.facts.map((f) => (
            <div key={f.label} className="lp-fact" data-rise="">
              <dt>{f.label}</dt>
              <dd>{f.value}</dd>
            </div>
          ))}
          <div className="lp-fact" data-rise="">
            <dt>{t('sim.lp.year', { defaultValue: 'Year' })}</dt>
            <dd>{job.year}</dd>
          </div>
        </dl>
      </Band>

      <Band ground="screen" width="wide" className="ai-sim-figure" labelledBy="lp-fig-h">
        <SectionHead
          id="lp-fig-h"
          align="center"
          eyebrow={t('sim.figure', { defaultValue: 'Figure' })}
          title={t('sim.fig.title', { defaultValue: 'What the study shows' })}
        />
        <figure className="lp-figure" data-rise="">
          <div className="lp-plot">
            <StudyFigure id={id} />
          </div>
          <figcaption className="lp-cap">
            <FigureCaption id={id} />
          </figcaption>
        </figure>
      </Band>

      <Band ground="paper" width="wide" className="ai-sim-steps" labelledBy="lp-steps">
        <SectionHead
          id="lp-steps"
          eyebrow={t('sim.steps.eyebrow', { defaultValue: 'The Emulator' })}
          title={t('sim.steps.title', { defaultValue: 'What the Emulator does' })}
        />
        <ol className="ai-tiles lp-steps">
          {s.steps.map((st, i) => (
            <Tile
              key={st.name}
              as="li"
              span={stepSpan}
              eyebrow={
                <span className="lp-step-n">
                  {t('sim.step-n', { defaultValue: 'Step {{n}}', n: String(i + 1).padStart(2, '0') })}
                </span>
              }
              title={st.name}
              body={<p>{st.detail}</p>}
            />
          ))}
        </ol>
      </Band>

      <Band ground="screen" width="base" className="ai-sim-ledger" labelledBy="lp-led">
        <SectionHead
          id="lp-led"
          align="center"
          eyebrow={t('sim.ledger.eyebrow', { defaultValue: 'The Ledger' })}
          title={t('sim.ledger.title-2', { defaultValue: 'One run, one record' })}
          lede={t('sim.ledger.caption', { defaultValue: 'An illustrative entry (hashes shortened and invented)' })}
        />
        <pre className="lp-pre" data-rise="" dir="ltr">
          {s.ledger}
        </pre>
        <p className="lp-more" data-rise="">
          <Link to="/adaptive-intelligence/ledger" className="ai-more">
            {t('sim.close.ledger', { defaultValue: 'How runs are recorded' })}
            <Chevron />
          </Link>
        </p>
      </Band>

      <Band ground="sheet" width="wide" className="ai-sim-checks" labelledBy="lp-chk">
        <SectionHead
          id="lp-chk"
          eyebrow={t('sim.checks.eyebrow', { defaultValue: 'Checks' })}
          title={t('sim.checks.head', { defaultValue: 'How far to trust it' })}
        />
        <div className="ai-tiles">
          <Tile
            span={6}
            title={t('sim.checks.title', { defaultValue: 'How it is checked' })}
            body={<p>{s.checks}</p>}
          />
          <Tile
            span={6}
            tone="stage"
            title={t('sim.limits.title', { defaultValue: 'Where it can be wrong' })}
            body={
              <ul className="lp-list">
                {s.limits.map((l) => (
                  <li key={l}>{l}</li>
                ))}
              </ul>
            }
          />
        </div>
      </Band>

      <Band ground="paper" width="base" className="ai-sim-refs" labelledBy="lp-refs">
        <SectionHead
          id="lp-refs"
          eyebrow={t('sim.refs.eyebrow', { defaultValue: 'Read further' })}
          title={t('sim.refs.title', { defaultValue: 'Sources' })}
        />
        <ol className="lp-refs">
          {s.refs.map((rid) => {
            const r = REFERENCES[rid];
            return (
              <li key={rid} id={`ref-${rid}`} data-rise="">
                <span className="lp-ref-authors">{r.authors}</span> ({r.year}).{' '}
                <a className="lp-link" href={r.url} rel="noopener noreferrer" target="_blank">
                  {r.title}
                </a>
                . <span className="lp-ref-venue">{r.venue}</span>.
              </li>
            );
          })}
        </ol>
      </Band>

      <Band ground="screen" width="wide" className="ai-sim-close" labelledBy="sim-close-h">
        <Cta
          id="sim-close-h"
          title={t('sim.close.line', { defaultValue: 'A result you cannot re-run is an anecdote.' })}
          actions={
            <>
              <Link to="/adaptive-intelligence/ledger" className="ai-btn">
                {t('sims.close.ledger', { defaultValue: 'Open the Ledger' })}
              </Link>
              <Link to="/adaptive-intelligence/simulations" className="ai-btn ai-btn--ghost">
                {t('sim.back', { defaultValue: 'All simulations' })}
              </Link>
            </>
          }
        />
        <nav className="lp-pager" aria-label={t('sim.pager', { defaultValue: 'More simulations' })}>
          <Rows>
            {prev ? (
              <li data-rise="">
                <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: prev.id }} rel="prev" className="ai-row">
                  <RowInner title={prev.title} meta={t('pager.prev', { defaultValue: 'Previous' })} />
                </Link>
              </li>
            ) : null}
            {next ? (
              <li data-rise="">
                <Link to="/adaptive-intelligence/simulations/$simulation" params={{ simulation: next.id }} rel="next" className="ai-row">
                  <RowInner title={next.title} meta={t('pager.next', { defaultValue: 'Next' })} />
                </Link>
              </li>
            ) : null}
          </Rows>
        </nav>
      </Band>
    </AiPage>
  );
}
