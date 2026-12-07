/**
 * One simulation study as a line-printer job listing on green-bar fanfold paper: tractor-feed holes down both edges,
 * bands of three lines in a tint that belongs to the study, a block-letter banner of the job name, the parameters as a
 * printed list, the study's own figure set into the listing as a plot, the steps, the (illustrative) Ledger record, how
 * the answer is checked, where it can be wrong and its sources. The study varies the band tint, the job number, the
 * banner and the figure. Every vertical measure is a multiple of the line height, so the bands sit under the lines.
 *
 * Still path: the banner and the listing are printed in full; the optional 'print' animation of the banner rows is CSS only.
 */
import type { CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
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
  band: string;
  year: number;
}

/** Per study: the job number (its place in the series), the banner, the printed job name, the band tint, the year of the source. */
const JOBS: Record<SimulationId, Job> = {
  'brunel-2000': { job: '0001', banner: 'B2000', name: 'BRUNEL-2000', band: '#cfe8d3', year: 2000 },
  'potjans-diesmann': { job: '0002', banner: 'PD14', name: 'PD14-FULL', band: '#d1e3ec', year: 2014 },
  'c-elegans': { job: '0003', banner: 'CE302', name: 'CE302-ENSEMBLE', band: '#e4e8c6', year: 1986 },
  'hh-dt-study': { job: '0004', banner: 'HHDT', name: 'HH-DT-SWEEP', band: '#cde6dc', year: 1952 },
  'neuromorphic-port': { job: '0005', banner: 'NMPORT', name: 'NM-PORT', band: '#e1daee', year: 2018 },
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
  const style = { '--lp-band': job.band } as CSSProperties;
  return (
    <AiPage id="simulation" style={style}>
      <div className="lp">
        <div className="lp-sheet">
          <div className="lp-feed lp-feed--a" aria-hidden="true" />
          <div className="lp-feed lp-feed--b" aria-hidden="true" />
          <article className="lp-page">
            <div className="lp-banner">
              <Banner text={job.banner} />
            </div>
            <p className="lp-line lp-fold">
              <span>
                {t('sim.lp.job', { defaultValue: 'JOB {{job}}  {{name}}', job: job.job, name: job.name })}
              </span>
              <span>
                {t('sim.lp.of', {
                  defaultValue: 'STUDY {{n}} OF {{total}}',
                  n: idx + 1,
                  total: all.length,
                })}
              </span>
            </p>
            <p className="lp-line">
              <Link to="/adaptive-intelligence/simulations" className="lp-link">
                {t('sim.back', { defaultValue: 'All simulations' })}
              </Link>
            </p>

            <section className="lp-sec" aria-labelledby="lp-q">
              <p className="lp-tag">{t('sim.lp.s1', { defaultValue: '1  QUESTION' })}</p>
              <h1 className="lp-h1" id="lp-q">
                {s.title}
              </h1>
              <p className="lp-r">{s.field}</p>
              <p className="lp-r lp-q-text">{s.question}</p>
              <p className="lp-r">{s.summary}</p>
            </section>

            <section className="lp-sec" aria-labelledby="lp-p">
              <p className="lp-tag" id="lp-p">
                {t('sim.lp.s2', { defaultValue: '2  PARAMETERS' })}
              </p>
              <dl className="lp-dl">
                {s.facts.map((f) => (
                  <div key={f.label} className="lp-r lp-fact">
                    <dt>{f.label}</dt>
                    <dd>{f.value}</dd>
                  </div>
                ))}
                <div className="lp-r lp-fact">
                  <dt>{t('sim.lp.year', { defaultValue: 'Year' })}</dt>
                  <dd>{job.year}</dd>
                </div>
              </dl>
            </section>

            <section className="lp-sec" aria-label={t('sim.figure', { defaultValue: 'Figure' })}>
              <p className="lp-tag">{t('sim.lp.s3', { defaultValue: '3  FIGURE 1' })}</p>
              <div className="lp-plot">
                <StudyFigure id={id} />
              </div>
              <p className="lp-r lp-cap">
                <FigureCaption id={id} />
              </p>
            </section>

            <section className="lp-sec" aria-labelledby="lp-steps">
              <p className="lp-tag" id="lp-steps">
                {t('sim.lp.s4', { defaultValue: '4  WHAT THE EMULATOR DOES' })}
              </p>
              <ol className="lp-steps">
                {s.steps.map((st, i) => (
                  <li key={st.name} className="lp-r lp-step">
                    <span className="lp-step-n">{t('sim.lp.step', { defaultValue: 'STEP {{n}}', n: String(i + 1).padStart(2, '0') })}</span>
                    <span>
                      <strong>{st.name}.</strong> {st.detail}
                    </span>
                  </li>
                ))}
              </ol>
            </section>

            <section className="lp-sec" aria-labelledby="lp-led">
              <p className="lp-tag" id="lp-led">
                {t('sim.lp.s5', { defaultValue: '5  LEDGER RECORD' })}
              </p>
              <p className="lp-r lp-note">
                {t('sim.ledger.caption', { defaultValue: 'An illustrative entry (hashes shortened and invented)' })}
              </p>
              <pre className="lp-pre">{s.ledger}</pre>
            </section>

            <section className="lp-sec" aria-labelledby="lp-chk">
              <p className="lp-tag" id="lp-chk">
                {t('sim.lp.s6', { defaultValue: '6  CHECKS' })}
              </p>
              <h2 className="lp-h2">{t('sim.checks.title', { defaultValue: 'How it is checked' })}</h2>
              <p className="lp-r">{s.checks}</p>
              <h2 className="lp-h2">{t('sim.limits.title', { defaultValue: 'Where it can be wrong' })}</h2>
              <ul className="lp-list">
                {s.limits.map((l) => (
                  <li key={l} className="lp-r">
                    {l}
                  </li>
                ))}
              </ul>
            </section>

            <section className="lp-sec" aria-labelledby="lp-refs">
              <p className="lp-tag" id="lp-refs">
                {t('sim.lp.s7', { defaultValue: '7  SOURCES' })}
              </p>
              <h2 className="lp-h2">{t('sim.refs.title', { defaultValue: 'Sources' })}</h2>
              <ol className="lp-refs">
                {s.refs.map((rid) => {
                  const r = REFERENCES[rid];
                  return (
                    <li key={rid} className="lp-r" id={`ref-${rid}`}>
                      {r.authors} ({r.year}).{' '}
                      <a className="lp-link" href={r.url} rel="noopener noreferrer" target="_blank">
                        {r.title}
                      </a>
                      . {r.venue}.
                    </li>
                  );
                })}
              </ol>
            </section>

            <p className="lp-r lp-note">
              {t('sim.close.line', { defaultValue: 'A result you cannot re-run is an anecdote.' })}
            </p>
            <p className="lp-line lp-fold lp-end">
              {t('sim.lp.end', { defaultValue: '*** END OF JOB {{job}} ***', job: job.job })}
            </p>
            <nav className="lp-pager" aria-label={t('sim.pager', { defaultValue: 'More simulations' })}>
              {prev ? (
                <Link
                  to="/adaptive-intelligence/simulations/$simulation"
                  params={{ simulation: prev.id }}
                  className="lp-link"
                >
                  <span className="lp-pager-k">{t('pager.prev', { defaultValue: 'Previous' })}</span> {prev.title}
                </Link>
              ) : null}
              {next ? (
                <Link
                  to="/adaptive-intelligence/simulations/$simulation"
                  params={{ simulation: next.id }}
                  className="lp-link"
                >
                  <span className="lp-pager-k">{t('pager.next', { defaultValue: 'Next' })}</span> {next.title}
                </Link>
              ) : null}
              <Link to="/adaptive-intelligence/ledger" className="lp-link">
                <span className="lp-pager-k">{t('sim.lp.ledger', { defaultValue: 'See' })}</span>{' '}
                {t('sim.close.ledger', { defaultValue: 'How runs are recorded' })}
              </Link>
            </nav>
          </article>
        </div>
      </div>
    </AiPage>
  );
}
