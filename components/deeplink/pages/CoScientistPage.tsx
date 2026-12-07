/**
 * The co-scientist: the loop as a pinned orrery, then one worked example carried through all five movements. The
 * example is a real simulation (components/deeplink/math/kalman.ts) whose numbers the route loader computes once and
 * hands to the page; every number in the prose comes from that result, not from the copy.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { AgenticBuild, Flythrough, FlythroughSection } from '@/components/venture-fx';
import type { DriftResult } from '../math/kalman';
import { useLoop } from '../data/loop';
import { DriftFigure, KalmanFigure } from '../figures/figures';
import { LoopOrrery } from '../LoopOrrery';
import { CosineTuning, KalmanModel, KalmanSteps, MathBlock } from '../MathBlock';
import { usePageMotion } from '../motion/usePageMotion';
import { PlateFrame, roman } from '../ornament';
import { Cite, NextPlates, PageHero, References, SectionHead } from '../shared';

const ci = (v: { mean: number; lo: number; hi: number }) => `${v.mean.toFixed(2)} [${v.lo.toFixed(2)}, ${v.hi.toFixed(2)}]`;

function Step({ n, title, children }: { n: number; title: string; children: ReactNode }) {
  const { t } = useTranslation('c-deeplink');
  return (
    <FlythroughSection label={title} className="dl-fly-plane">
    <section className="dl-step dl-wrap" aria-labelledby={`dl-step-${n}`}>
      <div className="dl-step-mark" aria-hidden="true">
        {roman(n)}
      </div>
      <div className="dl-step-body">
        <p className="dl-sc dl-step-label">{t('co.step', { defaultValue: 'Movement {{n}} of the example', n: roman(n) })}</p>
        <h3 id={`dl-step-${n}`} className="dl-step-title">
          {title}
        </h3>
        {children}
      </div>
    </section>
    </FlythroughSection>
  );
}

export function CoScientistPage({ drift }: { drift: DriftResult }) {
  const { t } = useTranslation('c-deeplink');
  const loop = useLoop();
  const scope = usePageMotion<HTMLDivElement>();
  const p = drift.protocol;
  const last = p.days - 1;
  const supported = drift.lastDayGain.lo > 0.2;
  const protocolRows: [string, string][] = [
    [t('co.proto.days', { defaultValue: 'Simulated days' }), String(p.days)],
    [t('co.proto.units', { defaultValue: 'Recorded units' }), String(p.units)],
    [t('co.proto.seeds', { defaultValue: 'Independent simulated populations (seeds)' }), String(p.seeds)],
    [t('co.proto.bin', { defaultValue: 'Bin width' }), `${p.dt * 1000} ms`],
    [t('co.proto.calib', { defaultValue: 'Calibration block per day' }), `${p.minutes * 60} s`],
    [t('co.proto.eval', { defaultValue: 'Evaluation block per day (never overlapping calibration)' }), `${p.minutes * 60} s`],
    [t('co.proto.drift', { defaultValue: 'Nightly drift of preferred direction (s.d.)' }), `${p.pdDriftDeg}°`],
    [t('co.proto.turnover', { defaultValue: 'Nightly unit turnover' }), `${Math.round(p.turnover * 100)}%`],
    [t('co.proto.metric', { defaultValue: 'Primary metric' }), t('co.proto.metric-v', { defaultValue: 'Velocity R² on the evaluation block, day 10' })],
  ];

  return (
    <div ref={scope} className="dl-page dl-co">
      <PageHero
        plate={t('co.plate', { defaultValue: 'Plate II' })}
        label={t('co.label', { defaultValue: 'The research programme' })}
        title={t('co.title', { defaultValue: 'The co-scientist' })}
        lede={t('co.lede', {
          defaultValue:
            'RMH Deeplink works in a loop of five movements: hypothesis, protocol, simulation, analysis, report. A human chooses the question, approves the protocol and signs the report. Below the loop, one experiment is carried through all five.',
        })}
      />

      <LoopOrrery stages={loop} pinned />

      <section className="dl-section dl-wrap" aria-labelledby="dl-example-title">
        <SectionHead
          id="dl-example-title"
          label={t('co.example-label', { defaultValue: 'A worked example' })}
          title={t('co.example-title', { defaultValue: 'Does a decoder survive ten days of drift?' })}
        />
        <p className="dl-lede dl-rise">
          {t('co.example-lede', {
            defaultValue:
              'Recorded neurons change from day to day: tuning shifts, units appear and disappear (Chestek et al. 2011; Perge et al. 2013). A decoder fitted once will degrade. The question a lab might bring is how much, and whether a short daily recalibration is enough. Everything here is simulated; no person or animal is involved.',
          })}
        </p>
      </section>

      <Flythrough
        enterLabel={t('co.fly-on', { defaultValue: 'Fly through the five movements' })}
        exitLabel={t('co.fly-off', { defaultValue: 'Back to the page' })}
        navLabel={t('co.fly-nav', { defaultValue: 'Movements' })}
        toggleClassName="dl-button-line"
      >
      <Step n={1} title={t('co.s1.title', { defaultValue: 'Hypothesis' })}>
        <PlateFrame className="dl-claim dl-rise">
          <p className="dl-claim-text">
            {t('co.s1.claim', {
              defaultValue:
                'A Kalman velocity decoder refitted each day on {{secs}} s of calibration data will beat the same decoder fixed after day 1 by more than 0.2 in held-out velocity R² on day {{days}}.',
              secs: p.minutes * 60,
              days: p.days,
            })}
          </p>
          <p className="dl-claim-refute">
            <span className="dl-sc">{t('co.s1.refute-label', { defaultValue: 'Refuted if' })}</span>{' '}
            {t('co.s1.refute', { defaultValue: 'the lower end of the 95% interval on the day-{{days}} difference is at or below 0.2.', days: p.days })}
          </p>
        </PlateFrame>
        <p>
          {t('co.s1.why', {
            defaultValue:
              'The threshold is chosen before the simulation runs and written into the protocol. Without it, any difference could be called a win after the fact.',
          })}
        </p>
      </Step>

      <Step n={2} title={t('co.s2.title', { defaultValue: 'Protocol' })}>
        <p>
          {t('co.s2.model', {
            defaultValue:
              'Each simulated unit fires as a Poisson process whose rate is cosine-tuned to the intended velocity (Georgopoulos et al. 1986). The decoder is the standard linear-Gaussian state-space model with velocity as the state (Wu et al. 2006), fitted by least squares; the filter is Kalman’s (1960).',
          })}{' '}
          <Cite id="georgopoulos1986" /> · <Cite id="wu2006" /> · <Cite id="kalman1960" />
        </p>
        <MathBlock
          label={t('co.eq.tuning', { defaultValue: 'Cosine tuning: firing rate as a function of velocity' })}
          caption={t('co.eq.tuning-cap', {
            defaultValue: 'Unit i fires at baseline bᵢ plus a gain mᵢ times the projection of velocity v on its preferred direction dᵢ.',
          })}
        >
          <CosineTuning />
        </MathBlock>
        <MathBlock
          label={t('co.eq.model', { defaultValue: 'The state-space model' })}
          caption={t('co.eq.model-cap', {
            defaultValue: 'State xₜ (velocity) evolves linearly with Gaussian noise; binned counts yₜ are a linear Gaussian function of it.',
          })}
        >
          <KalmanModel />
        </MathBlock>
        <MathBlock
          label={t('co.eq.steps', { defaultValue: 'Kalman predict and update' })}
          caption={t('co.eq.steps-cap', { defaultValue: 'Predict from the dynamics, then correct by the gain-weighted innovation.' })}
        >
          <KalmanSteps />
        </MathBlock>
        <div className="dl-table-wrap dl-rise">
          <table className="dl-table">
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
        <p>
          {t('co.s2.drift', {
            defaultValue:
              'The drift model (a random walk on preferred direction plus replacement of units) is an assumption, chosen to be simple and stated plainly. A lab would fit its parameters to its own recordings before believing the answer.',
          })}
        </p>
      </Step>

      <Step n={3} title={t('co.s3.title', { defaultValue: 'Simulation' })}>
        <p>
          {t('co.s3.sanity', {
            defaultValue:
              'First, a sanity check: on a single simulated session with no drift, does the fitting code recover velocity at all? It does, well short of perfectly, which is what Poisson noise on a few dozen units should give.',
          })}
        </p>
        <KalmanFigure n="II.1" />
        <p>
          {t('co.s3.run', {
            defaultValue:
              'Then the protocol itself: {{seeds}} independent populations, {{days}} days each, both decoders scored on the same evaluation blocks.',
            seeds: p.seeds,
            days: p.days,
          })}
        </p>
        <DriftFigure n="II.2" result={drift} />
      </Step>

      <Step n={4} title={t('co.s4.title', { defaultValue: 'Analysis' })}>
        <dl className="dl-results dl-rise">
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
            <dt>{t('co.s4.gain', { defaultValue: 'Day {{d}} difference, paired by population', d: p.days })}</dt>
            <dd>{ci(drift.lastDayGain)}</dd>
          </div>
        </dl>
        <p>
          {t('co.s4.note', {
            defaultValue:
              'Mean held-out R² with 95% t intervals over the {{seeds}} populations. The audit checks that calibration and evaluation blocks never overlap, that the day-1 decoder never sees later days, and that both decoders are scored on identical samples.',
            seeds: p.seeds,
          })}
        </p>
        <p className="dl-verdict dl-rise">
          {supported
            ? t('co.s4.supported', { defaultValue: 'Verdict: the hypothesis survives its own refutation test in this simulation.' })
            : t('co.s4.refuted', { defaultValue: 'Verdict: the hypothesis is refuted by its own test in this simulation.' })}
        </p>
      </Step>

      <Step n={5} title={t('co.s5.title', { defaultValue: 'Report' })}>
        <AgenticBuild
          agents={[
            { name: t('co.agent-writer', { defaultValue: 'Drafter' }), color: '#d9b65c', ink: '#2b1e10' },
            { name: t('co.agent-auditor', { defaultValue: 'Auditor' }), color: '#e0566a', ink: '#2b1e10' },
            { name: t('co.agent-sim', { defaultValue: 'Simulator' }), color: '#7f9bf0', ink: '#050b24' },
          ]}
        >
        <div data-fx-build="">
        <PlateFrame className="dl-abstract dl-rise">
          <p className="dl-sc">{t('co.s5.abstract-label', { defaultValue: 'Draft abstract, for a human author to edit' })}</p>
          <p>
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
        </PlateFrame>
        </div>
        <h4 className="dl-sc" data-fx-build="">{t('co.s5.limits-title', { defaultValue: 'Limitations it writes in, unprompted' })}</h4>
        <ul className="dl-limits" data-fx-build="">
          <li>{t('co.s5.limit-1', { defaultValue: 'Five simulated populations are not five people. The intervals describe simulation variance only.' })}</li>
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
          <li>{t('co.s5.limit-4', { defaultValue: 'R² rewards matching velocity traces; it is not task success, which a real study would also measure.' })}</li>
        </ul>
        <p data-fx-build="">
          <span className="dl-sc">{t('co.s5.next-label', { defaultValue: 'Next hypothesis' })}</span>{' '}
          {t('co.s5.next', {
            defaultValue:
              'How short can the daily calibration block be before the gain disappears? The same protocol, with block length as the factor, answers it before anyone spends a minute of a participant’s time.',
          })}
        </p>
        </AgenticBuild>
      </Step>
      </Flythrough>

      <div className="dl-wrap">
        <References
          title={t('co.refs', { defaultValue: 'References for this plate' })}
          ids={['georgopoulos1986', 'kalman1960', 'wu2006', 'chestek2011', 'perge2013', 'cunningham2011', 'jarosiewicz2015', 'degenhart2020', 'gilja2012']}
        />
      </div>

      <NextPlates
        links={[
          {
            to: '/deeplink/capabilities/calibration-drift',
            label: t('co.next-drift', { defaultValue: 'Calibration and drift' }),
            line: t('co.next-drift-line', { defaultValue: 'The capability this example exercises.' }),
          },
          {
            to: '/deeplink/methods',
            label: t('co.next-methods', { defaultValue: 'Methods' }),
            line: t('co.next-methods-line', { defaultValue: 'Splits, chance levels and intervals, in general.' }),
          },
          {
            to: '/deeplink/instrument',
            label: t('co.next-instrument', { defaultValue: 'The instrument' }),
            line: t('co.next-instrument-line', { defaultValue: 'Compute transfer rates and noise floors yourself.' }),
          },
        ]}
      />
    </div>
  );
}
