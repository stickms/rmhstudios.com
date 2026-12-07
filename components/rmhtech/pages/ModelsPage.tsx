/**
 * The models index: five neuron models as plates, ordered from cheapest to most
 * detailed per cell (rate models last because they drop the neuron altogether).
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Cylinder } from '@/components/venture-fx';
import { ClosingBand, Cta, PageHero, PlateHead } from '../shared';
import { Divider, Frame, Gear, Specimen } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';
import { useModels } from '../models';

export default function ModelsPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const models = useModels();
  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="II"
        family="Machinae"
        title={t('models.hero.title', { defaultValue: 'Models' })}
        line={t('models.hero.line', {
          defaultValue:
            'Five ways to turn a neuron, or a population, into equations. Each page gives the equations, the assumptions underneath them and what a step costs.',
        })}
        specimen={<Gear teeth={26} spokes={7} className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="models-h">
        <div className="k-wrap">
          <PlateHead
            id="models-h"
            plate="I"
            family="Catalogus"
            title={t('models.list.title', { defaultValue: 'The catalogue' })}
            lede={t('models.list.lede', {
              defaultValue:
                'No model is best. The Emulator picks the cheapest one that can answer the question, and says what it gave up to get there.',
            })}
          />
          <Cylinder
            items={models}
            label={t('models.cyl.label', { defaultValue: 'The five models, on a turning drum' })}
            getKey={(m) => m.id}
            className="k-fx-cyl"
            listClassName="k-fx-cyl-list"
            faceClassName="k-fx-cyl-face"
            renderItem={(m) => (
              <Frame as="article" className="k-plate-card">
                <p className="k-plate-no">
                  <span>{t('plate', { defaultValue: 'Plate {{n}}', n: m.plate })}</span>
                </p>
                <h3 className="k-heading">
                  <Link to="/adaptive-intelligence/models/$model" params={{ model: m.id }} className="k-stretch">
                    {m.name}
                  </Link>
                </h3>
                <p className="k-case-field">{m.tagline}</p>
              </Frame>
            )}
          />
          <ul className="k-cabinet" data-stagger="">
            {models.map((m) => (
              <li key={m.id}>
                <Frame as="article" className="k-plate-card">
                  <Specimen kind={m.specimen} seed={m.plate.length + 3} className="k-plate-card-specimen" draw />
                  <p className="k-plate-no">
                    <span>{t('plate', { defaultValue: 'Plate {{n}}', n: m.plate })}</span>
                  </p>
                  <h3 className="k-heading">
                    <Link to="/adaptive-intelligence/models/$model" params={{ model: m.id }} className="k-stretch">
                      {m.name}
                    </Link>
                  </h3>
                  <p className="k-case-field">{m.tagline}</p>
                  <p className="k-body">{m.summary}</p>
                </Frame>
              </li>
            ))}
          </ul>
        </div>
      </section>
      <Divider />
      <ClosingBand line={t('models.close.line', { defaultValue: 'A model is a claim about what can be ignored.' })}>
        <Cta to="/adaptive-intelligence/simulations">{t('models.close.sims', { defaultValue: 'See them run' })}</Cta>
        <Cta to="/adaptive-intelligence/compute" variant="line">
          {t('models.close.compute', { defaultValue: 'Price one' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
