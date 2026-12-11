/**
 * The co-scientist as a scholar's commonplace book open flat on the lapis: a wide two-page vellum spread, the loop drawn
 * in gilt above it, then one worked example entered in five movements, the protocol frozen before the result. The
 * example is a real simulation (components/deeplink/math/kalman.ts) whose numbers the route loader computes once and
 * hands to the page; every number in the prose and in the margin notes comes from that result, not from the copy. The
 * notes are in orpiment italic.
 */
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { DriftResult } from '../math/kalman';
import { useLoop } from '../data/loop';
import { DriftFigure, KalmanFigure } from '../figures/figures';
import { CosineTuning, KalmanModel, KalmanModelNarrow, KalmanSteps, MathBlock } from '../MathBlock';
import { RefList } from '../RefList';
import { DlLink, Sources } from '../shared';
import { Plate, TitleBand } from '../pieces';
import { CoScientistChip } from './CoScientistChip';

const ci = (v: { mean: number; lo: number; hi: number }) =>
  `${v.mean.toFixed(2)} [${v.lo.toFixed(2)}, ${v.hi.toFixed(2)}]`;
const ROMAN = ['I', 'II', 'III', 'IV', 'V'] as const;

/** A ruler-straight box with a hand's tremor: the same four corners, drawn twice with different small errors. */
function wobble(x: number, y: number, w: number, h: number, seed: number): string {
  let s = seed * 9301 + 49297;
  const j = () => {
    s = (s * 9301 + 49297) % 233280;
    return (s / 233280 - 0.5) * 3.2;
  };
  const pts = [
    [x + j(), y + j()],
    [x + w + j(), y + j()],
    [x + w + j(), y + h + j()],
    [x + j(), y + h + j()],
    [x + j() + 1, y + j() - 1],
  ] as const;
  return `M${pts.map((p) => `${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join('L')}`;
}

/** The loop: five boxes and four arrows, drawn on once. Decorative: the list under it carries the words. */
function LoopSketch({ names }: { names: string[] }) {
  const bw = 150;
  const gap = 56;
  const y = 14;
  const h = 64;
  return (
    <svg className="cs-sketch" viewBox="0 0 1000 110" aria-hidden="true" focusable="false">
      {names.map((n, k) => {
        const x = 6 + k * (bw + gap);
        return (
          <g key={n}>
            <path
              className="cs-draw"
              style={{ '--d': `${k * 130}ms` } as CSSProperties}
              d={wobble(x, y, bw, h, k + 3)}
              pathLength={1}
            />
            <path
              className="cs-draw cs-draw-2"
              style={{ '--d': `${k * 130 + 60}ms` } as CSSProperties}
              d={wobble(x, y, bw, h, k + 17)}
              pathLength={1}
            />
            <text x={x + 12} y={y + 22} className="cs-sk-n">
              {ROMAN[k]}
            </text>
            <text x={x + bw / 2} y={y + 46} textAnchor="middle" className="cs-sk-t">
              {n}
            </text>
            {k < names.length - 1 ? (
              <path
                className="cs-draw"
                style={{ '--d': `${k * 130 + 90}ms` } as CSSProperties}
                d={`M${x + bw + 6} ${y + h / 2}h${gap - 18}m-9 -6l9 6l-9 6`}
                pathLength={1}
              />
            ) : null}
          </g>
        );
      })}
    </svg>
  );
}

/** One line of the notebook: the entry on the page, and the pen's note in the margin beside it. */
function Row({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <div className="cs-row">
      <div className="cs-main">{children}</div>
      {note ? (
        <aside className="cs-note">
          <svg className="cs-arrow" viewBox="0 0 40 18" aria-hidden="true" focusable="false">
            <path d="M39 12C30 3 16 4 4 9m0 0 7-6M4 9l8 4" />
          </svg>
          <p>{note}</p>
        </aside>
      ) : null}
    </div>
  );
}

/** One page of an opening: the two pages of a spread each hold a column of the book, and an opening is read left page then right page. */
function Page({ children }: { children: ReactNode }) {
  return <div className="cs-page">{children}</div>;
}

function Opening({ children }: { children: ReactNode }) {
  return <div className="cs-opening">{children}</div>;
}

/** The rest of a movement on the facing page: no new heading, the same entry. */
function Continued({ children }: { children: ReactNode }) {
  return <div className="cs-cont">{children}</div>;
}

function Movement({ n, title, days, children }: { n: number; title: string; days: string; children: ReactNode }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <section className="cs-entry" aria-labelledby={`cs-m${n}`}>
      <header className="cs-entry-head">
        <p className="cs-entry-no">{t('cs.movement', { defaultValue: 'Movement {{n}}', n: ROMAN[n - 1] })}</p>
        <h3 id={`cs-m${n}`} className="cs-entry-title">
          {title}
        </h3>
        <p className="cs-date">{days}</p>
      </header>
      {children}
    </section>
  );
}

export function CoScientistPage({ drift }: { drift: DriftResult }) {
  const { t } = useTranslation('c-deeplink');
  const loop = useLoop();
  const p = drift.protocol;
  const last = p.days - 1;
  const supported = drift.lastDayGain.lo > 0.2;
  const protocolRows: [string, string][] = [
    [t('co.proto.days', { defaultValue: 'Simulated days' }), String(p.days)],
    [t('co.proto.units', { defaultValue: 'Recorded units' }), String(p.units)],
    [t('co.proto.seeds', { defaultValue: 'Independent simulated populations (seeds)' }), String(p.seeds)],
    [t('co.proto.bin', { defaultValue: 'Bin width' }), `${p.dt * 1000} ms`],
    [t('co.proto.calib', { defaultValue: 'Calibration block per day' }), `${p.minutes * 60} s`],
    [
      t('co.proto.eval', { defaultValue: 'Evaluation block per day (never overlapping calibration)' }),
      `${p.minutes * 60} s`,
    ],
    [t('co.proto.drift', { defaultValue: 'Nightly drift of preferred direction (s.d.)' }), `${p.pdDriftDeg}°`],
    [t('co.proto.turnover', { defaultValue: 'Nightly unit turnover' }), `${Math.round(p.turnover * 100)}%`],
    [
      t('co.proto.metric', { defaultValue: 'Primary metric' }),
      t('co.proto.metric-v', { defaultValue: 'Velocity R² on the evaluation block, day 10' }),
    ],
  ];
  const before = t('cs.day.before', { defaultValue: 'Simulated day 0, before any data' });

  return (
    <div className="cs">
      <CoScientistChip />
      <TitleBand
        className="cs-band"
        size="lg"
        align="center"
        eyebrow={t('cs.eyebrow-2', { defaultValue: 'Commonplace book · one worked example · all simulated' })}
        title={t('co.title', { defaultValue: 'The co-scientist' })}
        lede={t('co.lede', {
          defaultValue:
            'RMH Deeplink works in a loop of five movements: hypothesis, protocol, simulation, analysis, report. A human chooses the question, approves the protocol and signs the report. Below the loop, one experiment is carried through all five.',
        })}
      >
        <LoopSketch names={loop.map((s) => s.name)} />
      </TitleBand>

      <Plate className="cs-spread">
        <Opening>
          <Page>
            <section className="cs-loop" aria-labelledby="cs-loop-h">
              <h2 id="cs-loop-h" className="cs-h2">
                {t('cs.loop-title', { defaultValue: 'The loop, in the margin' })}
              </h2>
              <ol className="cs-loop-list">
                {loop.map((s, k) => (
                  <li key={s.id}>
                    <Row
                      note={
                        <>
                          <span className="cs-human">{t('cs.human', { defaultValue: 'A human:' })}</span> {s.human}
                        </>
                      }
                    >
                      <p className="cs-loop-n">{ROMAN[k]}</p>
                      <h3 className="cs-loop-name">{s.name}</h3>
                      <p className="cs-loop-line">{s.line}</p>
                      <p className="cs-p">{s.detail}</p>
                    </Row>
                  </li>
                ))}
              </ol>
            </section>
          </Page>
          <Page>
            <section className="cs-example" aria-labelledby="example">
              <figure className="cs-frontis">
                <img
                  src="/deeplink/dente-scholars-560.webp"
                  srcSet="/deeplink/dente-scholars-560.webp 560w, /deeplink/dente-scholars-1120.webp 1120w"
                  sizes="(min-width: 1100px) 280px, 306px"
                  suppressHydrationWarning
                  width={560}
                  height={714}
                  loading="lazy"
                  decoding="async"
                  alt={t('co.frontis-alt', {
                    defaultValue:
                      'Engraving of scholars gathered around an open book, one holding an armillary sphere aloft',
                  })}
                />
                <figcaption>
                  {t('co.frontis-credit', {
                    defaultValue:
                      'Marco Dente, after Francesco Salviati: scholars around an open book. The Metropolitan Museum of Art, CC0.',
                  })}
                </figcaption>
              </figure>
              <h2 id="example" className="cs-h2">
                {t('co.example-title', { defaultValue: 'Does a decoder survive ten days of drift?' })}
              </h2>
              <p className="cs-label">{t('co.example-label', { defaultValue: 'A worked example' })}</p>
              <p className="cs-lede cs-lede-2">
                {t('co.example-lede', {
                  defaultValue:
                    'Recorded neurons change from day to day: tuning shifts, units appear and disappear (Chestek et al. 2011; Perge et al. 2013). A decoder fitted once will degrade. The question a lab might bring is how much, and whether a short daily recalibration is enough. Everything here is simulated; no person or animal is involved.',
                })}
              </p>

              <Movement n={1} title={t('co.s1.title', { defaultValue: 'Hypothesis' })} days={before}>
                <Row
                  note={t('cs.n.threshold', {
                    defaultValue:
                      'The 0.2 is written down now, before anything runs. Otherwise any gap can be called a win.',
                  })}
                >
                  <blockquote className="cs-claim">
                    <p className="cs-claim-text">
                      {t('co.s1.claim', {
                        defaultValue:
                          'A Kalman velocity decoder refitted each day on {{secs}} s of calibration data will beat the same decoder fixed after day 1 by more than 0.2 in held-out velocity R² on day {{days}}.',
                        secs: p.minutes * 60,
                        days: p.days,
                      })}
                    </p>
                    <p className="cs-claim-refute">
                      <span className="cs-label">{t('co.s1.refute-label', { defaultValue: 'Refuted if' })}</span>{' '}
                      {t('co.s1.refute', {
                        defaultValue:
                          'the lower end of the 95% interval on the day-{{days}} difference is at or below 0.2.',
                        days: p.days,
                      })}
                    </p>
                  </blockquote>
                </Row>
                <Row>
                  <p className="cs-p">
                    {t('co.s1.why', {
                      defaultValue:
                        'The threshold is chosen before the simulation runs and written into the protocol. Without it, any difference could be called a win after the fact.',
                    })}
                  </p>
                </Row>
              </Movement>
            </section>
          </Page>
        </Opening>

        <Opening>
          <Page>
            <Movement n={2} title={t('co.s2.title', { defaultValue: 'Protocol' })} days={before}>
              <Row>
                <p className="cs-p">
                  {t('co.s2.model', {
                    defaultValue:
                      'Each simulated unit fires as a Poisson process whose rate is cosine-tuned to the intended velocity (Georgopoulos et al. 1986). The decoder is the standard linear-Gaussian state-space model with velocity as the state (Wu et al. 2006), fitted by least squares; the filter is Kalman’s (1960).',
                  })}
                </p>
                <Sources ids={['georgopoulos1986', 'wu2006', 'kalman1960']} />
              </Row>
              <Row>
                <MathBlock
                  label={t('co.eq.tuning', { defaultValue: 'Cosine tuning: firing rate as a function of velocity' })}
                  caption={t('co.eq.tuning-cap', {
                    defaultValue:
                      'Unit i fires at baseline bᵢ plus a gain mᵢ times the projection of velocity v on its preferred direction dᵢ.',
                  })}
                >
                  <CosineTuning />
                </MathBlock>
              </Row>
              <Row>
                <MathBlock
                  label={t('co.eq.model', { defaultValue: 'The state-space model' })}
                  narrow={<KalmanModelNarrow />}
                  caption={t('co.eq.model-cap', {
                    defaultValue:
                      'State xₜ (velocity) evolves linearly with Gaussian noise; binned counts yₜ are a linear Gaussian function of it.',
                  })}
                >
                  <KalmanModel />
                </MathBlock>
              </Row>
              <Row>
                <MathBlock
                  label={t('co.eq.steps', { defaultValue: 'Kalman predict and update' })}
                  caption={t('co.eq.steps-cap', {
                    defaultValue: 'Predict from the dynamics, then correct by the gain-weighted innovation.',
                  })}
                >
                  <KalmanSteps />
                </MathBlock>
              </Row>
            </Movement>
          </Page>
          <Page>
            <Continued>
              <Row
                note={t('cs.n.seeds', {
                  defaultValue: 'n = {{n}} seeds. Five populations are not five people.',
                  n: p.seeds,
                })}
              >
                <div className="dl-table-wrap">
                  <table className="dl-table cs-table">
                    <caption>{t('co.proto.caption', { defaultValue: 'The frozen protocol' })}</caption>
                    <tbody>
                      {protocolRows.map(([k, v]) => (
                        <tr key={k}>
                          <th scope="row">{k}</th>
                          <td>{v}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </Row>
              <Row>
                <p className="cs-p">
                  {t('co.s2.drift', {
                    defaultValue:
                      'The drift model (a random walk on preferred direction plus replacement of units) is an assumption, chosen to be simple and stated plainly. A lab would fit its parameters to its own recordings before believing the answer.',
                  })}
                </p>
              </Row>
            </Continued>
          </Page>
        </Opening>

        <Opening>
          <Page>
            <Movement
              n={3}
              title={t('co.s3.title', { defaultValue: 'Simulation' })}
              days={t('cs.day.run', { defaultValue: 'Simulated days 1 to {{days}}', days: p.days })}
            >
              <Row>
                <p className="cs-p">
                  {t('co.s3.sanity', {
                    defaultValue:
                      'First, a sanity check: on a single simulated session with no drift, does the fitting code recover velocity at all? It does, well short of perfectly, which is what Poisson noise on a few dozen units should give.',
                  })}
                </p>
              </Row>
              <Row>
                <KalmanFigure n="II.1" />
              </Row>
            </Movement>
          </Page>
          <Page>
            <Continued>
              <Row>
                <p className="cs-p">
                  {t('co.s3.run', {
                    defaultValue:
                      'Then the protocol itself: {{seeds}} independent populations, {{days}} days each, both decoders scored on the same evaluation blocks.',
                    seeds: p.seeds,
                    days: p.days,
                  })}
                </p>
              </Row>
              <Row
                note={t('cs.n.fell', {
                  defaultValue: 'Fixed after day 1: {{from}} to {{to}} by day {{days}}. Refitted: {{rn}}.',
                  from: drift.fixed[0]!.mean.toFixed(2),
                  to: drift.fixed[last]!.mean.toFixed(2),
                  rn: drift.recalibrated[last]!.mean.toFixed(2),
                  days: p.days,
                })}
              >
                <DriftFigure n="II.2" result={drift} />
              </Row>
            </Continued>
          </Page>
        </Opening>

        <Opening>
          <Page>
            <Movement
              n={4}
              title={t('co.s4.title', { defaultValue: 'Analysis' })}
              days={t('cs.day.last', { defaultValue: 'Simulated day {{days}}', days: p.days })}
            >
              <Row
                note={t('cs.n.gain', {
                  defaultValue: 'gain on day {{days}} = {{gain}}',
                  days: p.days,
                  gain: ci(drift.lastDayGain),
                })}
              >
                <dl className="cs-results">
                  <div>
                    <dt>{t('co.s4.day1', { defaultValue: 'Day 1, both decoders (identical by construction)' })}</dt>
                    <dd>{ci(drift.fixed[0]!)}</dd>
                  </div>
                  <div>
                    <dt>{t('co.s4.fixed', { defaultValue: 'Day {{d}}, fixed after day 1', d: p.days })}</dt>
                    <dd>{ci(drift.fixed[last]!)}</dd>
                  </div>
                  <div>
                    <dt>{t('co.s4.recal', { defaultValue: 'Day {{d}}, refitted each day', d: p.days })}</dt>
                    <dd>{ci(drift.recalibrated[last]!)}</dd>
                  </div>
                  <div>
                    <dt>
                      {t('co.s4.gain', { defaultValue: 'Day {{d}} difference, paired by population', d: p.days })}
                    </dt>
                    <dd>{ci(drift.lastDayGain)}</dd>
                  </div>
                </dl>
              </Row>
              <Row>
                <p className="cs-p">
                  {t('co.s4.note', {
                    defaultValue:
                      'Mean held-out R² with 95% t intervals over the {{seeds}} populations. The audit checks that calibration and evaluation blocks never overlap, that the day-1 decoder never sees later days, and that both decoders are scored on identical samples.',
                    seeds: p.seeds,
                  })}
                </p>
              </Row>
              <Row>
                <p className="cs-verdict" data-supported={supported}>
                  <span className="cs-verdict-mark" aria-hidden="true">
                    {supported ? '✓' : '✗'}
                  </span>
                  {supported
                    ? t('co.s4.supported', {
                        defaultValue: 'Verdict: the hypothesis survives its own refutation test in this simulation.',
                      })
                    : t('co.s4.refuted', {
                        defaultValue: 'Verdict: the hypothesis is refuted by its own test in this simulation.',
                      })}
                </p>
              </Row>
            </Movement>
          </Page>
          <Page>
            <Movement
              n={5}
              title={t('co.s5.title', { defaultValue: 'Report' })}
              days={t('cs.day.last', { defaultValue: 'Simulated day {{days}}', days: p.days })}
            >
              <Row>
                <div className="cs-abstract">
                  <p className="cs-label">
                    {t('co.s5.abstract-label', { defaultValue: 'Draft abstract, for a human author to edit' })}
                  </p>
                  <p className="cs-p">
                    {t('co.s5.abstract', {
                      defaultValue:
                        'In a simulation of {{units}} cosine-tuned units with nightly tuning drift and unit turnover, a Kalman velocity decoder fixed after day 1 fell from R² {{d1}} to {{dn}} by day {{days}}. Refitting on {{secs}} s of data each day held R² at {{rn}}; the paired difference on day {{days}} was {{gain}} (95% CI over {{seeds}} simulated populations). The result depends on the drift model, which was assumed rather than measured.',
                      units: p.units,
                      d1: drift.fixed[0]!.mean.toFixed(2),
                      dn: drift.fixed[last]!.mean.toFixed(2),
                      rn: drift.recalibrated[last]!.mean.toFixed(2),
                      gain: ci(drift.lastDayGain),
                      secs: p.minutes * 60,
                      days: p.days,
                      seeds: p.seeds,
                    })}
                  </p>
                </div>
              </Row>
              <Row>
                <h4 className="cs-label cs-label-h">
                  {t('co.s5.limits-title', { defaultValue: 'Limitations it writes in, unprompted' })}
                </h4>
                <ul className="cs-limits">
                  <li>
                    {t('co.s5.limit-1', {
                      defaultValue:
                        'Five simulated populations are not five people. The intervals describe simulation variance only.',
                    })}
                  </li>
                  <li>
                    {t('co.s5.limit-2', {
                      defaultValue:
                        'This is open-loop decoding of known velocities. In closed loop the user adapts to the decoder and the decoder’s errors change what the user does (Cunningham et al. 2011); the offline ranking may not hold.',
                    })}
                  </li>
                  <li>
                    {t('co.s5.limit-3', {
                      defaultValue:
                        'Daily recalibration costs the user time. Methods that recalibrate without interrupting use, or align a stable latent space across days, are the comparison a real study would need (Jarosiewicz et al. 2015; Degenhart et al. 2020).',
                    })}
                  </li>
                  <li>
                    {t('co.s5.limit-4', {
                      defaultValue:
                        'R² rewards matching velocity traces; it is not task success, which a real study would also measure.',
                    })}
                  </li>
                </ul>
              </Row>
              <Row note={t('cs.n.sign', { defaultValue: 'A human signs here. No draft leaves without one.' })}>
                <p className="cs-p">
                  <span className="cs-label">{t('co.s5.next-label', { defaultValue: 'Next hypothesis' })}</span>{' '}
                  {t('co.s5.next', {
                    defaultValue:
                      'How short can the daily calibration block be before the gain disappears? The same protocol, with block length as the factor, answers it before anyone spends a minute of a participant’s time.',
                  })}
                </p>
                <p className="cs-witness" aria-hidden="true">
                  <span>{t('cs.signed', { defaultValue: 'Signed' })}</span>
                  <span>{t('cs.witnessed', { defaultValue: 'Witnessed' })}</span>
                </p>
              </Row>
            </Movement>
          </Page>
        </Opening>

        <RefList
          className="cs-refs"
          title={t('co.refs', { defaultValue: 'References for this plate' })}
          ids={[
            'georgopoulos1986',
            'kalman1960',
            'wu2006',
            'chestek2011',
            'perge2013',
            'cunningham2011',
            'jarosiewicz2015',
            'degenhart2020',
            'gilja2012',
          ]}
        />
      </Plate>

      <div className="cs-foot">
        <nav className="cs-next" aria-label={t('cs.next-label', { defaultValue: 'Where to go next' })}>
          <DlLink to="/deeplink/capabilities/calibration-drift" className="cs-next-link">
            <span className="cs-next-k">{t('co.next-drift', { defaultValue: 'Calibration and drift' })}</span>
            <span className="cs-next-v">
              {t('co.next-drift-line', { defaultValue: 'The capability this example exercises.' })}
            </span>
          </DlLink>
          <DlLink to="/deeplink/methods" className="cs-next-link">
            <span className="cs-next-k">{t('co.next-methods', { defaultValue: 'Methods' })}</span>
            <span className="cs-next-v">
              {t('co.next-methods-line', { defaultValue: 'Splits, chance levels and intervals, in general.' })}
            </span>
          </DlLink>
          <DlLink to="/deeplink/instrument" className="cs-next-link">
            <span className="cs-next-k">{t('co.next-instrument', { defaultValue: 'The instrument' })}</span>
            <span className="cs-next-v">
              {t('co.next-instrument-line', { defaultValue: 'Compute transfer rates and noise floors yourself.' })}
            </span>
          </DlLink>
        </nav>
      </div>
    </div>
  );
}
