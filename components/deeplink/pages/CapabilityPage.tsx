/**
 * One capability as a folio of a book of receipts: a narrow vellum leaf in iron-gall ink on the lapis, its steps numbered
 * in the capability's own pigment (critical ones marked with a glyph and the words), the inputs and tools, the principle
 * with its equations and computed figure, the anticipated results, a troubleshooting table and the limitations. The
 * title band and its four counts sit on the lapis above the folio; the pin-out (a package whose left pins are the
 * inputs and tools and whose right pins are the steps) is drawn in gilt beside it, a sticky rail at 1200px and over,
 * a strip above the folio under it. The pigment (`CAP_PIGMENT`) and the step count vary with the capability.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CAPABILITY_IDS } from '@/lib/deeplink/site';
import type { CapabilityId } from '@/lib/deeplink/site';
import { CAP_PIGMENT } from '@/lib/deeplink/palette';
import { plateNumeral } from '../palette';
import { useCapabilityCopy } from '../data/capabilities';
import { citation } from '../data/citations';
import { useProtocols } from '../data/protocols';
import { AliasFigure, ChanceFigure, IntervalFigure, ItrFigure, KalmanFigure, OscilloscopeFigure } from '../figures/figures';
import {
  AliasFold,
  ChanceThreshold,
  ChanceThresholdNarrow,
  FittsIndex,
  ItrRate,
  KalmanModel,
  KalmanModelNarrow,
  MathBlock,
  MedianNoise,
  Nyquist,
  SmoothBatch,
  SnrDb,
  SnrDbNarrow,
  ThermalNoise,
  WilsonInterval,
  WolpawItr,
  WolpawItrNarrow,
} from '../MathBlock';
import { RefList } from '../RefList';
import { DlLink } from '../shared';
import { Plate, TitleBand } from '../pieces';

/** The equations and figure that belong to each capability. */
function Exhibit({ id }: { id: CapabilityId }) {
  const { t } = useTranslation('c-deeplink');
  switch (id) {
    case 'decoder-design':
      return (
        <>
          <MathBlock label={t('cap.eq.kalman', { defaultValue: 'The Kalman state-space model' })} narrow={<KalmanModelNarrow />}>
            <KalmanModel />
          </MathBlock>
          <KalmanFigure n="1" />
        </>
      );
    case 'calibration-drift':
      return (
        <>
          <MathBlock
            label={t('cap.eq.smoothbatch', { defaultValue: 'SmoothBatch update' })}
            caption={t('cap.eq.smoothbatch-cap', {
              defaultValue:
                'Decoder parameters θ are blended with an estimate refitted on the latest batch of closed-loop data: α near 1 changes the decoder slowly, α near 0 replaces it with each batch (after Orsborn et al. 2012).',
            })}
          >
            <SmoothBatch />
          </MathBlock>
          <p className="cp-link-row">
            <DlLink to="/deeplink/co-scientist" hash="example" className="cp-link">
              {t('cap.drift-example', { defaultValue: 'See the ten-day drift simulation' })}
            </DlLink>
          </p>
        </>
      );
    case 'closed-loop-simulation':
      return (
        <>
          <MathBlock label={t('cap.eq.itr', { defaultValue: 'Wolpaw information transfer rate' })} narrow={<WolpawItrNarrow />}>
            <WolpawItr />
          </MathBlock>
          <MathBlock label={t('cap.eq.itr-rate', { defaultValue: 'Bits per minute' })}>
            <ItrRate />
          </MathBlock>
          <MathBlock label={t('cap.eq.fitts', { defaultValue: 'Fitts index of difficulty' })}>
            <FittsIndex />
          </MathBlock>
          <ItrFigure n="1" />
        </>
      );
    case 'signal-quality':
      return (
        <>
          <MathBlock label={t('cap.eq.nyquist', { defaultValue: 'Nyquist condition' })}>
            <Nyquist />
          </MathBlock>
          <MathBlock label={t('cap.eq.alias', { defaultValue: 'Where an undersampled tone lands' })}>
            <AliasFold />
          </MathBlock>
          <MathBlock label={t('cap.eq.thermal', { defaultValue: 'Thermal (Johnson–Nyquist) noise' })}>
            <ThermalNoise />
          </MathBlock>
          <MathBlock label={t('cap.eq.snr', { defaultValue: 'Signal-to-noise ratio in decibels' })} narrow={<SnrDbNarrow />}>
            <SnrDb />
          </MathBlock>
          <MathBlock label={t('cap.eq.mad', { defaultValue: 'Robust noise estimate' })}>
            <MedianNoise />
          </MathBlock>
          <OscilloscopeFigure n="1" />
          <AliasFigure n="2" />
        </>
      );
    case 'dataset-audit':
      return (
        <>
          <MathBlock label={t('cap.eq.chance', { defaultValue: 'Chance level for a finite test set' })} narrow={<ChanceThresholdNarrow />}>
            <ChanceThreshold />
          </MathBlock>
          <ChanceFigure n="1" />
        </>
      );
    case 'write-up':
      return (
        <>
          <MathBlock label={t('cap.eq.wilson', { defaultValue: 'Wilson score interval' })}>
            <WilsonInterval />
          </MathBlock>
          <IntervalFigure n="1" />
        </>
      );
  }
}

/** The diamond that marks a critical step. A shape and a word, never colour alone. */
function CriticalMark({ label }: { label: string }) {
  return (
    <span className="cp-crit">
      <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true" focusable="false">
        <path d="M6 0.5 11.5 6 6 11.5 0.5 6Z" />
      </svg>
      {label}
    </span>
  );
}

export function CapabilityPage({ id }: { id: CapabilityId }) {
  const { t, i18n } = useTranslation('c-deeplink');
  const all = useCapabilityCopy();
  const protocols = useProtocols();
  const c = all[id];
  const p = protocols[id];
  const i = CAPABILITY_IDS.indexOf(id);
  const prev = all[CAPABILITY_IDS[(i + CAPABILITY_IDS.length - 1) % CAPABILITY_IDS.length]!];
  const next = all[CAPABILITY_IDS[(i + 1) % CAPABILITY_IDS.length]!];
  const code = `DL-${String(i + 1).padStart(2, '0')}`;
  const critical = p.steps.filter((s) => s.critical).length;
  const through = Math.max(...c.cites.map((k) => citation(k).year));
  const crit = t('cp.critical', { defaultValue: 'Critical step' });
  const vars = { '--cp-pig': CAP_PIGMENT[id], '--cp-steps': p.steps.length } as CSSProperties;
  const numeral = (k: number) => plateNumeral(k, i18n.language);
  return (
    <article className="cp" style={vars} data-cap={id}>
      <div className="cp-stage">
        <TitleBand
          className="cp-band"
          size="md"
          eyebrow={
            <>
              <span>{t('cp.protocol', { defaultValue: 'Protocol {{n}} of {{total}}', n: i + 1, total: CAPABILITY_IDS.length })}</span>
              <span aria-hidden="true"> · </span>
              <span className="dl-fig">{code}</span>
            </>
          }
          title={c.name}
          lede={c.motto}
        >
          <dl className="cp-counts">
            <div>
              <dd>{p.steps.length}</dd>
              <dt>{t('cp.count.steps', { defaultValue: 'Steps' })}</dt>
            </div>
            <div>
              <dd>{critical}</dd>
              <dt>{crit}</dt>
            </div>
            <div>
              <dd>{p.equipment.length}</dd>
              <dt>{t('cp.count.equipment', { defaultValue: 'Inputs and tools' })}</dt>
            </div>
            <div>
              <dd>{through}</dd>
              <dt>{t('cp.count.literature', { defaultValue: 'Literature through' })}</dt>
            </div>
          </dl>
        </TitleBand>

        <aside className="cp-pins" aria-label={t('cp.ruler', { defaultValue: 'Steps of this protocol' })}>
          <p className="cp-pins-h dl-sc" aria-hidden="true">
            {t('cp.pins-in', { defaultValue: 'Inputs and tools' })}
          </p>
          <ul className="cp-pins-in" aria-hidden="true">
            {p.equipment.map((e) => (
              <li key={e.name}>{e.name}</li>
            ))}
          </ul>
          <span className="cp-chip dl-fig" aria-hidden="true">
            {code}
          </span>
          <p className="cp-pins-h cp-pins-h-out dl-sc" aria-hidden="true">
            {t('cp.pins-out', { defaultValue: 'Procedure' })}
          </p>
          <ol className="cp-pins-out">
            {p.steps.map((s, k) => (
              <li key={s.title} data-critical={s.critical || undefined}>
                <a href={`#step-${k + 1}`} aria-label={`${k + 1}. ${s.title}${s.critical ? ` (${crit})` : ''}`}>
                  <span aria-hidden="true">{k + 1}</span>
                </a>
              </li>
            ))}
          </ol>
        </aside>

        <Plate className="cp-folio" as="div">
          <p className="cp-summary">{c.summary}</p>
          <section className="cp-sec" aria-labelledby="cp-overview">
            <h2 id="cp-overview" className="cp-h">
              {t('cp.h.overview', { defaultValue: 'Overview' })}
            </h2>
            <p className="cp-p">{c.does}</p>
          </section>

          <section className="cp-sec" aria-labelledby="cp-procedure">
            <h2 id="cp-procedure" className="cp-h">
              {t('cp.h.procedure', { defaultValue: 'Procedure' })}
            </h2>
            <ol className="cp-steps">
              {p.steps.map((s, k) => (
                <li key={s.title} id={`step-${k + 1}`} className="cp-step" data-critical={s.critical || undefined}>
                  <span className="cp-n" aria-hidden="true">
                    {numeral(k + 1)}
                  </span>
                  <div className="cp-step-body">
                    <h3 className="cp-step-title">
                      <span className="cp-sr">{t('cp.step', { defaultValue: 'Step {{n}}.', n: k + 1 })} </span>
                      {s.title}
                    </h3>
                    <p className="cp-p">{s.body}</p>
                    <p className="cp-step-meta">
                      <span className="cp-when">{s.when}</span>
                      {s.critical ? <CriticalMark label={crit} /> : null}
                    </p>
                  </div>
                </li>
              ))}
            </ol>
          </section>

          <section className="cp-sec" aria-labelledby="cp-equipment">
            <h2 id="cp-equipment" className="cp-h">
              {t('cp.h.equipment', { defaultValue: 'Inputs and tools' })}
            </h2>
            <p className="cp-p">{c.inputs}</p>
            <dl className="cp-equip">
              {p.equipment.map((e) => (
                <div key={e.name}>
                  <dt>{e.name}</dt>
                  <dd>{e.spec}</dd>
                </div>
              ))}
            </dl>
          </section>

          <section className="cp-sec" aria-labelledby="cp-principle">
            <h2 id="cp-principle" className="cp-h">
              {t('cp.h.principle', { defaultValue: 'Principle and method' })}
            </h2>
            <p className="cp-p">{c.method}</p>
            <div className="cp-exhibit" role="group" aria-label={t('cp.exhibit', { defaultValue: 'Equations and figures' })}>
              <Exhibit id={id} />
            </div>
          </section>

          <section className="cp-sec" aria-labelledby="cp-results">
            <h2 id="cp-results" className="cp-h">
              {t('cp.h.results', { defaultValue: 'Anticipated results' })}
            </h2>
            <p className="cp-p">{c.evaluation}</p>
          </section>

          <section className="cp-sec cp-trouble" aria-labelledby="cp-trouble">
            <h2 id="cp-trouble" className="cp-h">
              {t('cp.h.trouble', { defaultValue: 'Troubleshooting' })}
            </h2>
            <table className="cp-table">
              <thead>
                <tr>
                  <th scope="col">{t('cp.th.problem', { defaultValue: 'Problem' })}</th>
                  <th scope="col">{t('cp.th.cause', { defaultValue: 'Possible cause' })}</th>
                  <th scope="col">{t('cp.th.fix', { defaultValue: 'Solution' })}</th>
                </tr>
              </thead>
              <tbody>
                {p.trouble.map((r) => (
                  <tr key={r.problem}>
                    <th scope="row" data-label={t('cp.th.problem', { defaultValue: 'Problem' })}>
                      {r.problem}
                    </th>
                    <td data-label={t('cp.th.cause', { defaultValue: 'Possible cause' })}>{r.cause}</td>
                    <td data-label={t('cp.th.fix', { defaultValue: 'Solution' })}>{r.fix}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>

          <section className="cp-sec" aria-labelledby="cp-limits">
            <div className="cp-limits">
              <h2 id="cp-limits" className="cp-h cp-limits-h">
                {t('cp.h.limits', { defaultValue: 'Limitations' })}
              </h2>
              <p className="cp-limits-lead">{t('cp.limits-lead', { defaultValue: 'Where this protocol fails, and what it will say about it.' })}</p>
              <ul className="cp-limit-list">
                {c.limits.map((l, k) => (
                  <li key={l}>
                    <span className="cp-limit-code dl-fig" aria-hidden="true">
                      L{k + 1}
                    </span>
                    {l}
                  </li>
                ))}
              </ul>
            </div>
          </section>

          <RefList className="cp-refs" title={t('cp.refs', { defaultValue: 'References for this protocol' })} ids={c.cites} />
        </Plate>
      </div>

      <nav className="cp-next" aria-label={t('cp.next-label', { defaultValue: 'Other protocols' })}>
        <DlLink to={`/deeplink/capabilities/${prev.id}`} className="cp-next-link" rel="prev">
          <span className="cp-next-k dl-sc">{t('cp.prev', { defaultValue: 'Previous protocol' })}</span>
          <span className="cp-next-v">{prev.name}</span>
        </DlLink>
        <DlLink to="/deeplink/capabilities" className="cp-next-link">
          <span className="cp-next-k dl-sc">{t('cp.all', { defaultValue: 'The rack' })}</span>
          <span className="cp-next-v">{t('cp.all-line', { defaultValue: 'All six capabilities' })}</span>
        </DlLink>
        <DlLink to={`/deeplink/capabilities/${next.id}`} className="cp-next-link" rel="next">
          <span className="cp-next-k dl-sc">{t('cp.next', { defaultValue: 'Next protocol' })}</span>
          <span className="cp-next-v">{next.name}</span>
        </DlLink>
      </nav>
    </article>
  );
}
