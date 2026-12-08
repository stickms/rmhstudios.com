/**
 * Methods: the signal path as a plate from an encyclopaedia of the sciences. The stages run down the lapis, each under
 * its numeral on a gilt rail, with the formulas and the mistakes checked there. A sticky buff plate beside them shows the
 * one trace at the stage being read: raw, thresholded, decoded, held out, reported. Everything is computed on mount from the site's own simulations (seeded), so the
 * sheet in the server HTML is the finished one and nothing moves until the browser arms it.
 */
import type { ReactNode } from 'react';
import { useEffect, useMemo, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import type { CitationId } from '../data/citations';
import { AliasFigure, ChanceFigure, IntervalFigure, OscilloscopeFigure } from '../figures/figures';
import { kalmanDemo } from '../math/kalman';
import { medianNoise, rms, syntheticTrace, thresholdCrossings } from '../math/signal';
import { wilson } from '../math/stats';
import { MathBlock, MedianNoise, QuantisationSnr, RSquared, SnrDb, WilsonInterval } from '../MathBlock';
import { RefList } from '../RefList';
import { Cite, DlLink } from '../shared';
import { TitleBand } from '../pieces';
import { plateNumeral } from '../palette';

/* ── the test sheet ──────────────────────────────────────────────────────── */

/** A 3:2 landscape plate: Fig. I to III down the start column, IV and V down the end column, VI the report line across the foot. */
const SW = 720;
const SH = 480;
const SEED = 3;

function useSheetData() {
  return useMemo(() => {
    const tr = syntheticTrace(SEED, 0.25, 30_000, 10);
    const sigma = medianNoise(tr.samples);
    const thr = -4.5 * sigma;
    const cross = thresholdCrossings(tr.samples, thr, Math.round(0.001 * tr.fs));
    const hits = cross.filter((i) => tr.spikes.some((s) => Math.abs(s - i) < 30)).length;
    const ci = wilson(hits, cross.length);
    const demo = kalmanDemo(SEED, 32);
    const step = 10;
    const pts: number[] = [];
    for (let i = 0; i < tr.samples.length; i += step) pts.push(tr.samples[i]!);
    const bins = Array.from({ length: 5 }, (_, b) => cross.filter((i) => i >= b * 1500 && i < (b + 1) * 1500).length);
    return { tr, sigma, thr, cross, hits, ci, demo, pts, bins, rmsUv: rms(tr.samples) };
  }, []);
}

const path = (v: ArrayLike<number>, x: (i: number) => number, y: (v: number) => number) => {
  let d = '';
  for (let i = 0; i < v.length; i++) d += `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v[i]!).toFixed(1)}`;
  return d;
};

function TestSheet() {
  const { t } = useTranslation('c-deeplink');
  const d = useSheetData();
  // Two columns of 308px: start x 36 to 344, end x 396 to 700.
  const L0 = 36;
  const LW = 308;
  const R0 = 396;
  const RW = 304;
  const px = (i: number) => L0 + (i / (d.pts.length - 1)) * LW;
  const py = (v: number) => 104 - (v / 130) * 60;
  const n = 240;
  const dx = (i: number) => R0 + (i / (n - 1)) * RW;
  const mx = Math.max(...Array.from(d.demo.truth, Math.abs), 1e-9);
  const dy = (v: number) => 98 - (v / mx) * 52;
  const peak = Math.max(...d.bins, 1);
  const held0 = 140;
  const fig = (n: string) => t('methods.sheet.fig', { defaultValue: 'Fig. {{n}}', n });
  return (
    <figure className="mt-sheet-fig">
      <div className="mt-sheet dl-plate" data-dl-leaf="buff">
        <div
          className="mt-sheet-scroll"
          tabIndex={0}
          role="region"
          aria-label={t('methods.sheet.scroll', {
            defaultValue: 'Test sheet: scroll sideways to read the whole plate',
          })}
        >
          <svg
            viewBox={`0 0 ${SW} ${SH}`}
            role="img"
            aria-label={t('methods.sheet.aria', {
              defaultValue:
                'Test sheet: one simulated voltage trace at the stage being read, from raw samples to the reported result',
            })}
          >
            <defs>
              {/* The engraver's 45 degree hatch, used on the highlighted spans only. */}
              <pattern id="mt-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                <path d="M0 0V5" stroke="#2a6436" strokeWidth="1.2" />
              </pattern>
            </defs>
            {/* layer 1: Fig. I, the raw trace and its noise band */}
            <g className="mt-ly" data-from="1">
              <text className="mt-sh-fig" x={L0} y="16">
                {fig('I')}
              </text>
              <text className="mt-sh-tag" x={L0 + 44} y="16">
                {t('methods.sheet.tp1', { defaultValue: 'TP1  spike band, µV' })}
              </text>
              <path className="mt-sh-axis" d={`M${L0} 104H${L0 + LW}`} />
              <rect className="mt-sh-band" x={L0} y={py(d.rmsUv)} width={LW} height={py(-d.rmsUv) - py(d.rmsUv)} />
              <path className="mt-sh-trace" d={path(d.pts, px, py)} />
              <text className="mt-sh-key" x={L0 + 4} y="64">
                a
              </text>
              <text className="mt-sh-key" x={L0 + 4} y="132">
                b
              </text>
              <text className="mt-sh-note" x={L0 + LW} y={py(d.rmsUv) - 4} textAnchor="end">
                {t('methods.sheet.rms', { defaultValue: 'rms {{v}} µV', v: d.rmsUv.toFixed(1) })}
              </text>
            </g>
            {/* layer 2: Fig. II the threshold and its crossings; Fig. III the counts */}
            <g className="mt-ly" data-from="2">
              <path className="mt-sh-thr" d={`M${L0} ${py(d.thr)}H${L0 + LW}`} />
              <text className="mt-sh-key" x={L0 + 4} y={py(d.thr) - 5}>
                c
              </text>
              <text className="mt-sh-note" x={L0 + LW} y={py(d.thr) + 15} textAnchor="end">
                {t('methods.sheet.thr', { defaultValue: '−4.5 × median(|x|)/0.6745 = {{v}} µV', v: d.thr.toFixed(0) })}
              </text>
              {d.cross.map((i) => (
                <path key={i} className="mt-sh-tick" d={`M${px(i / 10)} 186v12`} />
              ))}
              <text className="mt-sh-fig" x={L0} y="226">
                {fig('II')}
              </text>
              <text className="mt-sh-key" x={L0 + 44} y="226">
                d
              </text>
              <text className="mt-sh-tag" x={L0 + 60} y="226">
                {t('methods.sheet.crossings', { defaultValue: 'crossings, marked' })}
              </text>
              <text className="mt-sh-fig" x={L0} y="266">
                {fig('III')}
              </text>
              <text className="mt-sh-tag" x={L0 + 50} y="266">
                {t('methods.sheet.bins', { defaultValue: 'crossings per 50 ms' })}
              </text>
              {d.bins.map((c, b) => (
                <rect
                  key={b}
                  className="mt-sh-bin"
                  x={L0 + b * (LW / 5) + 3}
                  y={350 - (c / peak) * 64}
                  width={LW / 5 - 6}
                  height={(c / peak) * 64 + 0.5}
                />
              ))}
              <path className="mt-sh-axis" d={`M${L0} 350.5H${L0 + LW}`} />
            </g>
            {/* layers 3 to 5: Fig. IV decoded and true velocity with the held-out block; Fig. V the interval */}
            <g className="mt-ly" data-from="3">
              <text className="mt-sh-fig" x={R0} y="16">
                {fig('IV')}
              </text>
              <text className="mt-sh-tag" x={R0 + 50} y="16">
                {t('methods.sheet.vel', { defaultValue: 'U3  x-velocity, true and decoded' })}
              </text>
              <path className="mt-sh-axis" d={`M${R0} ${dy(0)}H${R0 + RW}`} />
              <path className="mt-sh-truth" d={path(d.demo.truth.subarray(0, n), dx, dy)} />
              <path className="mt-sh-trace" d={path(d.demo.decoded.subarray(0, n), dx, dy)} />
              <text className="mt-sh-key" x={R0 + 4} y="170">
                e
              </text>
            </g>
            <g className="mt-ly" data-from="5">
              <rect className="mt-sh-held" x={dx(held0)} y="30" width={R0 + RW - dx(held0)} height="134" />
              <text className="mt-sh-note" x={R0 + RW - 4} y="44" textAnchor="end">
                {t('methods.sheet.held', { defaultValue: 'held out' })}
              </text>
              <text className="mt-sh-note" x={dx(held0) - 6} y="44" textAnchor="end">
                {t('methods.sheet.fit', { defaultValue: 'fitted' })}
              </text>
              <text className="mt-sh-fig" x={R0} y="226">
                {fig('V')}
              </text>
              <text className="mt-sh-key" x={R0 + 40} y="226">
                f
              </text>
              <text className="mt-sh-tag" x={R0 + 56} y="226">
                {t('methods.sheet.prec-head', { defaultValue: 'precision' })}
              </text>
              <text className="mt-sh-note" x={R0} y="252">
                {t('methods.sheet.prec', {
                  defaultValue: 'crossings on a true spike, {{k}} of {{n}}, Wilson 95%',
                  k: d.hits,
                  n: d.cross.length,
                })}
              </text>
              <path
                className="mt-sh-whisk"
                d={`M${R0 + d.ci.lo * RW} 300H${R0 + d.ci.hi * RW}M${R0 + d.ci.lo * RW} 294v12M${R0 + d.ci.hi * RW} 294v12`}
              />
              <circle className="mt-sh-dot" cx={R0 + (d.hits / Math.max(d.cross.length, 1)) * RW} cy="300" r="4.5" />
            </g>
            {/* layer 6: Fig. VI, the report line */}
            <g className="mt-ly" data-from="6">
              <text className="mt-sh-fig" x={L0} y="418">
                {fig('VI')}
              </text>
              <rect className="mt-sh-report" x={L0} y="426" width={SW - 2 * L0} height="38" />
              <text className="mt-sh-rep" x={L0 + 12} y="450">
                {t('methods.sheet.report', {
                  defaultValue: 'seed {{seed}} · 30 kHz · R² {{r2}} held out · precision {{lo}} to {{hi}}',
                  seed: SEED,
                  r2: d.demo.r2.toFixed(2),
                  lo: `${Math.round(d.ci.lo * 100)}%`,
                  hi: `${Math.round(d.ci.hi * 100)}%`,
                })}
              </text>
            </g>
          </svg>
        </div>
      </div>
      <figcaption className="mt-sheet-cap">
        <span className="mt-stamp">{t('figure.simulated', { defaultValue: 'Simulated data' })}</span>{' '}
        <span className="mt-seed">{t('methods.tb.data-v', { defaultValue: 'simulated, seed 3' })}.</span>{' '}
        {t('methods.sheet.cap', {
          defaultValue:
            'One synthetic trace, 0.25 s at 30 kHz, two units. The stage you are reading lights the layers it adds.',
        })}
      </figcaption>
    </figure>
  );
}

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
  const { i18n } = useTranslation('c-deeplink');
  return (
    <li className="mt-stage" data-stage={n} aria-labelledby={id}>
      <div className="mt-fp" aria-hidden="true">
        <span className="mt-numeral">{plateNumeral(n, i18n.language)}</span>
      </div>
      <div className="mt-body">
        <p className="mt-kicker dl-sc">{label}</p>
        <h2 id={id} className="mt-h2">
          {title}
        </h2>
        {children}
        <p className="mt-cites">
          {cites.map((c, i) => (
            <span key={c}>
              {i ? ' · ' : ''}
              <Cite id={c} />
            </span>
          ))}
        </p>
      </div>
    </li>
  );
}

/**
 * Sets `data-stage` on the board to the stage at the middle of the screen, once the browser is ready for it. It writes
 * the attribute straight onto the element, not into React state: the stages hold figures that are costly to compute,
 * and a re-render per stage change would redo them all.
 */
function useStageRail(board: React.RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = board.current;
    if (!el) return;
    const wide = window.matchMedia('(min-width: 1024px)');
    const still = window.matchMedia('(prefers-reduced-motion: reduce)');
    if (!wide.matches) return;
    el.dataset.armed = 'true';
    el.dataset.stage = '1';
    const items = Array.from(el.querySelectorAll<HTMLElement>('.mt-stage'));
    items[0]?.setAttribute('aria-current', 'step');
    const io = new IntersectionObserver(
      (list) => {
        for (const e of list) {
          if (e.isIntersecting) {
            el.dataset.stage = (e.target as HTMLElement).dataset.stage ?? '1';
            (e.target as HTMLElement).dataset.seen = 'true';
            for (const i of items) {
              if (i === e.target) i.setAttribute('aria-current', 'step');
              else i.removeAttribute('aria-current');
            }
          }
        }
      },
      { rootMargin: '-40% 0px -50% 0px' },
    );
    items.forEach((i) => {
      if (still.matches) i.dataset.seen = 'true';
      io.observe(i);
    });
    return () => {
      io.disconnect();
      delete el.dataset.armed;
      el.dataset.stage = '6';
      items.forEach((i) => i.removeAttribute('aria-current'));
    };
  }, [board]);
}

export function MethodsPage() {
  const { t } = useTranslation('c-deeplink');
  const board = useRef<HTMLDivElement>(null);
  useStageRail(board);
  return (
    <div className="mt">
      <TitleBand
        className="mt-head"
        size="xl"
        title={t('methods.title', { defaultValue: 'Methods' })}
        eyebrow={t('methods.subtitle', { defaultValue: 'The signal path, from the electrode to the error bar' })}
        lede={t('methods.lede', {
          defaultValue:
            'The computational pipeline of an intracortical interface, stage by stage, with the formula each stage rests on and the mistakes the co-scientist checks for. It describes signals and software only.',
        })}
      />

      <div className="mt-board" ref={board} data-stage="6">
        <ol className="mt-stages">
          <Stage
            n={1}
            id="dl-m-acq"
            label={t('methods.acq.label', { defaultValue: 'Acquisition' })}
            title={t('methods.acq.title', { defaultValue: 'What the amplifier sees' })}
            cites={['buzsaki2012', 'ludwig2009', 'shannon1949', 'jun2017']}
          >
            <p>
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
              caption={t('methods.eq.quant-cap', {
                defaultValue: 'For a full-scale sine wave; real converters fall short of it.',
              })}
            >
              <QuantisationSnr />
            </MathBlock>
            <AliasFigure n="VII.1" />
          </Stage>

          <Stage
            n={2}
            id="dl-m-detect"
            label={t('methods.detect.label', { defaultValue: 'Detection and sorting' })}
            title={t('methods.detect.title', { defaultValue: 'From voltage to events' })}
            cites={['quiroga2004', 'rey2015', 'pachitariu2016', 'buccino2020', 'stevenson2011']}
          >
            <p>
              {t('methods.detect.p1', {
                defaultValue:
                  'Spikes are detected where the band-passed signal crosses a threshold set at a multiple of the noise. The noise is estimated from the median absolute value, which large spikes barely move, rather than the standard deviation, which they inflate. Sorting then assigns detected waveforms to putative neurons by their shape; many interfaces skip it and decode from threshold crossings per channel.',
              })}
            </p>
            <MathBlock label={t('methods.eq.mad', { defaultValue: 'Robust noise estimate' })}>
              <MedianNoise />
            </MathBlock>
            <OscilloscopeFigure n="VII.2" />
            <p>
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
            <p>
              {t('methods.decode.p1', {
                defaultValue:
                  'Counts are binned (tens of milliseconds) and mapped to the variable of interest. Linear filters were the first to drive a cursor in real time; the Kalman filter adds a model of how the variable evolves; ReFIT retrains it on labels corrected towards the target; recurrent networks and latent-dynamics models learn non-linear structure at the cost of more data and less transparency.',
              })}
            </p>
            <MathBlock label={t('methods.eq.r2', { defaultValue: 'Coefficient of determination' })}>
              <RSquared />
            </MathBlock>
            <p>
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
            <p>
              {t('methods.loop.p1', {
                defaultValue:
                  'Once the decoded output is fed back to the user, the user corrects for the decoder’s errors and the brain’s activity adapts to the decoder. Offline accuracy then stops predicting online performance well. The co-scientist evaluates decoders with a simulated user in the loop before proposing any online comparison, and treats adaptation as part of the system rather than noise.',
              })}
            </p>
            <p className="mt-aside">
              {t('methods.loop.sheet', {
                defaultValue:
                  'The test sheet is offline: nothing on it feeds back. That is the gap this stage is about.',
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
            <ul className="mt-limits">
              <li>
                {t('methods.eval.leak', {
                  defaultValue:
                    'Leakage: neighbouring time bins are correlated, so random splits within a session flatter a decoder. Split by session or by block, and say which.',
                })}
              </li>
              <li>
                {t('methods.eval.circ', {
                  defaultValue:
                    'Circularity: selecting channels or features on the data used to test them inflates the result (double dipping).',
                })}
              </li>
              <li>
                {t('methods.eval.chance', {
                  defaultValue:
                    'Chance: with a finite test set, the level a classifier must beat is above 1/classes. Compute it for the trials actually run.',
                })}
              </li>
              <li>
                {t('methods.eval.small', {
                  defaultValue:
                    'Small samples: cross-validated accuracy on tens of trials has wide error bars. Report them.',
                })}
              </li>
              <li>
                {t('methods.eval.itr', {
                  defaultValue:
                    'Rates: an information transfer rate is only comparable when the assumptions behind it, and the time it counts, are stated.',
                })}
              </li>
            </ul>
            <ChanceFigure n="VII.3" />
            <MathBlock label={t('methods.eq.wilson', { defaultValue: 'Wilson score interval for a proportion' })}>
              <WilsonInterval />
            </MathBlock>
            <IntervalFigure n="VII.4" />
          </Stage>

          <Stage
            n={6}
            id="dl-m-report"
            label={t('methods.report.label', { defaultValue: 'Reporting' })}
            title={t('methods.report.title', { defaultValue: 'What travels with the result' })}
            cites={['gebru2021', 'mitchell2019']}
          >
            <p>
              {t('methods.report.p1', {
                defaultValue:
                  'Every dataset gets a datasheet (how it was collected, what it can and cannot support) and every decoder a model card (what it was trained on, how it was evaluated, where it fails). Confirmatory and exploratory analyses are kept apart, and deviations from the registered protocol are listed rather than absorbed.',
              })}
            </p>
          </Stage>
        </ol>
        <aside className="mt-side" aria-label={t('methods.sheet.label', { defaultValue: 'Test sheet' })}>
          <TestSheet />
        </aside>
      </div>

      <div className="mt-foot">
        <RefList
          className="mt-refs"
          title={t('methods.refs', { defaultValue: 'References for the methods' })}
          ids={[
            'buzsaki2012',
            'quiroga2004',
            'pachitariu2016',
            'gilja2012',
            'cunningham2011',
            'kriegeskorte2009',
            'combrisson2015',
            'varoquaux2018',
            'gebru2021',
            'mitchell2019',
          ]}
        />
        <p className="mt-next">
          <DlLink to="/deeplink/instrument">{t('methods.next-inst', { defaultValue: 'The instrument' })}</DlLink>
          {' · '}
          <DlLink to="/deeplink/glossary">{t('methods.next-glossary', { defaultValue: 'Glossary' })}</DlLink>
        </p>
      </div>
    </div>
  );
}
