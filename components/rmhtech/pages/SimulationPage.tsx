/**
 * One simulation study: the question, the model facts, the steps the Emulator
 * takes, an illustrative Ledger entry, how the answer is checked, where it can
 * be wrong and its sources. The Brunel and dt studies carry figures computed on
 * the page.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Specimen } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { DtFigure, RasterFigure } from '../Figures';
import { RefList } from '../Refs';
import { useSimulations } from '../simulations';
import { SIMULATION_IDS } from '@/lib/adaptive-intelligence/simulations';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';

function StudyFigure({ id }: { id: SimulationId }) {
  const { t } = useTranslation('c-rmhtech');
  if (id === 'brunel-2000')
    return (
      <RasterFigure
        labels={{
          x: t('fig.raster.x', { defaultValue: 'time (ms, last 100 ms of the run)' }),
          y: t('fig.raster.y', { defaultValue: 'neuron index' }),
          alt: t('fig.raster.alt', {
            defaultValue:
              'Spike raster of a miniature balanced network: excitatory neurons below the line, inhibitory above.',
          }),
        }}
        caption={({ rate, cv, n }) =>
          t('fig.raster.caption', {
            defaultValue:
              '{{n}} neurons, every fourth drawn. Measured over the second half of the run: mean rate {{rate}} Hz, mean CV of inter-spike intervals {{cv}}. A CV near 1 would mean Poisson-like irregularity; this miniature is more regular than that, so the Emulator would not label it asynchronous irregular without the full-size run.',
            n,
            rate: rate.toFixed(1),
            cv: cv.toFixed(2),
          })
        }
      />
    );
  if (id === 'hh-dt-study')
    return (
      <DtFigure
        labels={{
          x: t('fig.dt.x', { defaultValue: 'time step dt (ms)' }),
          y: t('fig.dt.y', { defaultValue: 'first-spike error (ms)' }),
          euler: t('fig.dt.euler', { defaultValue: 'forward Euler' }),
          rk4: t('fig.dt.rk4', { defaultValue: 'RK4' }),
          alt: t('fig.dt.alt', {
            defaultValue:
              'Log–log plot of first-spike time error against time step for forward Euler and RK4: Euler falls in proportion to dt, RK4 is orders of magnitude lower.',
          }),
        }}
        caption={(ref) =>
          t('fig.dt.caption', {
            defaultValue:
              'Reference first spike at {{ref}} ms (RK4, dt = 0.001 ms). Euler’s error roughly halves each time dt halves, as a first-order method should. RK4’s sits near the floor set by the reference and by interpolating the crossing.',
            ref: ref.toFixed(3),
          })
        }
      />
    );
  return null;
}

export default function SimulationPage({ id }: { id: SimulationId }) {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const all = useSimulations();
  const s = all.find((x) => x.id === id)!;
  const idx = SIMULATION_IDS.indexOf(id);
  const prev = idx > 0 ? all[idx - 1]! : null;
  const next = idx < all.length - 1 ? all[idx + 1]! : null;
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate={s.plate}
        family="Experimentum"
        title={s.title}
        line={s.field}
        specimen={<Specimen kind={s.specimen} seed={idx + 2} className="k-phero-svg" />}
      >
        <Cta to="/adaptive-intelligence/simulations" variant="line">
          {t('sim.back', { defaultValue: 'All simulations' })}
        </Cta>
      </PageHero>
      <section className="k-sec" aria-labelledby="q-h">
        <div className="k-wrap k-two">
          <Frame as="section" className="k-question">
            <p className="k-plate-no">
              <span>{t('sim.question', { defaultValue: 'The question' })}</span>
            </p>
            <h2 className="k-heading" id="q-h">
              {s.question}
            </h2>
            <p className="k-body">{s.summary}</p>
          </Frame>
          <dl className="k-facts" data-stagger="">
            {s.facts.map((f) => (
              <div key={f.label}>
                <dt>{f.label}</dt>
                <dd>{f.value}</dd>
              </div>
            ))}
          </dl>
        </div>
      </section>
      <section className="k-sec" aria-label={t('sim.figure', { defaultValue: 'Figure' })}>
        <div className="k-wrap">
          <StudyFigure id={id} />
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="steps-h">
        <div className="k-wrap">
          <PlateHead
            id="steps-h"
            plate="I"
            family="Gradus"
            title={t('sim.steps.title', { defaultValue: 'What the Emulator does' })}
          />
          <ol className="k-numbered k-numbered--steps" data-stagger="">
            {s.steps.map((st) => (
              <li key={st.name}>
                <strong>{st.name}.</strong> {st.detail}
              </li>
            ))}
          </ol>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="rec-h">
        <div className="k-wrap k-two">
          <div>
            <PlateHead
              id="rec-h"
              plate="II"
              family="Tabulae"
              title={t('sim.ledger.title', { defaultValue: 'In the Ledger' })}
            />
            <Frame as="figure" className="k-entry">
              <figcaption className="k-entry-cap">
                {t('sim.ledger.caption', { defaultValue: 'An illustrative entry (hashes shortened and invented)' })}
              </figcaption>
              <pre className="k-mono k-entry-pre">{s.ledger}</pre>
            </Frame>
          </div>
          <div>
            <PlateHead
              id="chk-h"
              plate="III"
              family="Probatio"
              title={t('sim.checks.title', { defaultValue: 'How it is checked' })}
              lede={s.checks}
            />
            <h3 className="k-heading k-limits-h">{t('sim.limits.title', { defaultValue: 'Where it can be wrong' })}</h3>
            <ul className="k-list" data-stagger="">
              {s.limits.map((l) => (
                <li key={l}>{l}</li>
              ))}
            </ul>
          </div>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="refs-h">
        <div className="k-wrap">
          <PlateHead id="refs-h" plate="IV" family="Fontes" title={t('sim.refs.title', { defaultValue: 'Sources' })} />
          <RefList ids={s.refs} />
        </div>
      </section>
      <section className="k-pager" aria-label={t('sim.pager', { defaultValue: 'More simulations' })}>
        <div className="k-wrap k-pager-grid">
          {prev ? (
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: prev.id }}
              className="k-pager-link"
            >
              <span className="k-plate-no">{t('pager.prev', { defaultValue: 'Previous' })}</span>
              <span className="k-heading">{prev.title}</span>
            </Link>
          ) : (
            <span />
          )}
          {next ? (
            <Link
              to="/adaptive-intelligence/simulations/$simulation"
              params={{ simulation: next.id }}
              className="k-pager-link k-pager-link--next"
            >
              <span className="k-plate-no">{t('pager.next', { defaultValue: 'Next' })}</span>
              <span className="k-heading">{next.title}</span>
            </Link>
          ) : (
            <span />
          )}
        </div>
      </section>
      <ClosingBand line={t('sim.close.line', { defaultValue: 'A result you cannot re-run is an anecdote.' })}>
        <Cta to="/adaptive-intelligence/ledger">{t('sim.close.ledger', { defaultValue: 'How runs are recorded' })}</Cta>
      </ClosingBand>
    </div>
  );
}
