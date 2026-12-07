/**
 * Method and validation: what "a simulation matches" can mean, the statistics
 * used, how numerical error is separated from model error, and the failure modes
 * the Emulator looks for.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, PunchCard } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';

export default function MethodPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const levels = [
    {
      id: 'bits',
      n: 'I',
      title: t('method.l.bits.title', { defaultValue: 'Bit-exact' }),
      body: t('method.l.bits.body', {
        defaultValue:
          'Every output hash matches. Possible only with the same code, the same arithmetic and the same order of operations. It is the right test for a software change that should not change results.',
      }),
    },
    {
      id: 'spikes',
      n: 'II',
      title: t('method.l.spikes.title', { defaultValue: 'Spike-time agreement' }),
      body: t('method.l.spikes.body', {
        defaultValue:
          'Individual spikes land within a tolerance of the reference. It holds for a short time and then fails in chaotic networks, however accurate the integrator, so it cannot be the test for a long run.',
      }),
    },
    {
      id: 'stats',
      n: 'III',
      title: t('method.l.stats.title', { defaultValue: 'Statistical agreement' }),
      body: t('method.l.stats.body', {
        defaultValue:
          'Distributions of rates, irregularity and correlations agree with the reference within a tolerance fixed in advance. This is what “the simulations match” means for network models, and what the Emulator reports.',
      }),
    },
  ];
  const stats = [
    {
      k: t('method.s.rate', { defaultValue: 'Rate' }),
      v: t('method.s.rate.v', {
        defaultValue: 'Mean and distribution of firing rate per population, after discarding the transient.',
      }),
    },
    {
      k: t('method.s.cv', { defaultValue: 'Irregularity' }),
      v: t('method.s.cv.v', {
        defaultValue:
          'Coefficient of variation of inter-spike intervals; near 1 for Poisson-like firing, near 0 for clock-like.',
      }),
    },
    {
      k: t('method.s.corr', { defaultValue: 'Correlation' }),
      v: t('method.s.corr.v', {
        defaultValue:
          'Pairwise spike-count correlation over a window, and the population-rate spectrum, which shows oscillations.',
      }),
    },
    {
      k: t('method.s.dist', { defaultValue: 'Distance' }),
      v: t('method.s.dist.v', {
        defaultValue:
          'A two-sample distance between distributions, such as Kolmogorov–Smirnov or Wasserstein, with its value reported and its threshold set before the run.',
      }),
    },
    {
      k: t('method.s.ens', { defaultValue: 'Ensemble' }),
      v: t('method.s.ens.v', {
        defaultValue:
          'The same statistics over several seeds, so a difference can be compared with the spread that seeds alone produce.',
      }),
    },
  ];
  const failures = [
    t('method.f.1', {
      defaultValue: 'Transient mistaken for steady state: statistics measured while the network is still settling.',
    }),
    t('method.f.2', {
      defaultValue:
        'Time step too coarse: spike times shift by up to a step and, near threshold, rates drift. Caught by repeating at half the step.',
    }),
    t('method.f.3', {
      defaultValue:
        'A single seed taken as the answer: the sample variance of a small network can exceed the effect being claimed.',
    }),
    t('method.f.4', {
      defaultValue:
        'Finite-size effects: a miniature of a large network can sit in a different regime from the full one.',
    }),
    t('method.f.5', {
      defaultValue:
        'Unit and constant slips: a threshold in volts against a potential in millivolts. Caught by dimension checks in the plan.',
    }),
    t('method.f.6', {
      defaultValue:
        'Tuning to the test: parameters adjusted until a reference statistic matches, then that statistic offered as evidence. The Emulator records which statistics were used to fit and which were held out.',
    }),
  ];
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="VII"
        family="Probatio"
        title={t('method.hero.title', { defaultValue: 'Method and validation' })}
        line={t('method.hero.line', {
          defaultValue:
            'What it means for a simulation to “match”, which statistics we use, and the ways a simulation can look right and be wrong.',
        })}
        specimen={<Gear teeth={30} spokes={5} className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="levels-h">
        <div className="k-wrap">
          <PlateHead
            id="levels-h"
            plate="I"
            family="Gradus"
            title={t('method.levels.title', { defaultValue: 'Three kinds of agreement' })}
            lede={t('method.levels.lede', {
              defaultValue:
                'Only one of them is usually achievable for a spiking network, and it is the least intuitive.',
            })}
          />
          <div className="k-organ-grid" data-stagger="">
            {levels.map((l) => (
              <Frame as="article" key={l.id} className="k-organ">
                <p className="k-step-no">{l.n}</p>
                <h3 className="k-heading">{l.title}</h3>
                <p className="k-body">{l.body}</p>
              </Frame>
            ))}
          </div>
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="stats-h">
        <div className="k-wrap k-two">
          <div>
            <PlateHead
              id="stats-h"
              plate="II"
              family="Statistica"
              title={t('method.stats.title', { defaultValue: 'The statistics' })}
            />
            <dl className="k-facts" data-stagger="">
              {stats.map((s) => (
                <div key={s.k}>
                  <dt>{s.k}</dt>
                  <dd>{s.v}</dd>
                </div>
              ))}
            </dl>
          </div>
          <div>
            <PlateHead
              id="sep-h"
              plate="III"
              family="Error"
              title={t('method.sep.title', { defaultValue: 'Numerical error, then model error' })}
              lede={t('method.sep.lede', {
                defaultValue:
                  'A disagreement with a reference has two possible sources and they must be separated. First show that the numerics converge: halve the step and the answer should not move beyond tolerance. Only then is a remaining difference about the model.',
              })}
            />
            <p className="k-body" data-rise="">
              <Link
                to="/adaptive-intelligence/simulations/$simulation"
                params={{ simulation: 'hh-dt-study' }}
                className="k-link"
              >
                {t('method.sep.link', { defaultValue: 'See a step-size study computed from the equations' })}
              </Link>
            </p>
          </div>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="fail-h">
        <div className="k-wrap k-split">
          <div className="k-split-specimen" aria-hidden="true">
            <PunchCard text="validate" className="k-big-specimen" draw />
          </div>
          <div>
            <PlateHead
              id="fail-h"
              plate="IV"
              family="Errores"
              title={t('method.fail.title', { defaultValue: 'Failure modes we look for' })}
            />
            <ul className="k-limits" data-stagger="">
              {failures.map((f) => (
                <li key={f}>{f}</li>
              ))}
            </ul>
          </div>
        </div>
      </section>
      <ClosingBand
        line={t('method.close.line', { defaultValue: 'Agreement is a claim with a tolerance and a record.' })}
      >
        <Cta to="/adaptive-intelligence/ledger">{t('method.close.ledger', { defaultValue: 'See the record' })}</Cta>
        <Cta to="/adaptive-intelligence/open-problems" variant="line">
          {t('method.close.open', { defaultValue: 'What nobody knows yet' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
