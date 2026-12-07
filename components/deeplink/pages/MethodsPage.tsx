/**
 * Methods: the pipeline from electrode to report, one engraved section per stage, each with the formulas and figures
 * it uses and the mistakes the co-scientist looks for. Computational and high level throughout.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { CitationId } from '../data/citations';
import { AliasFigure, ChanceFigure, IntervalFigure, OscilloscopeFigure } from '../figures/figures';
import { MathBlock, MedianNoise, QuantisationSnr, RSquared, SnrDb, WilsonInterval } from '../MathBlock';
import { usePageMotion } from '../motion/usePageMotion';
import { roman } from '../ornament';
import { Cite, NextPlates, PageHero, References, SectionHead } from '../shared';

function Stage({
  n,
  id,
  label,
  title,
  children,
  cites,
}: {
  n: number;
  id: string;
  label: string;
  title: string;
  children: ReactNode;
  cites: CitationId[];
}) {
  return (
    <section className="dl-section dl-wrap dl-method" aria-labelledby={id}>
      <SectionHead id={id} label={`${roman(n)} · ${label}`} title={title} />
      <div className="dl-method-body">{children}</div>
      <p className="dl-method-cites">
        {cites.map((c, i) => (
          <span key={c}>
            {i ? ' · ' : ''}
            <Cite id={c} />
          </span>
        ))}
      </p>
    </section>
  );
}

export function MethodsPage() {
  const { t } = useTranslation('c-deeplink');
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-methods">
      <PageHero
        plate={t('methods.plate', { defaultValue: 'Plate VI' })}
        label={t('methods.label', { defaultValue: 'From electrode to error bar' })}
        title={t('methods.title', { defaultValue: 'Methods' })}
        lede={t('methods.lede', {
          defaultValue:
            'The computational pipeline of an intracortical interface, stage by stage, with the formula each stage rests on and the mistakes the co-scientist checks for. It describes signals and software only.',
        })}
      />

      <Stage
        n={1}
        id="dl-m-acq"
        label={t('methods.acq.label', { defaultValue: 'Acquisition' })}
        title={t('methods.acq.title', { defaultValue: 'What the amplifier sees' })}
        cites={['buzsaki2012', 'ludwig2009', 'shannon1949', 'jun2017']}
      >
        <p className="dl-rise">
          {t('methods.acq.p1', {
            defaultValue:
              'An electrode records the summed extracellular potential near its tip: action potentials of nearby neurons in the spike band (roughly 300 Hz to several kHz), slower local field potentials below that, and noise from the electrode, the amplifier and the environment. Referencing choices matter; subtracting the common average across channels removes shared interference.',
          })}
        </p>
        <MathBlock label={t('methods.eq.snr', { defaultValue: 'Signal-to-noise ratio in decibels' })}>
          <SnrDb />
        </MathBlock>
        <MathBlock
          label={t('methods.eq.quant', { defaultValue: 'Ideal quantisation SNR of an N-bit converter' })}
          caption={t('methods.eq.quant-cap', { defaultValue: 'For a full-scale sine wave; real converters fall short of it.' })}
        >
          <QuantisationSnr />
        </MathBlock>
        <AliasFigure n="VI.1" />
      </Stage>

      <Stage
        n={2}
        id="dl-m-detect"
        label={t('methods.detect.label', { defaultValue: 'Detection and sorting' })}
        title={t('methods.detect.title', { defaultValue: 'From voltage to events' })}
        cites={['quiroga2004', 'rey2015', 'pachitariu2016', 'buccino2020', 'stevenson2011']}
      >
        <p className="dl-rise">
          {t('methods.detect.p1', {
            defaultValue:
              'Spikes are detected where the band-passed signal crosses a threshold set at a multiple of the noise. The noise is estimated from the median absolute value, which large spikes barely move, rather than the standard deviation, which they inflate. Sorting then assigns detected waveforms to putative neurons by their shape; many interfaces skip it and decode from threshold crossings per channel.',
          })}
        </p>
        <MathBlock label={t('methods.eq.mad', { defaultValue: 'Robust noise estimate' })}>
          <MedianNoise />
        </MathBlock>
        <OscilloscopeFigure n="VI.2" />
        <p className="dl-rise">
          {t('methods.detect.p2', {
            defaultValue:
              'Sorters disagree with each other on the same data, so the co-scientist reports which sorter and settings produced the units, and checks whether a conclusion survives a different sorter or none.',
          })}
        </p>
      </Stage>

      <Stage
        n={3}
        id="dl-m-decode"
        label={t('methods.decode.label', { defaultValue: 'Decoding' })}
        title={t('methods.decode.title', { defaultValue: 'From events to intent' })}
        cites={['serruya2002', 'wu2006', 'gilja2012', 'sussillo2012', 'pandarinath2018', 'glaser2020']}
      >
        <p className="dl-rise">
          {t('methods.decode.p1', {
            defaultValue:
              'Counts are binned (tens of milliseconds) and mapped to the variable of interest. Linear filters were the first to drive a cursor in real time; the Kalman filter adds a model of how the variable evolves; ReFIT retrains it on labels corrected towards the target; recurrent networks and latent-dynamics models learn non-linear structure at the cost of more data and less transparency.',
          })}
        </p>
        <MathBlock label={t('methods.eq.r2', { defaultValue: 'Coefficient of determination' })}>
          <RSquared />
        </MathBlock>
        <p className="dl-rise">
          {t('methods.decode.p2', {
            defaultValue:
              'R² is computed on held-out data and can be negative when a decoder does worse than predicting the mean. It is reported per axis or averaged, and the choice is stated.',
          })}
        </p>
      </Stage>

      <Stage
        n={4}
        id="dl-m-loop"
        label={t('methods.loop.label', { defaultValue: 'Closed loop' })}
        title={t('methods.loop.title', { defaultValue: 'When the user sees the output' })}
        cites={['taylor2002', 'carmena2003', 'cunningham2011', 'orsborn2014', 'shenoy2014']}
      >
        <p className="dl-rise">
          {t('methods.loop.p1', {
            defaultValue:
              'Once the decoded output is fed back to the user, the user corrects for the decoder’s errors and the brain’s activity adapts to the decoder. Offline accuracy then stops predicting online performance well. The co-scientist evaluates decoders with a simulated user in the loop before proposing any online comparison, and treats adaptation as part of the system rather than noise.',
          })}
        </p>
      </Stage>

      <Stage
        n={5}
        id="dl-m-eval"
        label={t('methods.eval.label', { defaultValue: 'Evaluation hygiene' })}
        title={t('methods.eval.title', { defaultValue: 'How results go wrong' })}
        cites={['kriegeskorte2009', 'combrisson2015', 'varoquaux2018', 'thompson2014', 'yuan2013']}
      >
        <ul className="dl-limits dl-rise">
          <li>
            {t('methods.eval.leak', {
              defaultValue:
                'Leakage: neighbouring time bins are correlated, so random splits within a session flatter a decoder. Split by session or by block, and say which.',
            })}
          </li>
          <li>
            {t('methods.eval.circ', {
              defaultValue: 'Circularity: selecting channels or features on the data used to test them inflates the result (double dipping).',
            })}
          </li>
          <li>
            {t('methods.eval.chance', {
              defaultValue: 'Chance: with a finite test set, the level a classifier must beat is above 1/classes. Compute it for the trials actually run.',
            })}
          </li>
          <li>
            {t('methods.eval.small', {
              defaultValue: 'Small samples: cross-validated accuracy on tens of trials has wide error bars. Report them.',
            })}
          </li>
          <li>
            {t('methods.eval.itr', {
              defaultValue:
                'Rates: an information transfer rate is only comparable when the assumptions behind it, and the time it counts, are stated.',
            })}
          </li>
        </ul>
        <ChanceFigure n="VI.3" />
        <MathBlock label={t('methods.eq.wilson', { defaultValue: 'Wilson score interval for a proportion' })}>
          <WilsonInterval />
        </MathBlock>
        <IntervalFigure n="VI.4" />
      </Stage>

      <Stage
        n={6}
        id="dl-m-report"
        label={t('methods.report.label', { defaultValue: 'Reporting' })}
        title={t('methods.report.title', { defaultValue: 'What travels with the result' })}
        cites={['gebru2021', 'mitchell2019']}
      >
        <p className="dl-rise">
          {t('methods.report.p1', {
            defaultValue:
              'Every dataset gets a datasheet (how it was collected, what it can and cannot support) and every decoder a model card (what it was trained on, how it was evaluated, where it fails). Confirmatory and exploratory analyses are kept apart, and deviations from the registered protocol are listed rather than absorbed.',
          })}
        </p>
      </Stage>

      <div className="dl-wrap">
        <References
          title={t('methods.refs', { defaultValue: 'References for the methods' })}
          ids={['buzsaki2012', 'quiroga2004', 'pachitariu2016', 'gilja2012', 'cunningham2011', 'kriegeskorte2009', 'combrisson2015', 'varoquaux2018', 'gebru2021', 'mitchell2019']}
        />
      </div>

      <NextPlates
        links={[
          {
            to: '/deeplink/instrument',
            label: t('methods.next-inst', { defaultValue: 'The instrument' }),
            line: t('methods.next-inst-line', { defaultValue: 'Turn the formulas by hand.' }),
          },
          {
            to: '/deeplink/glossary',
            label: t('methods.next-glossary', { defaultValue: 'Glossary' }),
            line: t('methods.next-glossary-line', { defaultValue: 'Every term on this plate, defined.' }),
          },
        ]}
      />
    </div>
  );
}
