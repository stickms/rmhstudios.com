/**
 * One neuron model: its equations in MathML, what they say, what they assume,
 * what a step costs, where it breaks, and where the Emulator uses it. Figures
 * (LIF trace and f–I curve, Izhikevich patterns, Hodgkin–Huxley spikes) are
 * computed from the equations on the page.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Specimen } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { Ddt, Eq, Mn, Mo, Sub } from '../Math';
import { FiFigure, HhFigure, IzhikevichFigure, LifFigure } from '../Figures';
import { RefList } from '../Refs';
import { useModels } from '../models';
import { MODEL_IDS } from '@/lib/adaptive-intelligence/models';
import type { ModelId } from '@/lib/adaptive-intelligence/models';

/** Equations are code, not prose: not translated, labelled for assistive tech. */
function Equations({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  switch (id) {
    case 'lif':
      return (
        <>
          <Eq label={t('model.eq.lif.1', { defaultValue: 'Membrane equation' })}>
            <Sub b="τ" s="m" />
            <Ddt of={<mi>V</mi>} />
            <Mo c="=" />
            <Mo c="−" />
            <mo>(</mo>
            <mi>V</mi>
            <Mo c="−" />
            <Sub b="V" s="rest" />
            <mo>)</mo>
            <Mo c="+" />
            <mi>R</mi>
            <mi>I</mi>
            <mo>(</mo>
            <mi>t</mi>
            <mo>)</mo>
          </Eq>
          <Eq label={t('model.eq.lif.2', { defaultValue: 'Spike and reset rule' })}>
            <mi>V</mi>
            <Mo c="≥" />
            <Sub b="V" s="th" />
            <mo>⇒</mo>
            <mtext>spike,&nbsp;</mtext>
            <mi>V</mi>
            <Mo c="←" />
            <Sub b="V" s="reset" />
            <mtext>&nbsp;for&nbsp;</mtext>
            <Sub b="t" s="ref" />
          </Eq>
          <Eq label={t('model.eq.lif.3', { defaultValue: 'Firing rate under constant input' })}>
            <mi>f</mi>
            <Mo c="=" />
            <msup>
              <mrow>
                <mo>[</mo>
                <mrow>
                  <Sub b="t" s="ref" />
                  <Mo c="+" />
                  <Sub b="τ" s="m" />
                  <mi>ln</mi>
                  <mfrac>
                    <mrow>
                      <mi>R</mi>
                      <mi>I</mi>
                      <Mo c="−" />
                      <mo>(</mo>
                      <Sub b="V" s="reset" />
                      <Mo c="−" />
                      <Sub b="V" s="rest" />
                      <mo>)</mo>
                    </mrow>
                    <mrow>
                      <mi>R</mi>
                      <mi>I</mi>
                      <Mo c="−" />
                      <mo>(</mo>
                      <Sub b="V" s="th" />
                      <Mo c="−" />
                      <Sub b="V" s="rest" />
                      <mo>)</mo>
                    </mrow>
                  </mfrac>
                </mrow>
                <mo>]</mo>
              </mrow>
              <Mn c="−1" />
            </msup>
          </Eq>
        </>
      );
    case 'izhikevich':
      return (
        <>
          <Eq label={t('model.eq.izh.1', { defaultValue: 'Membrane variable' })}>
            <Ddt of={<mi>v</mi>} />
            <Mo c="=" />
            <Mn c="0.04" />
            <msup>
              <mi>v</mi>
              <Mn c="2" />
            </msup>
            <Mo c="+" />
            <Mn c="5" />
            <mi>v</mi>
            <Mo c="+" />
            <Mn c="140" />
            <Mo c="−" />
            <mi>u</mi>
            <Mo c="+" />
            <mi>I</mi>
          </Eq>
          <Eq label={t('model.eq.izh.2', { defaultValue: 'Recovery variable' })}>
            <Ddt of={<mi>u</mi>} />
            <Mo c="=" />
            <mi>a</mi>
            <mo>(</mo>
            <mi>b</mi>
            <mi>v</mi>
            <Mo c="−" />
            <mi>u</mi>
            <mo>)</mo>
          </Eq>
          <Eq label={t('model.eq.izh.3', { defaultValue: 'Reset rule' })}>
            <mi>v</mi>
            <Mo c="≥" />
            <Mn c="30" />
            <mtext>&nbsp;mV&nbsp;</mtext>
            <mo>⇒</mo>
            <mi>v</mi>
            <Mo c="←" />
            <mi>c</mi>
            <mo>,</mo>
            <mi>u</mi>
            <Mo c="←" />
            <mi>u</mi>
            <Mo c="+" />
            <mi>d</mi>
          </Eq>
        </>
      );
    case 'hodgkin-huxley':
      return (
        <>
          <Eq label={t('model.eq.hh.1', { defaultValue: 'Current balance' })}>
            <Sub b="C" s="m" />
            <Ddt of={<mi>V</mi>} />
            <Mo c="=" />
            <mi>I</mi>
            <Mo c="−" />
            <Sub b="g" s="Na" />
            <msup>
              <mi>m</mi>
              <Mn c="3" />
            </msup>
            <mi>h</mi>
            <mo>(</mo>
            <mi>V</mi>
            <Mo c="−" />
            <Sub b="E" s="Na" />
            <mo>)</mo>
            <Mo c="−" />
            <Sub b="g" s="K" />
            <msup>
              <mi>n</mi>
              <Mn c="4" />
            </msup>
            <mo>(</mo>
            <mi>V</mi>
            <Mo c="−" />
            <Sub b="E" s="K" />
            <mo>)</mo>
            <Mo c="−" />
            <Sub b="g" s="L" />
            <mo>(</mo>
            <mi>V</mi>
            <Mo c="−" />
            <Sub b="E" s="L" />
            <mo>)</mo>
          </Eq>
          <Eq label={t('model.eq.hh.2', { defaultValue: 'Gating variables' })}>
            <Ddt of={<mi>x</mi>} />
            <Mo c="=" />
            <Sub b="α" s="x" />
            <mo>(</mo>
            <mi>V</mi>
            <mo>)</mo>
            <mo>(</mo>
            <Mn c="1" />
            <Mo c="−" />
            <mi>x</mi>
            <mo>)</mo>
            <Mo c="−" />
            <Sub b="β" s="x" />
            <mo>(</mo>
            <mi>V</mi>
            <mo>)</mo>
            <mi>x</mi>
            <mo>,</mo>
            <mtext>&nbsp;&nbsp;</mtext>
            <mi>x</mi>
            <Mo c="∈" />
            <mo>{'{'}</mo>
            <mi>m</mi>
            <mo>,</mo>
            <mi>h</mi>
            <mo>,</mo>
            <mi>n</mi>
            <mo>{'}'}</mo>
          </Eq>
        </>
      );
    case 'multicompartment':
      return (
        <>
          <Eq label={t('model.eq.mc.1', { defaultValue: 'Cable equation' })}>
            <Sub b="c" s="m" />
            <mfrac>
              <mrow>
                <mo>∂</mo>
                <mi>V</mi>
              </mrow>
              <mrow>
                <mo>∂</mo>
                <mi>t</mi>
              </mrow>
            </mfrac>
            <Mo c="=" />
            <mfrac>
              <mi>a</mi>
              <mrow>
                <Mn c="2" />
                <Sub b="r" s="i" />
              </mrow>
            </mfrac>
            <mfrac>
              <mrow>
                <msup>
                  <mo>∂</mo>
                  <Mn c="2" />
                </msup>
                <mi>V</mi>
              </mrow>
              <mrow>
                <mo>∂</mo>
                <msup>
                  <mi>x</mi>
                  <Mn c="2" />
                </msup>
              </mrow>
            </mfrac>
            <Mo c="−" />
            <Sub b="i" s="ion" />
            <Mo c="+" />
            <Sub b="i" s="inj" />
          </Eq>
          <Eq label={t('model.eq.mc.2', { defaultValue: 'Compartment j, discretised' })}>
            <Sub b="C" s="j" />
            <Ddt of={<Sub b="V" s="j" />} />
            <Mo c="=" />
            <Sub b="g" s="j−1,j" />
            <mo>(</mo>
            <Sub b="V" s="j−1" />
            <Mo c="−" />
            <Sub b="V" s="j" />
            <mo>)</mo>
            <Mo c="+" />
            <Sub b="g" s="j+1,j" />
            <mo>(</mo>
            <Sub b="V" s="j+1" />
            <Mo c="−" />
            <Sub b="V" s="j" />
            <mo>)</mo>
            <Mo c="−" />
            <Sub b="I" s="ion,j" />
          </Eq>
        </>
      );
    case 'rate':
      return (
        <Eq label={t('model.eq.rate.1', { defaultValue: 'Population rate equation' })}>
          <mi>τ</mi>
          <Ddt of={<Sub b="r" s="i" />} />
          <Mo c="=" />
          <Mo c="−" />
          <Sub b="r" s="i" />
          <Mo c="+" />
          <mi>φ</mi>
          <mo>(</mo>
          <munder>
            <mo>∑</mo>
            <mi>j</mi>
          </munder>
          <Sub b="W" s="ij" />
          <Sub b="r" s="j" />
          <Mo c="+" />
          <Sub b="h" s="i" />
          <mo>)</mo>
        </Eq>
      );
  }
}

function Figure({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  if (id === 'lif')
    return (
      <>
        <LifFigure
          current={0.8}
          labels={{
            x: t('fig.lif.x', { defaultValue: 'time (ms)' }),
            y: t('fig.lif.y', { defaultValue: 'V (mV)' }),
            alt: t('fig.lif.alt', {
              defaultValue:
                'Membrane potential of a leaky integrate-and-fire neuron under constant current: it charges toward threshold, spikes, resets and repeats.',
            }),
          }}
          caption={t('fig.lif.caption', {
            defaultValue:
              'Constant 0.8 nA into τm = 20 ms, R = 40 MΩ, threshold −50 mV, reset −70 mV, refractory 2 ms. Exponential Euler at 0.1 ms.',
          })}
        />
        <FiFigure
          labels={{
            x: t('fig.fi.x', { defaultValue: 'input current (nA)' }),
            y: t('fig.fi.y', { defaultValue: 'rate (Hz)' }),
            alt: t('fig.fi.alt', {
              defaultValue:
                'Firing rate against input current: zero below 0.5 nA, then rising and bending over. Simulated points sit on the analytic curve.',
            }),
          }}
          caption={t('fig.fi.caption', {
            defaultValue:
              'Line: the closed-form rate above. Dots: spikes counted in a one-second simulation. Below the rheobase of 0.5 nA (threshold distance divided by R) there is no firing.',
          })}
        />
      </>
    );
  if (id === 'izhikevich')
    return (
      <IzhikevichFigure
        names={{
          rs: t('fig.izh.rs', { defaultValue: 'regular spiking' }),
          ib: t('fig.izh.ib', { defaultValue: 'intrinsic bursting' }),
          ch: t('fig.izh.ch', { defaultValue: 'chattering' }),
          fs: t('fig.izh.fs', { defaultValue: 'fast spiking' }),
        }}
        alt={t('fig.izh.alt', {
          defaultValue:
            'Four voltage traces from the Izhikevich model with different parameters: regular spiking, intrinsic bursting, chattering and fast spiking.',
        })}
        caption={t('fig.izh.caption', {
          defaultValue:
            'Parameter sets (a, b, c, d) from Izhikevich (2003): regular spiking (0.02, 0.2, −65, 8), bursting (0.02, 0.2, −55, 4), chattering (0.02, 0.2, −50, 2), fast spiking (0.1, 0.2, −65, 2). 200 ms, step 0.5 ms.',
        })}
      />
    );
  if (id === 'hodgkin-huxley')
    return (
      <HhFigure
        labels={{
          x: t('fig.hh.x', { defaultValue: 'time (ms)' }),
          y: t('fig.hh.y', { defaultValue: 'V (mV)' }),
          alt: t('fig.hh.alt', {
            defaultValue: 'Repetitive action potentials of the Hodgkin–Huxley model under constant current.',
          }),
        }}
        caption={t('fig.hh.caption', {
          defaultValue: 'Standard squid-axon parameters, 10 µA/cm² for 40 ms, RK4 at 0.01 ms.',
        })}
      />
    );
  return null;
}

export default function ModelPage({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const models = useModels();
  const m = models.find((x) => x.id === id)!;
  const idx = MODEL_IDS.indexOf(id);
  const prev = idx > 0 ? models[idx - 1]! : null;
  const next = idx < models.length - 1 ? models[idx + 1]! : null;
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate={m.plate}
        family="Machina"
        title={m.name}
        line={m.tagline}
        specimen={<Specimen kind={m.specimen} seed={idx + 3} className="k-phero-svg" />}
      >
        <Cta to="/adaptive-intelligence/models" variant="line">
          {t('model.back', { defaultValue: 'All models' })}
        </Cta>
      </PageHero>
      <section className="k-sec" aria-labelledby="eq-h">
        <div className="k-wrap k-reading">
          <PlateHead
            id="eq-h"
            plate="I"
            family="Aequationes"
            title={t('model.eq.title', { defaultValue: 'The equations' })}
            lede={m.summary}
          />
          <div className="k-eqs" data-rise="">
            <Equations id={id} />
          </div>
          <ul className="k-list" data-stagger="">
            {m.reading.map((r) => (
              <li key={r}>{r}</li>
            ))}
          </ul>
          <Figure id={id} />
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="assume-h">
        <div className="k-wrap k-two">
          <div>
            <PlateHead
              id="assume-h"
              plate="II"
              family="Suppositiones"
              title={t('model.assume.title', { defaultValue: 'Assumptions' })}
            />
            <ul className="k-list" data-stagger="">
              {m.assumptions.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ul>
          </div>
          <div>
            <PlateHead
              id="limits-h"
              plate="III"
              family="Limites"
              title={t('model.limits.title', { defaultValue: 'Where it breaks' })}
            />
            <ul className="k-list" data-stagger="">
              {m.limits.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ul>
          </div>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="cost-h">
        <div className="k-wrap">
          <PlateHead
            id="cost-h"
            plate="IV"
            family="Pretium"
            title={t('model.cost.title', { defaultValue: 'What it costs' })}
            lede={m.use}
          />
          <dl className="k-facts" data-stagger="">
            {m.cost.map((c) => (
              <div key={c.label}>
                <dt>{c.label}</dt>
                <dd>{c.value}</dd>
              </div>
            ))}
          </dl>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="refs-h">
        <div className="k-wrap">
          <PlateHead id="refs-h" plate="V" family="Fontes" title={t('model.refs.title', { defaultValue: 'Sources' })} />
          <RefList ids={m.refs} />
        </div>
      </section>
      <section className="k-pager" aria-label={t('model.pager', { defaultValue: 'More models' })}>
        <div className="k-wrap k-pager-grid">
          {prev ? (
            <Link to="/adaptive-intelligence/models/$model" params={{ model: prev.id }} className="k-pager-link">
              <span className="k-plate-no">{t('pager.prev', { defaultValue: 'Previous' })}</span>
              <span className="k-heading">{prev.name}</span>
            </Link>
          ) : (
            <span />
          )}
          {next ? (
            <Link
              to="/adaptive-intelligence/models/$model"
              params={{ model: next.id }}
              className="k-pager-link k-pager-link--next"
            >
              <span className="k-plate-no">{t('pager.next', { defaultValue: 'Next' })}</span>
              <span className="k-heading">{next.name}</span>
            </Link>
          ) : (
            <span />
          )}
        </div>
      </section>
      <ClosingBand line={t('model.close.line', { defaultValue: 'Price this model for your network.' })}>
        <Cta to="/adaptive-intelligence/compute">
          {t('model.close.compute', { defaultValue: 'Open the calculator' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
