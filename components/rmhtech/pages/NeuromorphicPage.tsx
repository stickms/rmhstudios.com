/**
 * Neuromorphic hardware: what it is, three published chips (counts as given in
 * the papers), what a port changes, and what to measure. No energy numbers are
 * stated: they depend on activity and are not ours to claim.
 */
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, PunchCard } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { RefList } from '../Refs';

export default function NeuromorphicPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const chips = [
    {
      id: 'spinnaker',
      name: 'SpiNNaker',
      body: t('nm.spinnaker', {
        defaultValue:
          'A machine built from many small ARM cores that exchange spikes as tiny packets over a custom network, so neuron models stay programmable in software. The project’s target machine has a million cores.',
      }),
      cite: 'Furber et al. 2014',
    },
    {
      id: 'truenorth',
      name: 'TrueNorth',
      body: t('nm.truenorth', {
        defaultValue:
          'A digital chip of 4,096 cores holding one million spiking neurons and 256 million configurable synapses, with a fixed neuron model, event-driven.',
      }),
      cite: 'Merolla et al. 2014',
    },
    {
      id: 'loihi',
      name: 'Loihi',
      body: t('nm.loihi', {
        defaultValue:
          'A 128-core chip with about 130,000 neurons and 130 million synapses, with a configurable neuron model and on-chip learning rules.',
      }),
      cite: 'Davies et al. 2018',
    },
  ];
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="V"
        family="Silicium"
        title={t('nm.hero.title', { defaultValue: 'Neuromorphic hardware' })}
        line={t('nm.hero.line', {
          defaultValue:
            'Chips built to run spiking networks directly: events instead of a global clock, memory beside the compute, and weights of a few bits. A different set of trade-offs, measured not assumed.',
        })}
        specimen={<PunchCard text="spike" className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="why-h">
        <div className="k-wrap">
          <PlateHead
            id="why-h"
            plate="I"
            family="Cur"
            title={t('nm.why.title', { defaultValue: 'Why a different machine' })}
            lede={t('nm.why.lede', {
              defaultValue:
                'A conventional processor spends most of a spiking simulation moving synaptic weights from memory. A neuromorphic chip stores the weight beside the neuron that uses it and does work only when a spike arrives. Activity in a brain-like network is sparse, so there is a lot of doing nothing to save.',
            })}
          />
          <div className="k-organ-grid" data-stagger="">
            {chips.map((c, i) => (
              <Frame as="article" key={c.id} className="k-organ">
                {i === 1 ? (
                  <PunchCard text="TrueNorth" className="k-organ-specimen" draw />
                ) : (
                  <Gear teeth={14 + i * 8} spokes={4 + i} className="k-organ-specimen" draw />
                )}
                <h3 className="k-heading">{c.name}</h3>
                <p className="k-body">{c.body}</p>
                <p className="k-small">{c.cite}</p>
              </Frame>
            ))}
          </div>
        </div>
      </section>
      <Divider />
      <section className="k-sec" aria-labelledby="port-h">
        <div className="k-wrap k-two">
          <div>
            <PlateHead
              id="port-h"
              plate="II"
              family="Mutatio"
              title={t('nm.port.title', { defaultValue: 'What changes in a port' })}
            />
            <ul className="k-list" data-stagger="">
              <li>
                {t('nm.port.1', {
                  defaultValue:
                    'Weights are rounded to a few bits, so a network tuned in floating point may need retuning.',
                })}
              </li>
              <li>
                {t('nm.port.2', {
                  defaultValue:
                    'The neuron model is fixed or only partly configurable, so a model may need refitting to the chip’s equations.',
                })}
              </li>
              <li>
                {t('nm.port.3', {
                  defaultValue:
                    'Each core holds limited neurons and fan-in, so the network is partitioned and the partition decides the spike traffic.',
                })}
              </li>
              <li>
                {t('nm.port.4', {
                  defaultValue: 'Time advances in the chip’s own steps, so delays are rounded to them.',
                })}
              </li>
            </ul>
          </div>
          <div>
            <PlateHead
              id="meas-h"
              plate="III"
              family="Mensura"
              title={t('nm.measure.title', { defaultValue: 'What to measure' })}
            />
            <ul className="k-list" data-stagger="">
              <li>
                {t('nm.measure.1', {
                  defaultValue:
                    'Statistics against the float reference at the chip’s step: rates, irregularity, correlations.',
                })}
              </li>
              <li>
                {t('nm.measure.2', {
                  defaultValue:
                    'Energy per synaptic event, only with the firing rate and spike traffic it was measured at.',
                })}
              </li>
              <li>
                {t('nm.measure.3', {
                  defaultValue: 'Throughput relative to real time, with the fraction of cores used.',
                })}
              </li>
            </ul>
          </div>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="nm-refs-h">
        <div className="k-wrap">
          <PlateHead
            id="nm-refs-h"
            plate="IV"
            family="Fontes"
            title={t('nm.refs.title', { defaultValue: 'Sources' })}
          />
          <RefList ids={['furber-2014', 'merolla-2014', 'davies-2018']} />
        </div>
      </section>
      <ClosingBand
        line={t('nm.close.line', {
          defaultValue: 'Faster and cheaper only counts if it is still the same simulation.',
        })}
      >
        <Cta simId="neuromorphic-port">{t('nm.close.study', { defaultValue: 'The port study' })}</Cta>
        <Cta to="/adaptive-intelligence/compute" variant="line">
          {t('nm.close.compute', { defaultValue: 'Price a network' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
