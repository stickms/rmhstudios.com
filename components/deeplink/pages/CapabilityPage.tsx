/**
 * One capability as a laboratory protocol, in the manner of a methods journal: a header with the counts the page is
 * built from, numbered steps in the wide column (critical ones marked with a glyph and the words), the equipment and
 * inputs hung beside them, the principle with its equations and computed figure, the anticipated results, a
 * troubleshooting table, and the limitations in a box. Each capability's own paper and accent colour (`CAP_PALETTE`)
 * and its own step count shape the page.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CAPABILITY_IDS } from '@/lib/deeplink/site';
import type { CapabilityId } from '@/lib/deeplink/site';
import { CAP_PALETTE } from '@/lib/deeplink/palette';
import { useCapabilityCopy } from '../data/capabilities';
import { citation } from '../data/citations';
import { useProtocols } from '../data/protocols';
import { AliasFigure, ChanceFigure, IntervalFigure, ItrFigure, KalmanFigure, OscilloscopeFigure } from '../figures/figures';
import {
  AliasFold,
  ChanceThreshold,
  FittsIndex,
  ItrRate,
  KalmanModel,
  MathBlock,
  MedianNoise,
  Nyquist,
  SmoothBatch,
  SnrDb,
  ThermalNoise,
  WilsonInterval,
  WolpawItr,
} from '../MathBlock';
import { RefList } from '../RefList';
import { DlLink } from '../shared';

/** The equations and figure that belong to each capability. */
function Exhibit({ id }: { id: CapabilityId }) {
  const { t } = useTranslation('c-deeplink');
  switch (id) {
    case 'decoder-design':
      return (
        <>
          <MathBlock label={t('cap.eq.kalman', { defaultValue: 'The Kalman state-space model' })}>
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
          <MathBlock label={t('cap.eq.itr', { defaultValue: 'Wolpaw information transfer rate' })}>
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
          <MathBlock label={t('cap.eq.snr', { defaultValue: 'Signal-to-noise ratio in decibels' })}>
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
          <MathBlock label={t('cap.eq.chance', { defaultValue: 'Chance level for a finite test set' })}>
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
  const { t } = useTranslation('c-deeplink');
  const all = useCapabilityCopy();
  const protocols = useProtocols();
  const c = all[id];
  const p = protocols[id];
  const pal = CAP_PALETTE[id];
  const i = CAPABILITY_IDS.indexOf(id);
  const prev = all[CAPABILITY_IDS[(i + CAPABILITY_IDS.length - 1) % CAPABILITY_IDS.length]!];
  const next = all[CAPABILITY_IDS[(i + 1) % CAPABILITY_IDS.length]!];
  const code = `DL-${String(i + 1).padStart(2, '0')}`;
  const critical = p.steps.filter((s) => s.critical).length;
  const through = Math.max(...c.cites.map((k) => citation(k).year));
  const crit = t('cp.critical', { defaultValue: 'Critical step' });
  const vars = { '--pg-bg': pal.bg, '--pg-ink': pal.ink, '--pg-mute': pal.mute, '--pg-accent': pal.accent, '--cp-steps': p.steps.length } as CSSProperties;
  return (
    <article className="cp" style={vars} data-cap={id}>
      <header className="cp-head">
        <p className="cp-code">
          <span>{t('cp.protocol', { defaultValue: 'Protocol {{n}} of {{total}}', n: i + 1, total: CAPABILITY_IDS.length })}</span>
          <span aria-hidden="true">·</span>
          <span>{code}</span>
        </p>
        <h1 className="cp-title">{c.name}</h1>
        <p className="cp-motto">{c.motto}</p>
        <p className="cp-summary">{c.summary}</p>
        <dl className="cp-counts">
          <div>
            <dt>{t('cp.count.steps', { defaultValue: 'Steps' })}</dt>
            <dd>{p.steps.length}</dd>
          </div>
          <div>
            <dt>{crit}</dt>
            <dd>{critical}</dd>
          </div>
          <div>
            <dt>{t('cp.count.equipment', { defaultValue: 'Inputs and tools' })}</dt>
            <dd>{p.equipment.length}</dd>
          </div>
          <div>
            <dt>{t('cp.count.literature', { defaultValue: 'Literature through' })}</dt>
            <dd>{through}</dd>
          </div>
        </dl>
        <nav className="cp-ruler" aria-label={t('cp.ruler', { defaultValue: 'Steps of this protocol' })}>
          <ol>
            {p.steps.map((s, k) => (
              <li key={s.title} style={{ '--i': k } as CSSProperties} data-critical={s.critical || undefined}>
                <a href={`#step-${k + 1}`} aria-label={`${k + 1}. ${s.title}${s.critical ? ` (${crit})` : ''}`}>
                  <span className="cp-tick" aria-hidden="true" />
                  <span className="cp-tick-n" aria-hidden="true">
                    {k + 1}
                  </span>
                </a>
              </li>
            ))}
          </ol>
        </nav>
      </header>

      <div className="cp-body">
        <div className="cp-main">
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
                    {k + 1}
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
        </div>

        <aside className="cp-hung" aria-labelledby="cp-equipment">
          <h2 id="cp-equipment" className="cp-h cp-h-small">
            {t('cp.h.equipment', { defaultValue: 'Inputs and tools' })}
          </h2>
          <p className="cp-hung-lead">{c.inputs}</p>
          <dl className="cp-equip">
            {p.equipment.map((e) => (
              <div key={e.name}>
                <dt>{e.name}</dt>
                <dd>{e.spec}</dd>
              </div>
            ))}
          </dl>
        </aside>
      </div>

      <section className="cp-wide" aria-labelledby="cp-principle">
        <div className="cp-wide-text">
          <h2 id="cp-principle" className="cp-h">
            {t('cp.h.principle', { defaultValue: 'Principle and method' })}
          </h2>
          <p className="cp-p">{c.method}</p>
        </div>
        <div className="cp-exhibit" role="group" aria-label={t('cp.exhibit', { defaultValue: 'Equations and figures' })}>
          <Exhibit id={id} />
        </div>
      </section>

      <div className="cp-body cp-body-low">
        <section className="cp-main cp-sec" aria-labelledby="cp-results">
          <h2 id="cp-results" className="cp-h">
            {t('cp.h.results', { defaultValue: 'Anticipated results' })}
          </h2>
          <p className="cp-p">{c.evaluation}</p>
        </section>
      </div>

      <section className="cp-wide cp-trouble" aria-labelledby="cp-trouble">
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

      <section className="cp-wide" aria-labelledby="cp-limits">
        <div className="cp-limits">
          <h2 id="cp-limits" className="cp-h cp-limits-h">
            {t('cp.h.limits', { defaultValue: 'Limitations' })}
          </h2>
          <p className="cp-limits-lead">{t('cp.limits-lead', { defaultValue: 'Where this protocol fails, and what it will say about it.' })}</p>
          <ul className="cp-limit-list">
            {c.limits.map((l, k) => (
              <li key={l}>
                <span className="cp-limit-code" aria-hidden="true">
                  L{k + 1}
                </span>
                {l}
              </li>
            ))}
          </ul>
        </div>
      </section>

      <div className="cp-wide cp-foot">
        <RefList title={t('cp.refs', { defaultValue: 'References for this protocol' })} ids={c.cites} />
        <nav className="cp-next" aria-label={t('cp.next-label', { defaultValue: 'Other protocols' })}>
          <DlLink to={`/deeplink/capabilities/${prev.id}`} className="cp-next-link" rel="prev">
            <span className="cp-next-k">{t('cp.prev', { defaultValue: 'Previous protocol' })}</span>
            <span className="cp-next-v">{prev.name}</span>
          </DlLink>
          <DlLink to="/deeplink/capabilities" className="cp-next-link">
            <span className="cp-next-k">{t('cp.all', { defaultValue: 'The rack' })}</span>
            <span className="cp-next-v">{t('cp.all-line', { defaultValue: 'All six capabilities' })}</span>
          </DlLink>
          <DlLink to={`/deeplink/capabilities/${next.id}`} className="cp-next-link" rel="next">
            <span className="cp-next-k">{t('cp.next', { defaultValue: 'Next protocol' })}</span>
            <span className="cp-next-v">{next.name}</span>
          </DlLink>
        </nav>
      </div>
    </article>
  );
}
