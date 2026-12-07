/**
 * The capabilities: an index of six plates, and one page per capability written as a research programme (what it does,
 * what it reads, the method, the evaluation, the limits), each with the equation and computed figure it works with.
 */
import { Cylinder } from '@/components/venture-fx';
import { useTranslation } from 'react-i18next';
import { CAPABILITY_IDS } from '@/lib/deeplink/site';
import type { CapabilityId } from '@/lib/deeplink/site';
import { useCapabilityCopy, useCapabilityList } from '../data/capabilities';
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
import { usePageMotion } from '../motion/usePageMotion';
import { PlateFrame, Rosette, roman } from '../ornament';
import { DlLink, NextPlates, PageHero, References, SectionHead } from '../shared';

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
          <p className="dl-rise">
            <DlLink to="/deeplink/co-scientist" hash="dl-example-title" className="dl-button-line">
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

export function CapabilityPage({ id }: { id: CapabilityId }) {
  const { t } = useTranslation('c-deeplink');
  const all = useCapabilityCopy();
  const c = all[id];
  const i = CAPABILITY_IDS.indexOf(id);
  const prev = all[CAPABILITY_IDS[(i + CAPABILITY_IDS.length - 1) % CAPABILITY_IDS.length]!];
  const next = all[CAPABILITY_IDS[(i + 1) % CAPABILITY_IDS.length]!];
  const scope = usePageMotion<HTMLDivElement>([id]);
  const sections = [
    { key: 'does', label: t('cap.h.does', { defaultValue: 'What it does' }), body: c.does },
    { key: 'inputs', label: t('cap.h.inputs', { defaultValue: 'What it reads' }), body: c.inputs },
    { key: 'method', label: t('cap.h.method', { defaultValue: 'Method' }), body: c.method },
    { key: 'evaluation', label: t('cap.h.evaluation', { defaultValue: 'How it is evaluated' }), body: c.evaluation },
  ];
  return (
    <div ref={scope} className="dl-page dl-cap">
      <PageHero
        plate={t('cap.plate', { defaultValue: 'Capability {{n}} of {{total}}', n: roman(i + 1), total: roman(CAPABILITY_IDS.length) })}
        label={c.motto}
        title={c.name}
        lede={c.summary}
      />
      <div className="dl-wrap dl-cap-layout">
        <div className="dl-cap-text">
          {sections.map((s, k) => (
            <section key={s.key} className="dl-cap-section dl-rise" aria-labelledby={`dl-cap-${s.key}`}>
              <p className="dl-sc dl-cap-section-num">{roman(k + 1)}</p>
              <h2 id={`dl-cap-${s.key}`} className="dl-cap-section-title">
                {s.label}
              </h2>
              <p>{s.body}</p>
            </section>
          ))}
          <PlateFrame as="section" tone="lapis" className="dl-cap-limits dl-rise" labelledBy="dl-cap-limits">
            <h2 id="dl-cap-limits" className="dl-cap-section-title">
              {t('cap.h.limits', { defaultValue: 'Where it fails' })}
            </h2>
            <ul className="dl-limits">
              {c.limits.map((l) => (
                <li key={l}>{l}</li>
              ))}
            </ul>
          </PlateFrame>
        </div>
        <aside className="dl-cap-exhibit" aria-label={t('cap.exhibit', { defaultValue: 'Equations and figures' })}>
          <Exhibit id={id} />
        </aside>
      </div>
      <div className="dl-wrap">
        <References title={t('cap.refs', { defaultValue: 'References for this capability' })} ids={c.cites} />
      </div>
      <NextPlates
        links={[
          { to: `/deeplink/capabilities/${prev.id}`, label: prev.name, line: prev.motto },
          { to: '/deeplink/capabilities', label: t('cap.all', { defaultValue: 'All six capabilities' }), line: t('cap.all-line', { defaultValue: 'Back to the index.' }) },
          { to: `/deeplink/capabilities/${next.id}`, label: next.name, line: next.motto },
        ]}
      />
    </div>
  );
}

export function CapabilitiesIndex() {
  const { t } = useTranslation('c-deeplink');
  const caps = useCapabilityList();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-caps">
      <PageHero
        plate={t('caps.plate', { defaultValue: 'Plate III' })}
        label={t('caps.label', { defaultValue: 'Six instruments in one cabinet' })}
        title={t('caps.title', { defaultValue: 'Capabilities' })}
        lede={t('caps.lede', {
          defaultValue:
            'Each capability is a piece of the research loop with a method, an evaluation and stated limits. None of them touches a person directly: they work on designs, simulations, datasets and drafts.',
        })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-caps-list">
        <SectionHead
          id="dl-caps-list"
          label={t('caps.list-label', { defaultValue: 'The cabinet' })}
          title={t('caps.list-title', { defaultValue: 'Open a drawer' })}
        />
        <Cylinder
          items={caps}
          getKey={(c) => c.id}
          label={t('caps.cylinder', { defaultValue: 'The six capabilities on a turning drum. Drag, scroll sideways or use the arrow keys.' })}
          className="dl-cyl"
          listClassName="dl-cap-grid"
          renderItem={(c, i) => (
            <PlateFrame as="div" className="dl-cap-card">
              <Rosette className="dl-cap-rosette" petalsCount={8 + i * 2} />
              <p className="dl-sc dl-cap-num">{roman(i + 1)}</p>
              <h3 className="dl-cap-name">
                <DlLink to={`/deeplink/capabilities/${c.id}`} className="dl-stretch">
                  {c.name}
                </DlLink>
              </h3>
              <p className="dl-cap-motto">{c.motto}</p>
              <p className="dl-cap-summary">{c.summary}</p>
            </PlateFrame>
          )}
        />
      </section>
      <NextPlates
        links={[
          {
            to: '/deeplink/co-scientist',
            label: t('caps.next-co', { defaultValue: 'The co-scientist' }),
            line: t('caps.next-co-line', { defaultValue: 'How the capabilities chain into one loop.' }),
          },
          {
            to: '/deeplink/methods',
            label: t('caps.next-methods', { defaultValue: 'Methods' }),
            line: t('caps.next-methods-line', { defaultValue: 'The evaluation rules every capability follows.' }),
          },
        ]}
      />
    </div>
  );
}
