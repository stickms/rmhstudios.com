/** The simulations index: five studies on published models, as plates. */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { LiquidReveal } from '@/components/venture-fx';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Neuron, Specimen } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { useSimulations } from '../simulations';

export default function SimulationsPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const sims = useSimulations();
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="III"
        family="Experimenta"
        title={t('sims.hero.title', { defaultValue: 'Simulations' })}
        line={t('sims.hero.line', {
          defaultValue:
            'Five studies on published models: a balanced network, a cortical column, a worm’s wiring diagram, an integrator study and a chip port. Each shows its parameters and where it can fail.',
        })}
        specimen={<Neuron seed={9} depth={5} className="k-phero-svg" />}
      />
      <section className="k-sec k-fx-liquid-sec" aria-label={t('sims.liquid.label', { defaultValue: 'From drawing to simulation' })}>
        <div className="k-wrap">
          <LiquidReveal
            base="/adaptive-intelligence/ink-neuron.svg"
            reveal="/adaptive-intelligence/raster.svg"
            alt={t('sims.liquid.alt', {
              defaultValue: 'An ink drawing of a neuron; moving over it uncovers a spike raster from a simulated network.',
            })}
            tint="#3df2ff"
            tintStrength={0.35}
            className="k-fx-liquid"
          >
            <p className="k-fx-liquid-cap">
              {t('sims.liquid.cap', { defaultValue: 'Move across the drawing to see what it becomes when run.' })}
            </p>
          </LiquidReveal>
        </div>
      </section>
      <section className="k-sec" aria-labelledby="sims-h">
        <div className="k-wrap">
          <PlateHead
            id="sims-h"
            plate="I"
            family="Catalogus"
            title={t('sims.list.title', { defaultValue: 'The studies' })}
            lede={t('sims.list.lede', {
              defaultValue:
                'Every number on these pages comes from the cited paper or is computed on the page. Where a result has not been run here, the page says so.',
            })}
          />
          <ul className="k-cabinet" data-stagger="">
            {sims.map((c) => (
              <li key={c.id}>
                <Frame as="article" className="k-plate-card">
                  <Specimen kind={c.specimen} seed={c.plate.length + 2} className="k-plate-card-specimen" draw />
                  <p className="k-plate-no">
                    <span>{t('plate', { defaultValue: 'Plate {{n}}', n: c.plate })}</span>
                  </p>
                  <h3 className="k-heading">
                    <Link
                      to="/adaptive-intelligence/simulations/$simulation"
                      params={{ simulation: c.id }}
                      className="k-stretch"
                    >
                      {c.title}
                    </Link>
                  </h3>
                  <p className="k-case-field">{c.field}</p>
                  <p className="k-body">{c.summary}</p>
                </Frame>
              </li>
            ))}
          </ul>
        </div>
      </section>
      <Divider />
      <ClosingBand line={t('sims.close.line', { defaultValue: 'Every run leaves a record you can execute again.' })}>
        <Cta to="/adaptive-intelligence/ledger">{t('sims.close.ledger', { defaultValue: 'Open the Ledger' })}</Cta>
        <Cta to="/adaptive-intelligence/method" variant="line">
          {t('sims.close.method', { defaultValue: 'How we validate' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
