/**
 * The equations of each model as MathML, numbered the way a datasheet numbers them (1), (2), ... per model.
 * Equations are code, not prose: not translated, labelled for assistive tech.
 */
import { useTranslation } from 'react-i18next';
import { Ddt, Eq, Mn, Mo, Sub } from './Math';
import type { ModelId } from '@/lib/adaptive-intelligence/models';

export function Equations({ id }: { id: ModelId }) {
  const { t } = useTranslation('c-rmhtech');
  switch (id) {
    case 'lif':
      return (
        <>
          <Eq n={1} label={t('model.eq.lif.1', { defaultValue: 'Membrane equation' })}>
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
          <Eq n={2} label={t('model.eq.lif.2', { defaultValue: 'Spike and reset rule' })}>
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
          <Eq n={3} label={t('model.eq.lif.3', { defaultValue: 'Firing rate under constant input' })}>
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
          <Eq n={1} label={t('model.eq.izh.1', { defaultValue: 'Membrane variable' })}>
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
          <Eq n={2} label={t('model.eq.izh.2', { defaultValue: 'Recovery variable' })}>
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
          <Eq n={3} label={t('model.eq.izh.3', { defaultValue: 'Reset rule' })}>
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
          <Eq n={1} label={t('model.eq.hh.1', { defaultValue: 'Current balance' })}>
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
          <Eq n={2} label={t('model.eq.hh.2', { defaultValue: 'Gating variables' })}>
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
          <Eq n={1} label={t('model.eq.mc.1', { defaultValue: 'Cable equation' })}>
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
          <Eq n={2} label={t('model.eq.mc.2', { defaultValue: 'Compartment j, discretised' })}>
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
        <Eq n={1} label={t('model.eq.rate.1', { defaultValue: 'Population rate equation' })}>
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
